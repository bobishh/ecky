use std::{
    fs,
    io::{ErrorKind, Read, Write},
    path::Path,
    time::Duration,
};

use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};

use crate::contracts::{AppError, AppResult, DictationPack};

const REVISION: &str = "c2e03f26442ab2e4b9e14c3919a85eede2f86d84";
pub(super) const MODEL: &str = "tinyasr/en-ru-uk@c2e03f26";
const PACK: &str = "en-ru-uk.pack";

struct Asset {
    name: &'static str,
    compressed: usize,
    compressed_sha256: &'static str,
    size: usize,
    sha256: &'static str,
}

const ASR: Asset = Asset {
    name: "en-ru-uk.tzf.gz",
    compressed: 33_400_935,
    compressed_sha256: "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53",
    size: 38_257_705,
    sha256: "78ab8bfdf294829dcc804ec9403283bb9ce4e69483ea59812c49ea5934b7ee69",
};
const VAD: Asset = Asset {
    name: "silero_vad.onnx.gz",
    compressed: 1_936_861,
    compressed_sha256: "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
    size: 2_204_103,
    sha256: "f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31",
};
const PACK_BYTES: usize = ASR.size + VAD.size;

pub(super) fn language(tag: &str) -> Option<&'static str> {
    let id = icu_locale_core::Locale::try_from_str(tag.trim()).ok()?.id;
    match (id.language.as_str(), id.script.as_ref().map(|s| s.as_str())) {
        ("en", None | Some("Latn")) => Some("en"),
        ("ru", None | Some("Cyrl")) => Some("ru"),
        ("uk", None | Some("Cyrl")) => Some("uk"),
        _ => None,
    }
}

fn invalid_pack() -> AppError {
    AppError::validation("Dictation pack failed verification. Reinstall it in Settings.")
}

fn storage_error(_: std::io::Error) -> AppError {
    AppError::persistence(
        "Cannot access the dictation pack. Check free space and folder permissions.",
    )
}

fn network_error(_: reqwest::Error) -> AppError {
    AppError::provider(
        "Dictation download failed. Check your connection to raw.githubusercontent.com and retry.",
    )
}

