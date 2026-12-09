//! Turning what the sound card gives (any rate, any channel count) into
//! what whisper wants: 16 kHz mono, and a WAV file to send it in.

pub const RATE: u32 = 16_000;

/// Mixes interleaved frames down to one channel.
pub fn downmix(interleaved: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return interleaved.to_vec();
    }
    interleaved.chunks_exact(channels).map(|f| f.iter().sum::<f32>() / channels as f32).collect()
}

/// A streaming linear resampler to 16 kHz. Keeps its position between
/// calls, so blocks of any size join without clicks.
pub struct Resampler {
    step: f64,
    pos: f64,
    last: f32,
}

impl Resampler {
    pub fn new(from_rate: u32) -> Self {
        Self { step: from_rate as f64 / RATE as f64, pos: 0.0, last: 0.0 }
    }

    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if input.is_empty() {
            return;
        }
        if (self.step - 1.0).abs() < 1e-9 {
            out.extend_from_slice(input);
            return;
        }
        // Positions are relative to `input`, with -1 being the last sample
        // of the previous block.
        let at = |i: isize| if i < 0 { self.last } else { input[i as usize] };
        while self.pos < input.len() as f64 - 1.0 + 1e-9 {
            let i = self.pos.floor() as isize;
            let frac = (self.pos - i as f64) as f32;
            let a = at(i);
            let b = if (i + 1) as usize >= input.len() { input[input.len() - 1] } else { at(i + 1) };
            out.push(a + (b - a) * frac);
            self.pos += self.step;
        }
        self.pos -= input.len() as f64;
        self.last = input[input.len() - 1];
    }
}

/// 16-bit PCM WAV, mono, 16 kHz.
pub fn wav(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data_len as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&1u16.to_le_bytes()); // mono
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    b
}

/// Root mean square of a block: how loud it is.
pub fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downmixes_stereo() {
        assert_eq!(downmix(&[1.0, 0.0, 0.5, 0.5], 2), vec![0.5, 0.5]);
        assert_eq!(downmix(&[0.3], 1), vec![0.3]);
    }

    #[test]
    fn resamples_48k_to_16k_across_blocks() {
        let mut r = Resampler::new(48_000);
        let mut out = Vec::new();
        let ramp: Vec<f32> = (0..4800).map(|i| i as f32).collect();
        for block in ramp.chunks(441) {
            r.push(block, &mut out);
        }
        assert!((out.len() as i64 - 1600).abs() <= 1, "{}", out.len());
        // A ramp stays a ramp: every third input sample.
        for (k, v) in out.iter().enumerate().take(1500) {
            assert!((v - (k * 3) as f32).abs() < 0.01, "{k}: {v}");
        }
    }

    #[test]
    fn resamples_44k1() {
        let mut r = Resampler::new(44_100);
        let mut out = Vec::new();
        r.push(&vec![0.25; 44_100], &mut out);
        assert!((out.len() as i64 - 16_000).abs() <= 1);
        assert!(out.iter().all(|v| (v - 0.25).abs() < 1e-6));
    }

    #[test]
    fn writes_a_wav_header() {
        let w = wav(&[0.0, 1.0, -1.0]);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(w.len(), 44 + 6);
        assert_eq!(i16::from_le_bytes([w[46], w[47]]), 32767);
    }
}
