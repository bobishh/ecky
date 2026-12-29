use crate::contracts::{AppError, AppResult};

const MAX_SECONDS: usize = 30;
const MAX_RATE: usize = 96_000;
const HEADER: usize = 44;
pub(super) const MAX_BASE64: usize = (HEADER + 2 * MAX_SECONDS * MAX_RATE).div_ceil(3) * 4;

// Accept precisely the mono PCM16 layout produced by encodePcm16Wav.
pub(super) fn decode(wav: &[u8]) -> AppResult<Vec<f32>> {
    let invalid =
        || AppError::validation("Record up to 30 seconds of mono PCM16 WAV audio at 8–96 kHz.");
    let header = wav.get(..HEADER).ok_or_else(invalid)?;
    let field =
        |offset: usize| u32::from_le_bytes(std::array::from_fn(|i| header[offset + i])) as usize;
    let rate = field(24);
    let data = &wav[HEADER..];
    let samples = data.len() / 2;
    if &header[..4] != b"RIFF"
        || field(4) != wav.len() - 8
        || &header[8..24] != b"WAVEfmt \x10\0\0\0\x01\0\x01\0"
        || !(8_000..=MAX_RATE).contains(&rate)
        || field(28) != rate * 2
        || &header[32..40] != b"\x02\0\x10\0data"
        || field(40) != data.len()
        || data.len() % 2 != 0
        || samples > rate * MAX_SECONDS
    {
        return Err(invalid());
    }
    if samples < rate / 10 || data.iter().all(|byte| *byte == 0) {
        return Err(no_speech());
    }

    // Integrate each output interval, weighting fractional input samples at
    // either end. Integer phase keeps 44.1 kHz captures aligned to the end.
    let target = tinyasr::SAMPLE_RATE as usize;
    let mut pcm = Vec::with_capacity(samples * target / rate);
    let mut remaining = rate;
    let mut sum = 0.0;
    for &pair in data.as_chunks::<2>().0 {
        let sample = i16::from_le_bytes(pair) as f32 / 32768.0;
        let mut width = target;
        while width > 0 {
            let weight = width.min(remaining);
            sum += sample * weight as f32;
            remaining -= weight;
            width -= weight;
            if remaining == 0 {
                pcm.push(sum / rate as f32);
                sum = 0.0;
                remaining = rate;
            }
        }
    }
    Ok(pcm)
}

pub(super) fn no_speech() -> AppError {
    AppError::validation(
        "No speech detected. Check your microphone and hold Dictate while speaking.",
    )
}
#[cfg(test)]
mod tests {
    use super::*;

    fn wav(rate: u32, samples: u32) -> Vec<u8> {
        let mut wav =
            b"RIFF....WAVEfmt \x10\0\0\0\x01\0\x01\0........\x02\0\x10\0data....".to_vec();
        wav[4..8].copy_from_slice(&(36 + samples * 2).to_le_bytes());
        wav[24..28].copy_from_slice(&rate.to_le_bytes());
        wav[28..32].copy_from_slice(&(rate * 2).to_le_bytes());
        wav[40..44].copy_from_slice(&(samples * 2).to_le_bytes());
        for i in 0..samples {
            let sample = if i % 80 < 40 { 8192_i16 } else { -8192 };
            wav.extend_from_slice(&sample.to_le_bytes());
        }
        wav
    }

    #[test]
    fn browser_pcm_is_resampled_to_one_second_of_normalized_mono_audio() {
        for rate in [16_000, 22_050, 44_100, 48_000, 96_000] {
            let pcm = decode(&wav(rate, rate)).unwrap();
            assert_eq!(pcm.len(), 16_000);
            assert!(pcm.iter().all(|x| x.abs() <= 0.25));
            assert!(pcm.contains(&0.25) && pcm.contains(&-0.25));
        }
    }

    #[test]
    fn malformed_silent_and_overlong_recordings_are_rejected() {
        let mut silent = wav(16_000, 1600);
        silent[44..].fill(0);
        let mut stereo = wav(48_000, 4800);
        stereo[22] = 2;
        let mut truncated = wav(48_000, 4800);
        truncated.pop();
        for bad in [
            Vec::new(),
            silent,
            stereo,
            truncated,
            wav(0, 4),
            wav(16000, 480001),
        ] {
            assert!(decode(&bad).is_err());
        }
    }
}
