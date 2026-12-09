//! Cuts a 16 kHz stream into utterances by loudness: a speech start, a
//! partial every few hundred milliseconds while someone talks (for live
//! captions), and the final piece after a pause. The noise floor adapts, so
//! a fan or a quiet room doesn't count as speech.

use super::audio::{rms, RATE};
use std::collections::VecDeque;

const FRAME: usize = (RATE / 50) as usize; // 20 ms
const FRAME_MS: u32 = 20;

#[derive(Clone, Debug)]
pub struct VadConfig {
    /// A partial is sent this often while someone speaks.
    pub partial_every_ms: u32,
    /// No partial for less speech than this (whisper guesses on very short audio).
    pub min_partial_ms: u32,
    /// Silence that closes an utterance.
    pub end_silence_ms: u32,
    /// Long speech is cut here so captions and notes keep moving.
    pub max_segment_ms: u32,
    /// Utterances with less voiced audio than this are dropped (a cough, a click).
    pub min_speech_ms: u32,
}

impl Default for VadConfig {
    fn default() -> Self {
        Self { partial_every_ms: 400, min_partial_ms: 600, end_silence_ms: 500, max_segment_ms: 12_000, min_speech_ms: 250 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum VadEvent {
    /// The utterance so far, while it goes on.
    Partial { id: u64, start_ms: u64, samples: Vec<f32> },
    /// The whole utterance.
    Final { id: u64, start_ms: u64, end_ms: u64, samples: Vec<f32> },
    /// Partials were sent for this id but it turned out not to be speech.
    Discard { id: u64 },
}

pub struct Segmenter {
    cfg: VadConfig,
    pending: Vec<f32>,
    floor: f32,
    /// Samples since the stream started.
    clock: u64,
    preroll: VecDeque<f32>,
    voiced_run: u32,
    /// Frames heard before the floor is trusted.
    calibration: Vec<f32>,
    seg: Option<Segment>,
    next_id: u64,
}

struct Segment {
    id: u64,
    start: u64,
    samples: Vec<f32>,
    voiced_ms: u32,
    silence_ms: u32,
    since_partial_ms: u32,
    partial_sent: bool,
}

const PREROLL: usize = (RATE / 1000 * 200) as usize;
const START_FRAMES: u32 = 3;
/// The first 200 ms set the noise floor.
const CALIBRATION_FRAMES: usize = 10;
const MIN_LEVEL: f32 = 0.004;

impl Segmenter {
    pub fn new(cfg: VadConfig) -> Self {
        Self { cfg, pending: Vec::new(), floor: 0.002, clock: 0, preroll: VecDeque::with_capacity(PREROLL), voiced_run: 0, calibration: Vec::new(), seg: None, next_id: 1 }
    }

    /// Feeds 16 kHz mono samples; returns what happened.
    pub fn push(&mut self, samples: &[f32]) -> Vec<VadEvent> {
        let mut events = Vec::new();
        self.pending.extend_from_slice(samples);
        let mut offset = 0;
        while self.pending.len() - offset >= FRAME {
            let frame: Vec<f32> = self.pending[offset..offset + FRAME].to_vec();
            offset += FRAME;
            self.frame(&frame, &mut events);
        }
        self.pending.drain(..offset);
        events
    }

    /// Closes the utterance in progress, as when the meeting ends.
    pub fn flush(&mut self) -> Vec<VadEvent> {
        let mut events = Vec::new();
        self.close(&mut events);
        events
    }

    fn voiced(&self, level: f32) -> bool {
        level > (self.floor * 3.0).max(MIN_LEVEL)
    }

    fn frame(&mut self, frame: &[f32], events: &mut Vec<VadEvent>) {
        let level = rms(frame);
        self.clock += frame.len() as u64;
        if self.calibration.len() < CALIBRATION_FRAMES {
            self.calibration.push(level);
            self.floor = self.calibration.iter().sum::<f32>() / self.calibration.len() as f32;
            return;
        }
        let voiced = self.voiced(level);
        // Down fast in quiet, up very slowly in speech: a new steady noise
        // stops counting after a while, a long talk still counts.
        self.floor = if voiced { self.floor * 0.9995 + level * 0.0005 } else { self.floor * 0.95 + level * 0.05 };
        match self.seg.as_mut() {
            None => {
                self.preroll.extend(frame.iter().copied());
                while self.preroll.len() > PREROLL {
                    self.preroll.pop_front();
                }
                self.voiced_run = if voiced { self.voiced_run + 1 } else { 0 };
                if self.voiced_run >= START_FRAMES {
                    let samples: Vec<f32> = self.preroll.drain(..).collect();
                    let start = self.clock - samples.len() as u64;
                    self.seg = Some(Segment {
                        id: self.next_id,
                        start,
                        samples,
                        voiced_ms: START_FRAMES * FRAME_MS,
                        silence_ms: 0,
                        since_partial_ms: 0,
                        partial_sent: false,
                    });
                    self.next_id += 1;
                    self.voiced_run = 0;
                }
            }
            Some(seg) => {
                seg.samples.extend_from_slice(frame);
                seg.since_partial_ms += FRAME_MS;
                if voiced {
                    seg.voiced_ms += FRAME_MS;
                    seg.silence_ms = 0;
                } else {
                    seg.silence_ms += FRAME_MS;
                }
                let len_ms = (seg.samples.len() as u64 * 1000 / RATE as u64) as u32;
                if seg.silence_ms >= self.cfg.end_silence_ms {
                    self.close(events);
                } else if len_ms >= self.cfg.max_segment_ms {
                    // Cut and carry on: the speaker hasn't stopped.
                    self.close(events);
                    self.seg = Some(Segment {
                        id: self.next_id,
                        start: self.clock,
                        samples: Vec::new(),
                        voiced_ms: 0,
                        silence_ms: 0,
                        since_partial_ms: 0,
                        partial_sent: false,
                    });
                    self.next_id += 1;
                } else if seg.since_partial_ms >= self.cfg.partial_every_ms && seg.voiced_ms >= self.cfg.min_partial_ms && seg.silence_ms == 0 {
                    seg.since_partial_ms = 0;
                    seg.partial_sent = true;
                    events.push(VadEvent::Partial { id: seg.id, start_ms: seg.start * 1000 / RATE as u64, samples: seg.samples.clone() });
                }
            }
        }
    }

    fn close(&mut self, events: &mut Vec<VadEvent>) {
        let Some(mut seg) = self.seg.take() else { return };
        if seg.voiced_ms < self.cfg.min_speech_ms {
            if seg.partial_sent {
                events.push(VadEvent::Discard { id: seg.id });
            }
            return;
        }
        // Keep 200 ms of the trailing silence, drop the rest.
        let trailing = (seg.silence_ms.saturating_sub(200) as usize) * (RATE as usize / 1000);
        seg.samples.truncate(seg.samples.len().saturating_sub(trailing));
        let start_ms = seg.start * 1000 / RATE as u64;
        let end_ms = start_ms + seg.samples.len() as u64 * 1000 / RATE as u64;
        events.push(VadEvent::Final { id: seg.id, start_ms, end_ms, samples: seg.samples });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(ms: u32, amp: f32) -> Vec<f32> {
        (0..(RATE / 1000 * ms)).map(|i| amp * ((i as f32) * 0.07).sin()).collect()
    }

    fn noise(ms: u32, amp: f32) -> Vec<f32> {
        // Deterministic hiss.
        let mut x: u32 = 12345;
        (0..(RATE / 1000 * ms))
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                amp * ((x >> 16) as f32 / 32768.0 - 1.0)
            })
            .collect()
    }

    #[test]
    fn finds_one_utterance_with_partials() {
        let mut s = Segmenter::new(VadConfig::default());
        let mut events = s.push(&noise(1000, 0.001));
        events.extend(s.push(&tone(2000, 0.2)));
        events.extend(s.push(&noise(1000, 0.001)));
        let partials = events.iter().filter(|e| matches!(e, VadEvent::Partial { .. })).count();
        assert!(partials >= 3, "{partials}");
        let finals: Vec<_> = events.iter().filter_map(|e| if let VadEvent::Final { start_ms, end_ms, .. } = e { Some((*start_ms, *end_ms)) } else { None }).collect();
        assert_eq!(finals.len(), 1);
        let (start, end) = finals[0];
        assert!((750..=1000).contains(&start), "{start}");
        assert!((2950..=3300).contains(&end), "{end}");
    }

    #[test]
    fn ignores_steady_noise_and_clicks() {
        let mut s = Segmenter::new(VadConfig::default());
        let mut events = s.push(&noise(3000, 0.02));
        events.extend(s.push(&tone(100, 0.3)));
        events.extend(s.push(&noise(1000, 0.02)));
        events.extend(s.flush());
        assert!(events.iter().all(|e| !matches!(e, VadEvent::Final { .. })), "{events:?}");
    }

    #[test]
    fn cuts_long_speech() {
        let mut s = Segmenter::new(VadConfig { max_segment_ms: 3000, ..Default::default() });
        let mut events = s.push(&noise(500, 0.001));
        events.extend(s.push(&tone(7000, 0.2)));
        events.extend(s.flush());
        let finals = events.iter().filter(|e| matches!(e, VadEvent::Final { .. })).count();
        assert_eq!(finals, 3);
    }
}
