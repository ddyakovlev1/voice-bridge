//! Лог-мел-признаки в том виде, в каком их ждёт GigaAM-v4.

use std::f32::consts::PI;
use std::sync::Arc;

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

pub const MELS: usize = 64;
const WINDOW: usize = 320;
const HOP: usize = 160;
const BINS: usize = WINDOW / 2 + 1;

pub struct Extractor {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    /// `MELS` строк по `BINS` весов.
    filters: Vec<f32>,
}

fn hz_to_mel(hz: f32) -> f32 {
    2595.0 * (1.0 + hz / 700.0).log10()
}

fn mel_to_hz(mel: f32) -> f32 {
    700.0 * (10f32.powf(mel / 2595.0) - 1.0)
}

/// Треугольные фильтры по шкале HTK без нормировки, 0–8000 Гц.
fn mel_filters() -> Vec<f32> {
    let top = hz_to_mel(8000.0);
    let points: Vec<f32> = (0..MELS + 2)
        .map(|i| mel_to_hz(top * i as f32 / (MELS + 1) as f32))
        .collect();
    let mut filters = vec![0.0; MELS * BINS];
    for (m, row) in filters.as_chunks_mut::<BINS>().0.iter_mut().enumerate() {
        let (low, center, high) = (points[m], points[m + 1], points[m + 2]);
        for (bin, weight) in row.iter_mut().enumerate() {
            let hz = 8000.0 * bin as f32 / (BINS - 1) as f32;
            let rising = (hz - low) / (center - low);
            let falling = (high - hz) / (high - center);
            *weight = rising.min(falling).max(0.0);
        }
    }
    filters
}

impl Extractor {
    pub fn new() -> Self {
        Extractor {
            fft: FftPlanner::new().plan_fft_forward(WINDOW),
            // периодическое окно Ханна
            window: (0..WINDOW)
                .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / WINDOW as f32).cos())
                .collect(),
            filters: mel_filters(),
        }
    }

    /// Матрица `MELS` × число кадров (по строкам) и число кадров.
    pub fn compute(&self, samples: &[f32]) -> (Vec<f32>, usize) {
        if samples.len() < WINDOW {
            return (Vec::new(), 0);
        }
        let frames = (samples.len() - WINDOW) / HOP + 1;
        let mut mel = vec![0.0; MELS * frames];
        let mut buffer = vec![Complex::default(); WINDOW];
        let mut scratch = vec![Complex::default(); self.fft.get_inplace_scratch_len()];
        let mut power = [0.0f32; BINS];
        for t in 0..frames {
            let frame = &samples[t * HOP..t * HOP + WINDOW];
            for ((slot, &sample), &weight) in buffer.iter_mut().zip(frame).zip(&self.window) {
                *slot = Complex::new(sample * weight, 0.0);
            }
            self.fft.process_with_scratch(&mut buffer, &mut scratch);
            for (p, value) in power.iter_mut().zip(&buffer) {
                *p = value.norm_sqr();
            }
            for (m, filter) in self.filters.as_chunks::<BINS>().0.iter().enumerate() {
                let energy: f32 = filter.iter().zip(&power).map(|(w, p)| w * p).sum();
                mel[m * frames + t] = energy.clamp(1e-9, 1e9).ln();
            }
        }
        (mel, frames)
    }
}
