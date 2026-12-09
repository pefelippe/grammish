//! Captures the microphone (you) and the computer's sound (the others) as
//! two streams of 16 kHz mono. On Windows the computer's sound comes from
//! WASAPI loopback: an input stream opened on the output device. Each stream
//! runs on its own thread, rebuilt on the current default device after an
//! error (a headset plugged in or out).

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use grammish_core::meeting::audio::{downmix, Resampler};
use grammish_core::meeting::Speaker;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;

pub struct Chunk {
    pub speaker: Speaker,
    pub samples: Vec<f32>,
}

/// Both streams. Dropping it stops them.
pub struct Capture {
    stop: Arc<AtomicBool>,
    threads: Vec<std::thread::JoinHandle<()>>,
}

impl Capture {
    pub fn start(tx: Sender<Chunk>) -> Capture {
        Self::of(&[Speaker::Me, Speaker::Others], tx)
    }

    /// Only the microphone: for dictation.
    pub fn mic(tx: Sender<Chunk>) -> Capture {
        Self::of(&[Speaker::Me], tx)
    }

    fn of(speakers: &[Speaker], tx: Sender<Chunk>) -> Capture {
        let stop = Arc::new(AtomicBool::new(false));
        let threads = speakers
            .iter()
            .copied()
            .map(|speaker| {
                let (tx, stop) = (tx.clone(), stop.clone());
                std::thread::Builder::new().name(format!("capture-{speaker:?}")).spawn(move || run(speaker, tx, stop)).expect("capture thread")
            })
            .collect();
        Capture { stop, threads }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

fn run(speaker: Speaker, tx: Sender<Chunk>, stop: Arc<AtomicBool>) {
    // Loopback is a WASAPI feature; elsewhere only the microphone, for now.
    if cfg!(not(windows)) && speaker == Speaker::Others {
        return;
    }
    while !stop.load(Ordering::SeqCst) {
        let failed = Arc::new(AtomicBool::new(false));
        match open(speaker, tx.clone(), failed.clone()) {
            Ok(stream) => {
                while !stop.load(Ordering::SeqCst) && !failed.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(100));
                }
                drop(stream);
            }
            Err(e) => eprintln!("capture {speaker:?}: {e}"),
        }
        // Try again on whatever device is the default now.
        for _ in 0..10 {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

fn open(speaker: Speaker, tx: Sender<Chunk>, failed: Arc<AtomicBool>) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let (device, supported) = match speaker {
        Speaker::Me => {
            let d = host.default_input_device().ok_or("no microphone")?;
            let c = d.default_input_config().map_err(|e| e.to_string())?;
            (d, c)
        }
        // Loopback: the output device, opened for input.
        Speaker::Others => {
            let d = host.default_output_device().ok_or("no speakers")?;
            let c = d.default_output_config().map_err(|e| e.to_string())?;
            (d, c)
        }
    };
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let stream = match format {
        cpal::SampleFormat::F32 => build::<f32>(&device, &config, speaker, tx, failed),
        cpal::SampleFormat::I16 => build::<i16>(&device, &config, speaker, tx, failed),
        cpal::SampleFormat::I32 => build::<i32>(&device, &config, speaker, tx, failed),
        cpal::SampleFormat::U16 => build::<u16>(&device, &config, speaker, tx, failed),
        other => return Err(format!("unsupported sample format {other:?}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

fn build<T>(device: &cpal::Device, config: &cpal::StreamConfig, speaker: Speaker, tx: Sender<Chunk>, failed: Arc<AtomicBool>) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = config.channels as usize;
    let mut resampler = Resampler::new(config.sample_rate);
    let mut buf: Vec<f32> = Vec::new();
    let on_error = {
        let failed = failed.clone();
        move |e: cpal::Error| {
            // A dropped buffer is not worth reopening the device for.
            if e.kind() != cpal::ErrorKind::Xrun {
                eprintln!("capture {speaker:?}: {e}");
                failed.store(true, Ordering::SeqCst);
            }
        }
    };
    device
        .build_input_stream(
            config.clone(),
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                let floats: Vec<f32> = data.iter().map(|s| f32::from_sample_(*s)).collect();
                let mono = downmix(&floats, channels);
                buf.clear();
                resampler.push(&mono, &mut buf);
                if !buf.is_empty() && tx.send(Chunk { speaker, samples: buf.clone() }).is_err() {
                    failed.store(true, Ordering::SeqCst);
                }
            },
            on_error,
            None,
        )
        .map_err(|e| e.to_string())
}
