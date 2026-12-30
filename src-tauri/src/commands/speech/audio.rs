use crate::contracts::{AppError, AppResult, DictationBlock};
use base64::{engine::general_purpose::STANDARD, Engine as _};

const MAX_BYTES: usize = 8192 * 2;

// Integrate output intervals in integer phase units across IPC boundaries.
// Only the unfinished fraction of one output sample survives each call.
#[derive(Default)]
pub(super) struct Resampler {
    rate: u32,
    remaining: u32,
    sum: f32,
}

impl Resampler {
    pub(super) fn push(&mut self, block: DictationBlock) -> AppResult<Vec<f32>> {
        let invalid = || AppError::validation("Expected a mono PCM16 block at a stable 8–96 kHz.");
        let rate = block.sample_rate;
        if !(8_000..=96_000).contains(&rate)
            || (self.rate != 0 && self.rate != rate)
            || block.base64_data.len() > MAX_BYTES.div_ceil(3) * 4
        {
            return Err(invalid());
        }
        let data = STANDARD.decode(block.base64_data).map_err(|_| invalid())?;
        if data.is_empty() || data.len() > MAX_BYTES || data.len() % 2 != 0 {
            return Err(invalid());
        }
        if self.rate == 0 {
            self.rate = rate;
            self.remaining = rate;
        }
        let mut pcm =
            Vec::with_capacity(data.len() / 2 * tinyasr::SAMPLE_RATE as usize / rate as usize + 1);
        for &pair in data.as_chunks::<2>().0 {
            let sample = i16::from_le_bytes(pair) as f32 / 32768.0;
            let mut width = tinyasr::SAMPLE_RATE;
            while width > 0 {
                let weight = width.min(self.remaining);
                self.sum += sample * weight as f32;
                self.remaining -= weight;
                width -= weight;
                if self.remaining == 0 {
                    pcm.push(self.sum / rate as f32);
                    self.sum = 0.0;
                    self.remaining = rate;
                }
            }
        }
        Ok(pcm)
    }

    pub(super) fn finish(self) -> Option<f32> {
        (self.remaining != self.rate).then(|| self.sum / (self.rate - self.remaining) as f32)
    }
}

pub(super) fn no_speech() -> AppError {
    AppError::validation(
        "No speech detected. Check your microphone and hold Dictate while speaking.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(rate: u32, data: &[u8]) -> DictationBlock {
        DictationBlock {
            sample_rate: rate,
            sequence: 0,
            attempt_id: String::new(),
            base64_data: STANDARD.encode(data),
        }
    }

    #[test]
    fn split_blocks_preserve_phase_and_flush_the_last_fraction() {
        for rate in [8_000, 16_000, 22_050, 44_100, 48_000, 96_000] {
            let bytes = (0..rate)
                .flat_map(|i| if i % 80 < 40 { 8192_i16 } else { -8192 }.to_le_bytes())
                .collect::<Vec<_>>();
            let stream = |chunk| {
                let mut resampler = Resampler::default();
                let pcm = bytes
                    .chunks(chunk)
                    .flat_map(|part| resampler.push(block(rate, part)).unwrap())
                    .collect::<Vec<_>>();
                assert!(resampler.finish().is_none());
                pcm
            };
            let pcm = stream(8192);
            assert_eq!(pcm.len(), 16000);
            assert_eq!(pcm, stream(302));
            assert!(pcm.contains(&0.25) && pcm.contains(&-0.25));
        }
        let mut resampler = Resampler::default();
        assert!(resampler.push(block(48000, &[0, 32])).unwrap().is_empty());
        assert_eq!(resampler.finish(), Some(0.25));
    }

    #[test]
    fn a_65_second_utterance_is_not_cut_off() {
        let mut stream = Resampler::default();
        let samples: usize = (0..650)
            .map(|_| stream.push(block(44100, &[1; 8820])).unwrap().len())
            .sum();
        assert_eq!(samples, 65 * 16000);
    }

    #[test]
    fn reject_malformed_oversized_or_changed_rate_blocks() {
        let mut stream = Resampler::default();
        stream.push(block(16000, &[0; MAX_BYTES])).unwrap();
        for bad in [
            block(48000, &[0; 4]),
            block(0, &[0; 2]),
            block(16000, &[]),
            block(16000, &[0]),
            block(16000, &[0; MAX_BYTES + 2]),
            DictationBlock {
                base64_data: "!".into(),
                ..block(16000, &[])
            },
        ] {
            assert!(stream.push(bad).is_err());
        }
    }
}
