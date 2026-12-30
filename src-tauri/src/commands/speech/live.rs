use super::{audio, cancelled, pack, worker_error, Dictation};
use crate::contracts::{AppError, AppResult, DictationBlock, DictationUpdate, PromptTranscription};
use std::path::PathBuf;
use tinyasr::{Event, Session, Word};
use tokio::sync::{mpsc, oneshot, watch};

pub(super) enum Message {
    Push(DictationBlock, oneshot::Sender<AppResult<DictationUpdate>>),
    Finish(u64, oneshot::Sender<AppResult<PromptTranscription>>),
}

impl Dictation {
    pub(super) async fn start_local(
        &self,
        root: PathBuf,
        id: String,
        language: &str,
    ) -> AppResult<()> {
        let lang = pack::language(language).ok_or_else(|| {
            AppError::validation("Choose English, Russian or Ukrainian in Settings.")
        })?;
        let (tx, rx) = mpsc::channel(1);
        let cancel = self.begin(&id, Some(tx))?;
        let (ready, started) = oneshot::channel();
        // Session borrows its model. Both stay on this worker until finish or disconnect.
        tokio::task::spawn_blocking(move || {
            let mut models = match pack::load(&root) {
                Ok(models) => models,
                Err(err) => {
                    let _ = ready.send(Err(err));
                    return;
                }
            };
            models.set_threads(4);
            match Session::new(&models, lang, Default::default()) {
                Ok(session) if !*cancel.borrow() => {
                    if ready.send(Ok(())).is_ok() {
                        run(session, id, cancel, rx);
                    }
                }
                Ok(_) => {
                    let _ = ready.send(Err(cancelled()));
                }
                Err(_) => {
                    let _ = ready.send(Err(worker_error()));
                }
            };
        });
        started.await.map_err(|_| worker_error())?
    }

    fn enqueue(&self, id: &str, message: Message) -> AppResult<()> {
        let mut active = self.active.lock().map_err(|_| worker_error())?;
        let sender = active
            .as_ref()
            .filter(|a| a.id == id)
            .and_then(|a| a.local.as_ref())
            .ok_or_else(cancelled)?;
        match sender.try_send(message) {
            Ok(()) => Ok(()),
            Err(mpsc::error::TrySendError::Closed(_)) => Err(cancelled()),
            Err(mpsc::error::TrySendError::Full(_)) => {
                if let Some(a) = active.take() {
                    a.cancel.send_replace(true);
                }
                Err(AppError::conflict(
                    "Dictation overloaded. Close busy apps and try again.",
                ))
            }
        }
    }

    pub(super) async fn push_local(&self, input: DictationBlock) -> AppResult<DictationUpdate> {
        let (tx, rx) = oneshot::channel();
        self.enqueue(&input.attempt_id.clone(), Message::Push(input, tx))?;
        rx.await.map_err(|_| worker_error())?
    }

    pub(super) async fn finish_local(
        &self,
        id: &str,
        sequence: u64,
    ) -> AppResult<PromptTranscription> {
        let (tx, rx) = oneshot::channel();
        self.enqueue(id, Message::Finish(sequence, tx))?;
        rx.await.map_err(|_| worker_error())?
    }
}

#[derive(Default)]
struct Transcript {
    committed: String,
    provisional: String,
}

fn append(target: &mut String, has_prefix: bool, words: impl IntoIterator<Item = Word>) {
    for word in words {
        if !word.join && (has_prefix || !target.is_empty()) {
            target.push(' ');
        }
        target.push_str(&word.text);
    }
}

impl Transcript {
    fn apply(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::Commit(words) => {
                    append(&mut self.committed, false, words);
                    self.provisional.clear();
                }
                Event::Partial { open, tail } => {
                    self.provisional.clear();
                    append(
                        &mut self.provisional,
                        !self.committed.is_empty(),
                        open.into_iter().chain(tail),
                    );
                }
                Event::Replace(words) => {
                    self.committed.clear();
                    self.provisional.clear();
                    append(&mut self.committed, false, words);
                }
                Event::Eou { .. } => {}
            }
        }
    }
}

