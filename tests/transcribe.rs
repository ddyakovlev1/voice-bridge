//! `voice-bridge.exe --transcribe` целиком. Нужны модель и библиотека в `dist\` (setup.ps1).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const FIXTURE: &str = "tests/fixtures/privet-16k-mono.wav";

fn manifest(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

/// Отдельная папка с копией exe: программа ищет модель и dll рядом с собой.
fn install(name: &str, with_runtime: bool, with_model: bool) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("transcribe-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("model")).unwrap();
    fs::copy(
        env!("CARGO_BIN_EXE_voice-bridge"),
        dir.join("voice-bridge.exe"),
    )
    .unwrap();
    if with_runtime {
        link(
            &manifest("dist/onnxruntime.dll"),
            &dir.join("onnxruntime.dll"),
        );
    }
    if with_model {
        for file in fs::read_dir(manifest("dist/model")).expect("нет dist\\model: нужен setup.ps1")
        {
            let file = file.unwrap();
            link(&file.path(), &dir.join("model").join(file.file_name()));
        }
    }
    dir
}

/// Жёсткая ссылка, чтобы не копировать сотни мегабайт.
fn link(from: &Path, to: &Path) {
    assert!(from.is_file(), "нет {}: нужен setup.ps1", from.display());
    if fs::hard_link(from, to).is_err() {
        fs::copy(from, to).unwrap();
    }
}

fn run(dir: &Path, wav: &Path) -> Output {
    Command::new(dir.join("voice-bridge.exe"))
        .arg("--transcribe")
        .arg(wav)
        .current_dir(env!("CARGO_TARGET_TMPDIR"))
        .output()
        .unwrap()
}

fn text_of(output: &Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone())
        .unwrap()
        .trim()
        .to_string()
}

/// Слова без регистра, знаков и различия «е»/«ё».
fn words(text: &str) -> String {
    text.to_lowercase()
        .replace('ё', "е")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn assert_phrase(text: &str) {
    assert_eq!(
        words(text),
        "привет это проверка распознавания речи",
        "распознано: {text}"
    );
    assert!(text.starts_with('П'), "нет заглавной: {text}");
    assert!(text.ends_with('.'), "нет точки: {text}");
}

/// Отсчёты фикстуры (16 кГц моно, 16 бит).
fn fixture_samples() -> Vec<i16> {
    let mut reader = hound::WavReader::open(manifest(FIXTURE)).unwrap();
    reader.samples::<i16>().map(Result::unwrap).collect()
}

fn write_wav(path: &Path, rate: u32, channels: u16, samples: &[i16]) {
    let spec = hound::WavSpec {
        channels,
        sample_rate: rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).unwrap();
    for &sample in samples {
        for _ in 0..channels {
            writer.write_sample(sample).unwrap();
        }
    }
    writer.finalize().unwrap();
}

/// Линейная интерполяция на другую частоту.
fn upsample(samples: &[i16], rate: u32) -> Vec<i16> {
    let count = samples.len() * rate as usize / 16_000;
    (0..count)
        .map(|i| {
            let at = i as f64 * 16_000.0 / f64::from(rate);
            let left = at as usize;
            let a = f64::from(samples[left]);
            let b = f64::from(samples[(left + 1).min(samples.len() - 1)]);
            (a + (b - a) * at.fract()) as i16
        })
        .collect()
}

#[test]
fn russian_wav_is_printed_with_punctuation() {
    let dir = install("short", true, true);
    assert_phrase(&text_of(&run(&dir, &manifest(FIXTURE))));
}

#[test]
fn other_sample_rates_and_stereo_are_accepted() {
    let dir = install("formats", true, true);
    let samples = fixture_samples();
    for (rate, channels) in [(44_100, 1), (44_100, 2), (48_000, 1), (48_000, 2)] {
        let wav = dir.join(format!("{rate}-{channels}.wav"));
        write_wav(&wav, rate, channels, &upsample(&samples, rate));
        assert_phrase(&text_of(&run(&dir, &wav)));
    }
}

#[test]
fn recording_longer_than_25_seconds_is_recognized_whole() {
    let dir = install("long", true, true);
    let phrase = fixture_samples();
    let pause = vec![0i16; 8_000];
    let mut samples = Vec::new();
    let mut count = 0;
    while samples.len() < 60 * 16_000 {
        samples.extend_from_slice(&phrase);
        samples.extend_from_slice(&pause);
        count += 1;
    }
    let wav = dir.join("long.wav");
    write_wav(&wav, 16_000, 1, &samples);
    let text = words(&text_of(&run(&dir, &wav)));
    assert_eq!(
        text,
        vec!["привет это проверка распознавания речи"; count].join(" ")
    );
}

#[test]
fn silence_prints_nothing() {
    let dir = install("silence", true, true);
    let wav = dir.join("silence.wav");
    write_wav(&wav, 16_000, 1, &[0; 32_000]);
    assert_eq!(text_of(&run(&dir, &wav)), "");
    write_wav(&wav, 16_000, 1, &[0; 100]);
    assert_eq!(text_of(&run(&dir, &wav)), "");
}

fn assert_fails_with(output: &Output, needle: &str) {
    let message = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{message}");
    assert!(message.contains(needle), "{message}");
    assert!(!message.contains("panicked"), "{message}");
}

#[test]
fn missing_runtime_or_model_is_reported() {
    let dir = install("no-dll", false, true);
    assert_fails_with(&run(&dir, &manifest(FIXTURE)), "onnxruntime.dll");

    let dir = install("no-model", true, false);
    assert_fails_with(&run(&dir, &manifest(FIXTURE)), "setup.ps1");

    // обрезанный файл модели
    fs::write(dir.join("model/v4_rnnt_e2e_vocab.txt"), "мусор").unwrap();
    for name in ["encoder", "e2e_decoder", "e2e_joint"] {
        fs::write(dir.join(format!("model/v4_rnnt_{name}.int8.onnx")), "мусор").unwrap();
    }
    assert_fails_with(&run(&dir, &manifest(FIXTURE)), "словар");

    fs::copy(
        manifest("dist/model/v4_rnnt_e2e_vocab.txt"),
        dir.join("model/v4_rnnt_e2e_vocab.txt"),
    )
    .unwrap();
    assert_fails_with(&run(&dir, &manifest(FIXTURE)), "не загружается модель");
}

#[test]
fn missing_wav_is_reported() {
    let dir = install("no-wav", true, true);
    assert_fails_with(&run(&dir, &dir.join("нет.wav")), "нет.wav");
}
