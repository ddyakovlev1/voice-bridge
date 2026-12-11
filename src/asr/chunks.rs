//! Нарезка длинной записи по паузам.

use super::SAMPLE_RATE;

/// Модель рассчитана на фразы не длиннее 25 с.
const MAX: usize = 25 * SAMPLE_RATE as usize;
/// Паузу ищем во второй половине куска, чтобы не плодить обрывки.
const MIN: usize = MAX / 2;
const STEP: usize = SAMPLE_RATE as usize / 100;
/// Пауза — самые тихие 0,3 с.
const PAUSE: usize = 30 * STEP;

pub fn split(mut samples: &[f32]) -> Vec<&[f32]> {
    let mut chunks = Vec::new();
    while samples.len() > MAX {
        let (head, tail) = samples.split_at(quietest_point(&samples[..MAX]));
        chunks.push(head);
        samples = tail;
    }
    chunks.push(samples);
    chunks
}

/// Середина самого тихого отрезка; из равных берётся самый поздний.
fn quietest_point(samples: &[f32]) -> usize {
    let energy =
        |start: usize| -> f32 { samples[start..start + PAUSE].iter().map(|s| s * s).sum() };
    (MIN..=samples.len() - PAUSE)
        .step_by(STEP)
        .map(|start| (start, energy(start)))
        .min_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
        .map_or(samples.len(), |(start, _)| start + PAUSE / 2)
}