impl Asset {
    async fn fetch(&self, client: &reqwest::Client) -> AppResult<Vec<u8>> {
        let url = format!(
            "https://raw.githubusercontent.com/dkaraush/tinyasr/{REVISION}/models/{}",
            self.name
        );
        let mut response = client
            .get(url)
            .send()
            .await
            .map_err(network_error)?
            .error_for_status()
            .map_err(network_error)?;
        let mut bytes = Vec::with_capacity(self.compressed);
        while let Some(chunk) = response.chunk().await.map_err(network_error)? {
            if chunk.len() > self.compressed - bytes.len() {
                return Err(invalid_pack());
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(bytes)
    }

    fn unpack(&self, bytes: Vec<u8>, pack: &mut Vec<u8>) -> AppResult<()> {
        if bytes.len() != self.compressed
            || format!("{:x}", Sha256::digest(&bytes)) != self.compressed_sha256
        {
            return Err(invalid_pack());
        }
        let written = GzDecoder::new(bytes.as_slice())
            .take(self.size as u64 + 1)
            .read_to_end(pack)
            .map_err(|_| invalid_pack())?;
        if written != self.size {
            return Err(invalid_pack());
        }
        Ok(())
    }
}

// The pack is the uncompressed ASR and VAD concatenated in that order.
// Check the exact bytes the decoder will receive, including on offline reuse.
fn verified_files(pack: &[u8]) -> AppResult<tinyasr::Files<'_>> {
    if pack.len() != PACK_BYTES {
        return Err(invalid_pack());
    }
    let (asr, vad) = pack.split_at(ASR.size);
    if format!("{:x}", Sha256::digest(asr)) != ASR.sha256
        || format!("{:x}", Sha256::digest(vad)) != VAD.sha256
    {
        return Err(invalid_pack());
    }
    Ok(tinyasr::Files { asr, vad })
}

fn read_pack(root: &Path) -> AppResult<Vec<u8>> {
    let file = fs::File::open(root.join(PACK)).map_err(|err| match err.kind() {
        ErrorKind::NotFound => AppError::not_found("Install the local dictation pack in Settings."),
        _ => storage_error(err),
    })?;
    if file.metadata().map_err(storage_error)?.len() != PACK_BYTES as u64 {
        return Err(invalid_pack());
    }
    let mut bytes = Vec::with_capacity(PACK_BYTES);
    file.take(PACK_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(storage_error)?;
    Ok(bytes)
}

pub(super) fn status(root: &Path, tag: &str) -> DictationPack {
    DictationPack {
        language: language(tag).map(str::to_owned),
        model: MODEL.to_owned(),
        download_bytes: (ASR.compressed + VAD.compressed) as u64,
        installed: read_pack(root).is_ok_and(|bytes| verified_files(&bytes).is_ok()),
    }
}

fn decode_pack(pack: &[u8]) -> AppResult<tinyasr::Models> {
    let models = tinyasr::Models::load(verified_files(pack)?).map_err(|_| invalid_pack())?;
    let langs = models.langs();
    if !["en", "ru", "uk"].iter().all(|lang| langs.contains(lang)) {
        return Err(invalid_pack());
    }
    Ok(models)
}

pub(super) fn load(root: &Path) -> AppResult<tinyasr::Models> {
    decode_pack(&read_pack(root)?)
}

fn activate(root: &Path, asr: Vec<u8>, vad: Vec<u8>) -> AppResult<()> {
    let mut bytes = Vec::with_capacity(PACK_BYTES);
    ASR.unpack(asr, &mut bytes)?;
    VAD.unpack(vad, &mut bytes)?;
    decode_pack(&bytes)?;

    fs::create_dir_all(root).map_err(storage_error)?;
    let mut staged = tempfile::NamedTempFile::new_in(root).map_err(storage_error)?;
    staged.write_all(&bytes).map_err(storage_error)?;
    staged.as_file().sync_all().map_err(storage_error)?;
    staged
        .persist(root.join(PACK))
        .map_err(|err| storage_error(err.error))?;
    Ok(())
}

pub(super) async fn install(root: &Path, tag: &str) -> AppResult<DictationPack> {
    let lang = language(tag).ok_or_else(|| {
        AppError::validation("Choose English, Russian or Ukrainian for local dictation.")
    })?;
    let dir = root.to_owned();
    let mut state = tokio::task::spawn_blocking(move || status(&dir, lang))
        .await
        .map_err(|_| invalid_pack())?;
    if state.installed {
        return Ok(state);
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(300))
        .read_timeout(Duration::from_secs(30))
        .build()
        .map_err(network_error)?;
    let asr = ASR.fetch(&client).await?;
    let vad = VAD.fetch(&client).await?;
    let dir = root.to_owned();
    tokio::task::spawn_blocking(move || activate(&dir, asr, vad))
        .await
        .map_err(|_| invalid_pack())??;
    state.installed = true;
    Ok(state)
}

pub(super) fn remove(root: &Path, tag: &str) -> AppResult<DictationPack> {
    match fs::remove_file(root.join(PACK)) {
        Ok(()) => (),
        Err(err) if err.kind() == ErrorKind::NotFound => (),
        Err(err) => return Err(storage_error(err)),
    }
    Ok(status(root, tag))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_one_supported_language_without_crossing_scripts() {
        for (tag, expected) in [
            ("en-US", "en"),
            (" EN-latn-GB ", "en"),
            ("uk-UA", "uk"),
            ("ru-Cyrl-RU", "ru"),
            ("ru", "ru"),
        ] {
            assert_eq!(language(tag), Some(expected), "{tag}");
        }
        for tag in [
            "ru-Latn",
            "uk-Latn-UA",
            "en-Cyrl",
            "fr",
            "en,ru",
            "",
            "en--US",
        ] {
            assert_eq!(language(tag), None, "{tag}");
        }
    }

    #[test]
    fn incomplete_pack_is_inactive_and_removable_without_touching_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let active = root.join("en-ru-uk.pack");
        let other = root.join("unrelated");
        std::fs::write(&active, b"incomplete").unwrap();
        std::fs::write(&other, b"keep").unwrap();
        let state = status(root, "uk-UA");
        assert_eq!(state.language.as_deref(), Some("uk"));
        assert_eq!(state.download_bytes, 35_337_796);
        assert!(!state.installed);
        assert!(load(root).is_err());
        assert!(!remove(root, "en-US").unwrap().installed);
        assert!(!active.exists());
        assert!(other.exists());
        assert!(!remove(root, "ru-RU").unwrap().installed);
    }

    #[test]
    fn corrupt_or_truncated_download_does_not_replace_existing_pack() {
        let root = tempfile::tempdir().unwrap();
        let active = root.path().join("en-ru-uk.pack");
        std::fs::write(&active, b"previous").unwrap();
        for bytes in [vec![0; 10], vec![0; 33_400_935]] {
            assert!(activate(root.path(), bytes, Vec::new()).is_err());
            assert_eq!(std::fs::read(&active).unwrap(), b"previous");
        }
    }
}
