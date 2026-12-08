//! Microphone capture. Records the whole utterance, then hands back 16 kHz mono f32.

use std::sync::{Arc, Mutex, PoisonError};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

/// Whisper's required input rate.
pub const WHISPER_RATE: usize = 16_000;

type Buffer = Arc<Mutex<Vec<f32>>>;

/// A live microphone stream. Capture stops when it is finished or dropped.
pub struct Recording {
    stream: cpal::Stream,
    mono: Buffer,
    rate: usize,
}

impl Recording {
    /// Stops capture and returns the audio resampled to [`WHISPER_RATE`].
    pub fn finish(self) -> Vec<f32> {
        drop(self.stream);
        let mono = std::mem::take(&mut *self.mono.lock().unwrap_or_else(PoisonError::into_inner));
        resample(&mono, self.rate)
    }
}

/// Names of the available input devices.
pub fn mics() -> Vec<String> {
    cpal::default_host().input_devices().map_or_else(
        |_| Vec::new(),
        |devices| {
            devices
                .filter_map(|d| d.description().ok())
                .map(|d| d.name().to_owned())
                .collect()
        },
    )
}

/// Starts recording from the named mic, or the system default when `None`.
pub fn start(mic: Option<&str>) -> Result<Recording, String> {
    let host = cpal::default_host();
    let device = match mic {
        Some(name) => host
            .input_devices()
            .map_err(|e| e.to_string())?
            .find(|d| d.description().is_ok_and(|desc| desc.name() == name)),
        None => host.default_input_device(),
    }
    .ok_or("Microphone not found")?;
    let supported = device.default_input_config().map_err(|e| e.to_string())?;
    let config = supported.config();
    let mono = Buffer::default();
    let stream = match supported.sample_format() {
        SampleFormat::F32 => open::<f32>(&device, &config, &mono),
        SampleFormat::I16 => open::<i16>(&device, &config, &mono),
        SampleFormat::I32 => open::<i32>(&device, &config, &mono),
        other => return Err(format!("Unsupported sample format: {other}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    let rate = usize::try_from(config.sample_rate).map_err(|e| e.to_string())?;
    Ok(Recording { stream, mono, rate })
}

/// Opens an input stream that downmixes every frame to mono as it arrives.
fn open<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mono: &Buffer,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = config.channels;
    let mono = Arc::clone(mono);
    let on_data =
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            let frames = data.chunks_exact(usize::from(channels));
            let mut mono = mono.lock().unwrap_or_else(PoisonError::into_inner);
            mono.extend(frames.map(|f| {
                f.iter().map(|&s| s.to_sample::<f32>()).sum::<f32>() / f32::from(channels)
            }));
        };
    let on_error = |e: cpal::Error| eprintln!("audio: {e}");
    device
        .build_input_stream(*config, on_data, on_error, None)
        .map_err(|e| e.to_string())
}

/// Resamples to [`WHISPER_RATE`] by averaging the input samples that fall in each
/// output slot. Averaging is a box low-pass filter, so downsampling does not alias
/// the way plain linear interpolation does.
pub fn resample(input: &[f32], rate: usize) -> Vec<f32> {
    let slot = |i: usize| i * rate / WHISPER_RATE;
    (0..input.len() * WHISPER_RATE / rate)
        .map(|i| {
            let window = input
                .get(slot(i)..slot(i + 1).max(slot(i) + 1).min(input.len()))
                .unwrap_or_default();
            let (sum, count) = window
                .iter()
                .fold((0.0, 0.0), |(sum, count), s| (sum + s, count + 1.0));
            sum / count
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{resample, WHISPER_RATE};

    #[test]
    fn keeps_16k_unchanged() {
        let input = [0.1, -0.2, 0.3];
        assert_eq!(resample(&input, WHISPER_RATE), input);
    }

    #[test]
    fn averages_each_slot_when_downsampling() {
        assert_eq!(
            resample(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0], 48_000),
            [2.0, 5.0]
        );
    }

    #[test]
    fn handles_uneven_ratios_and_upsampling() {
        assert_eq!(resample(&[0.5; 441], 44_100).len(), 160);
        assert_eq!(resample(&[1.0, 3.0], 8_000), [1.0, 1.0, 3.0, 3.0]);
        assert!(resample(&[], 48_000).is_empty());
    }
}