fn run(
    mut session: Session<'_>,
    id: String,
    cancel: watch::Receiver<bool>,
    mut rx: mpsc::Receiver<Message>,
) {
    let mut audio = audio::Resampler::default();
    let mut text = Transcript::default();
    let mut next = 0;
    while let Some(message) = rx.blocking_recv() {
        let check = |sequence| {
            if *cancel.borrow() {
                Err(cancelled())
            } else if sequence != next {
                Err(AppError::conflict(
                    "Missing or out-of-order dictation audio. Record again.",
                ))
            } else {
                Ok(())
            }
        };
        match message {
            Message::Push(block, reply) => {
                let result = (|| {
                    let sequence = block.sequence;
                    check(sequence)?;
                    let pcm = audio.push(block)?;
                    let start = text.committed.len();
                    text.apply(session.push(&pcm));
                    check(sequence)?;
                    Ok(DictationUpdate {
                        attempt_id: id.clone(),
                        committed: text.committed[start..].into(),
                        provisional: text.provisional.clone(),
                    })
                })();
                if result.is_err() {
                    drop(cancel);
                    let _ = reply.send(result);
                    return;
                }
                if reply.send(result).is_err() {
                    return;
                }
                next += 1;
            }
            Message::Finish(sequence, reply) => {
                let result = (|| {
                    check(sequence)?;
                    if let Some(last) = audio.finish() {
                        text.apply(session.push(&[last]));
                    }
                    text.apply(session.finish());
                    check(sequence)?;
                    if text.committed.trim().is_empty() {
                        return Err(audio::no_speech());
                    }
                    Ok(PromptTranscription {
                        attempt_id: id,
                        text: text.committed,
                        provider: "tinyasr".into(),
                        model: pack::MODEL.into(),
                    })
                })();
                drop(session);
                drop(cancel);
                let _ = reply.send(result);
                return;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use tinyasr::Word;
    use uuid::Uuid;

    fn word(text: &str) -> Word {
        Word {
            text: text.into(),
            start: 0.0,
            end: 0.0,
            join: false,
        }
    }

    #[test]
    fn corrections_replace_provisional_words_and_commits_only_advance_once() {
        let mut text = Transcript::default();
        text.apply(vec![Event::Partial {
            open: vec![word("Make")],
            tail: vec![word("too")],
        }]);
        assert_eq!(text.provisional, "Make too");
        text.apply(vec![
            Event::Commit(vec![word("Make"), word("two")]),
            Event::Partial {
                open: vec![word("holes")],
                tail: vec![word("6")],
            },
        ]);
        assert_eq!(text.committed, "Make two");
        assert_eq!(text.provisional, " holes 6");
        text.apply(vec![Event::Partial {
            open: vec![word("holes")],
            tail: vec![word("6.5"), word("mm")],
        }]);
        assert_eq!(text.provisional, " holes 6.5 mm");
        text.apply(vec![Event::Commit(vec![
            word("holes"),
            word("6.5"),
            word("mm"),
        ])]);
        assert!(text.provisional.is_empty());
        assert_eq!(text.committed, "Make two holes 6.5 mm");
    }

    #[tokio::test]
    async fn cancellation_disposes_the_worker_and_rejects_queued_or_stale_audio() {
        let speech = Dictation::default();
        let id = Uuid::new_v4().to_string();
        let (sender, mut receiver) = mpsc::channel(1);
        let cancelled = speech.begin(&id, Some(sender)).unwrap();
        let (tx, _rx) = oneshot::channel();
        speech.enqueue(&id, Message::Finish(0, tx)).unwrap();
        let (tx, _rx) = oneshot::channel();
        assert!(speech
            .enqueue(&id, Message::Finish(0, tx))
            .unwrap_err()
            .message
            .contains("overloaded"));
        speech.cancel(&id).unwrap();
        assert!(*cancelled.borrow());
        assert!(receiver.recv().await.is_some());
        assert!(receiver.recv().await.is_none());
        let (tx, _rx) = oneshot::channel();
        assert!(speech.enqueue(&id, Message::Finish(0, tx)).is_err());
    }

    #[test]
    fn join_and_final_replacement_keep_only_the_latest_dimension() {
        let mut text = Transcript::default();
        text.apply(vec![
            Event::Commit(vec![word("6")]),
            Event::Partial {
                open: vec![Word {
                    join: true,
                    ..word(".4")
                }],
                tail: vec![word("mm")],
            },
        ]);
        assert_eq!(text.provisional, ".4 mm");
        text.apply(vec![Event::Replace(vec![word("6.5"), word("mm")])]);
        assert_eq!(text.committed, "6.5 mm");
        assert!(text.provisional.is_empty());
    }

    #[tokio::test]
    #[ignore = "needs verified live-pack and synthetic PCM16 fixtures in ECKY_DICTATION_FIXTURES"]
    async fn real_model_streams_long_speech_and_releases_every_attempt() {
        use base64::{engine::general_purpose::STANDARD, Engine as _};
        let root = PathBuf::from(std::env::var_os("ECKY_DICTATION_FIXTURES").unwrap());
        let pack = root.join("live-pack");
        let speech = Dictation::default();
        let clean = || {
            let guard = speech.active.lock().unwrap();
            assert!(guard.as_ref().is_none_or(|a| a.cancel.is_closed()));
            assert_eq!(std::fs::read_dir(&pack).unwrap().count(), 1);
        };
        for end in ["escape", "shutdown", "sequence", "silence"] {
            let id = Uuid::new_v4().to_string();
            speech
                .start_local(pack.clone(), id.clone(), "en-US")
                .await
                .unwrap();
            let block = DictationBlock {
                attempt_id: id.clone(),
                sequence: u64::from(end == "sequence"),
                sample_rate: 16000,
                base64_data: STANDARD.encode([0; 8192]),
            };
            let result = speech.push_local(block).await;
            match end {
                "escape" => speech.cancel(&id).unwrap(),
                "shutdown" => speech.shutdown(),
                "sequence" => assert!(result.unwrap_err().message.contains("out-of-order")),
                _ => assert!(speech
                    .finish_local(&id, 1)
                    .await
                    .unwrap_err()
                    .message
                    .contains("No speech")),
            }
            assert!(speech.finish_local(&id, 1).await.is_err());
            clean();
        }
        for lang in ["en-US", "ru-RU", "uk-UA"] {
            let wav = std::fs::read(root.join(format!("fixtures/{lang}-1.wav"))).unwrap();
            assert_eq!(&wav[36..40], b"data");
            let rate = u32::from_le_bytes(wav[24..28].try_into().unwrap());
            let mut phrase = wav[44..].to_vec();
            phrase.resize(phrase.len() + rate as usize, 0);
            let id = Uuid::new_v4().to_string();
            speech
                .start_local(pack.clone(), id.clone(), lang)
                .await
                .unwrap();
            let mut committed = String::new();
            let mut sequence = 0;
            let mut elapsed = 0.;
            let mut checkpoints = [false; 3];
            let mut partial = false;
            let start = std::time::Instant::now();
            while elapsed < 65. {
                for samples in phrase.chunks(8192) {
                    let update = speech
                        .push_local(DictationBlock {
                            attempt_id: id.clone(),
                            sequence,
                            sample_rate: rate,
                            base64_data: STANDARD.encode(samples),
                        })
                        .await
                        .unwrap();
                    sequence += 1;
                    elapsed += samples.len() as f64 / 2. / rate as f64;
                    if !update.provisional.is_empty() {
                        partial = true;
                    }
                    if !update.committed.is_empty() {
                        committed.push_str(&update.committed);
                        checkpoints[if elapsed < 30. {
                            0
                        } else if elapsed < 60. {
                            1
                        } else {
                            2
                        }] = true;
                    }
                }
            }
            assert!(
                partial && checkpoints.into_iter().all(|v| v),
                "{lang} {checkpoints:?}"
            );
            let stop = std::time::Instant::now();
            let result = speech.finish_local(&id, sequence).await.unwrap();
            assert!(result.text.starts_with(&committed));
            assert!(!result.text.is_empty());
            assert!(speech.finish_local(&id, sequence).await.is_err());
            eprintln!("{lang} {elapsed:.2}s {sequence} blocks, inference {:?}, finish {:?}, {} characters",start.elapsed(),stop.elapsed(),result.text.len());
            clean();
        }
    }
}
