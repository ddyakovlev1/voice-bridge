//! Чтение wav и приведение звука к 16 кГц моно.

use std::path::Path;

use rubato::{FftFixedIn, Resampler};

use super::{Error, Result, SAMPLE_RATE};
use crate::lang::tr;

/// Любой PCM или float wav → 16 кГц моно в диапазоне [-1, 1].
pub fn read_16k(path: &Path) -> Result<Vec<f32>> {
    let broken = |e: hound::Error| {
        Error::new(format!(
            "{} {}: {e}",
            tr("не прочитан wav-файл", "cannot read wav file"),
            path.display()
        ))
    };
    let mut reader = hound::WavReader::open(path).map_err(broken)?;
    let spec = reader.spec();
    let interleaved: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .collect::<std::result::Result<_, _>>()
            .map_err(broken)?,
        hound::SampleFormat::Int => {
            let scale = 1.0 / (1u64 << (spec.bits_per_sample.max(1) - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|s| s.map(|v| v as f32 * scale))
                .collect::<std::result::Result<_, _>>()
                .map_err(broken)?
        }
    };
    let channels = usize::from(spec.channels.max(1));
    let mono: Vec<f32> = interleaved
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect();
    resample_to_16k(&mono, spec.sample_rate)
}

/// Моно с частотой `rate` → 16 кГц.
pub fn resample_to_16k(samples: &[f32], rate: u32) -> Result<Vec<f32>> {
    if rate == SAMPLE_RATE || samples.is_empty() {
        return Ok(samples.to_vec());
    }
    let failed = |e: &dyn std::fmt::Display| {
        Error::new(format!(
            "{} {rate} {}: {e}",
            tr("не пересчитывается частота", "cannot resample from"),
            tr("Гц", "Hz")
        ))
    };
    let mut resampler = FftFixedIn::<f32>::new(rate as usize, SAMPLE_RATE as usize, 1024, 2, 1)
        .map_err(|e| failed(&e))?;
    let delay = resampler.output_delay();
    let expected = (samples.len() as u64 * u64::from(SAMPLE_RATE) / u64::from(rate)) as usize;
    let mut output = Vec::with_capacity(delay + expected + 1024);
    let mut rest = samples;
    while output.len() < delay + expected {
        let need = resampler.input_frames_next();
        let block = if rest.len() >= need {
            let (head, tail) = rest.split_at(need);
            rest = tail;
            resampler.process(&[head], None)
        } else if rest.is_empty() {
            resampler.process_partial::<&[f32]>(None, None)
        } else {
            let tail = std::mem::take(&mut rest);
            resampler.process_partial(Some(&[tail]), None)
        }
        .map_err(|e| failed(&e))?;
        output.extend_from_slice(&block[0]);
    }
    Ok(output[delay..delay + expected].to_vec())
}
