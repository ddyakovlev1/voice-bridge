//! Распознавание речи: GigaAM-v4 e2e RNN-T (int8) на ONNX Runtime, только процессор.

mod chunks;
mod features;
mod runtime;
pub mod wav;

use std::fmt;
use std::fs;
use std::path::Path;

use ort::session::{Session, SessionInputValue};
use ort::value::{DynValue, Tensor, TensorElementType};

use crate::lang::tr;

pub use runtime::init_runtime;

pub const SAMPLE_RATE: u32 = 16_000;

const ENCODER_FILE: &str = "v4_rnnt_encoder.int8.onnx";
const DECODER_FILE: &str = "v4_rnnt_e2e_decoder.int8.onnx";
const JOINT_FILE: &str = "v4_rnnt_e2e_joint.int8.onnx";
const VOCAB_FILE: &str = "v4_rnnt_e2e_vocab.txt";

const HIDDEN: usize = 320;
const MAX_TOKENS_PER_FRAME: usize = 10;

/// Сообщение об ошибке, готовое для показа пользователю.
#[derive(Debug, Clone)]
pub struct Error(String);

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    fn new(message: impl Into<String>) -> Self {
        Error(message.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

fn model_error<R>(error: ort::Error<R>) -> Error {
    Error::new(format!(
        "{}: {error}",
        tr("ошибка ONNX Runtime", "ONNX Runtime error")
    ))
}

struct Vocabulary {
    tokens: Vec<String>,
    blank: usize,
}

impl Vocabulary {
    /// Строки вида `<токен> <номер>`.
    fn parse(text: &str) -> Result<Self> {
        let broken = || {
            Error::new(format!(
                "{} {VOCAB_FILE}",
                tr("испорчен словарь модели", "corrupted model vocabulary")
            ))
        };
        let mut tokens = Vec::new();
        for line in text.lines().filter(|l| !l.is_empty()) {
            let (token, id) = line.rsplit_once(' ').ok_or_else(broken)?;
            if id.parse() != Ok(tokens.len()) {
                return Err(broken());
            }
            tokens.push(token.replace('▁', " "));
        }
        let blank = tokens
            .iter()
            .position(|t| t == "<blk>")
            .ok_or_else(broken)?;
        Ok(Vocabulary { tokens, blank })
    }

    fn decode(&self, ids: &[usize]) -> String {
        let text: String = ids
            .iter()
            .filter_map(|&id| self.tokens.get(id))
            .map(String::as_str)
            .collect();
        text.trim().to_string()
    }
}

/// Загруженная модель. Удаление освобождает занятую ею память.
pub struct Engine {
    encoder: Session,
    decoder: Session,
    joint: Session,
    vocabulary: Vocabulary,
    features: features::Extractor,
}

impl Engine {
    /// Нужен предварительный вызов [`init_runtime`].
    pub fn load(model_dir: &Path) -> Result<Engine> {
        for file in [ENCODER_FILE, DECODER_FILE, JOINT_FILE, VOCAB_FILE] {
            if !model_dir.join(file).is_file() {
                return Err(Error::new(format!(
                    "{} {}. {}",
                    tr("не найден файл модели", "model file not found"),
                    model_dir.join(file).display(),
                    tr("Запустите setup.ps1", "Run setup.ps1")
                )));
            }
        }
        let vocabulary = fs::read_to_string(model_dir.join(VOCAB_FILE)).map_err(|e| {
            Error::new(format!(
                "{}: {e}",
                tr(
                    "не прочитан словарь модели",
                    "cannot read the model vocabulary"
                )
            ))
        })?;
        Ok(Engine {
            vocabulary: Vocabulary::parse(&vocabulary)?,
            encoder: runtime::load_session(&model_dir.join(ENCODER_FILE))?,
            decoder: runtime::load_session(&model_dir.join(DECODER_FILE))?,
            joint: runtime::load_session(&model_dir.join(JOINT_FILE))?,
            features: features::Extractor::new(),
        })
    }

    /// Звук 16 кГц моно в диапазоне [-1, 1]. Возвращает сырой текст модели;
    /// длинную запись режет по паузам сам.
    pub fn transcribe(&mut self, samples_16k: &[f32]) -> Result<String> {
        let mut text = String::new();
        for chunk in chunks::split(samples_16k) {
            let part = self.transcribe_chunk(chunk)?;
            if !text.is_empty() && !part.is_empty() {
                text.push(' ');
            }
            text.push_str(&part);
        }
        Ok(text)
    }

    fn transcribe_chunk(&mut self, samples: &[f32]) -> Result<String> {
        let (mel, frames) = self.features.compute(samples);
        if frames == 0 {
            return Ok(String::new());
        }
        let (encoded, size, steps) = self.encode(mel, frames)?;
        let ids = self.decode(&encoded, size, steps)?;
        Ok(self.vocabulary.decode(&ids))
    }

    /// Выход энкодера: кадры подряд по `size` чисел, `steps` кадров.
    fn encode(&mut self, mel: Vec<f32>, frames: usize) -> Result<(Vec<f32>, usize, usize)> {
        let length = int_tensor(&self.encoder, "length", [1], frames as i64)?;
        let signal = Tensor::from_array(([1, features::MELS, frames], mel)).map_err(model_error)?;
        let outputs = self
            .encoder
            .run(vec![
                ("audio_signal", SessionInputValue::from(signal)),
                ("length", SessionInputValue::from(length)),
            ])
            .map_err(model_error)?;

        let (shape, data) = outputs["encoded"]
            .try_extract_tensor::<f32>()
            .map_err(model_error)?;
        let (size, total) = (shape[1] as usize, shape[2] as usize);
        let encoded_len = &outputs["encoded_len"];
        let steps = match encoded_len.try_extract_tensor::<i32>() {
            Ok((_, value)) => value[0] as usize,
            Err(_) => {
                encoded_len
                    .try_extract_tensor::<i64>()
                    .map_err(model_error)?
                    .1[0] as usize
            }
        }
        .min(total);

        // [D, T'] -> [T', D]
        let mut encoded = vec![0.0; steps * size];
        for t in 0..steps {
            for d in 0..size {
                encoded[t * size + d] = data[d * total + t];
            }
        }
        Ok((encoded, size, steps))
    }

    /// Шаг декодера: выход и новое состояние.
    fn predict(&mut self, token: usize, h: &[f32], c: &[f32]) -> Result<[Vec<f32>; 3]> {
        let x = int_tensor(&self.decoder, "x", [1, 1], token as i64)?;
        let h = Tensor::from_array(([1, 1, HIDDEN], h.to_vec())).map_err(model_error)?;
        let c = Tensor::from_array(([1, 1, HIDDEN], c.to_vec())).map_err(model_error)?;
        let outputs = self
            .decoder
            .run(vec![
                ("x", SessionInputValue::from(x)),
                ("h.1", SessionInputValue::from(h)),
                ("c.1", SessionInputValue::from(c)),
            ])
            .map_err(model_error)?;
        let get = |name: &str| -> Result<Vec<f32>> {
            let (_, data) = outputs[name]
                .try_extract_tensor::<f32>()
                .map_err(model_error)?;
            Ok(data.to_vec())
        };
        Ok([get("dec")?, get("h")?, get("c")?])
    }

    /// Самый вероятный токен для пары «кадр энкодера — выход декодера».
    fn best_token(&mut self, frame: &[f32], predicted: &[f32]) -> Result<usize> {
        let enc = Tensor::from_array(([1, frame.len(), 1], frame.to_vec())).map_err(model_error)?;
        let dec = Tensor::from_array(([1, predicted.len(), 1], predicted.to_vec()))
            .map_err(model_error)?;
        let outputs = self
            .joint
            .run(vec![
                ("enc", SessionInputValue::from(enc)),
                ("dec", SessionInputValue::from(dec)),
            ])
            .map_err(model_error)?;
        let (_, logits) = outputs["joint"]
            .try_extract_tensor::<f32>()
            .map_err(model_error)?;
        Ok(logits
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map_or(self.vocabulary.blank, |(i, _)| i))
    }

    /// Жадное декодирование RNN-T.
    fn decode(&mut self, encoded: &[f32], size: usize, steps: usize) -> Result<Vec<usize>> {
        let blank = self.vocabulary.blank;
        let zeros = vec![0.0; HIDDEN];
        // состояние меняется только после небланкового токена
        let [mut predicted, mut h, mut c] = self.predict(blank, &zeros, &zeros)?;
        let mut ids = Vec::new();
        for t in 0..steps {
            let frame = &encoded[t * size..(t + 1) * size];
            for _ in 0..MAX_TOKENS_PER_FRAME {
                let token = self.best_token(frame, &predicted)?;
                if token == blank {
                    break;
                }
                ids.push(token);
                [predicted, h, c] = self.predict(token, &h, &c)?;
            }
        }
        Ok(ids)
    }
}

/// Целочисленный вход того типа, который объявлен в самой модели.
fn int_tensor<const N: usize>(
    session: &Session,
    name: &str,
    shape: [usize; N],
    value: i64,
) -> Result<DynValue> {
    let declared = session
        .inputs()
        .iter()
        .find(|i| i.name() == name)
        .and_then(|i| i.dtype().tensor_type());
    let count = shape.iter().product();
    Ok(match declared {
        Some(TensorElementType::Int32) => Tensor::from_array((shape, vec![value as i32; count]))
            .map_err(model_error)?
            .into_dyn(),
        _ => Tensor::from_array((shape, vec![value; count]))
            .map_err(model_error)?
            .into_dyn(),
    })
}
