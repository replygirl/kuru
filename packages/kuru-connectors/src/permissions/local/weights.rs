//! CPU forward pass for the pinned, tied-embedding Qwen3 reviewer. Keep
//! both vocabulary lookups and output projection on the same quantized
//! matrix. A verdict needs at most two extra positions after prefill.
use anyhow::{Result, ensure};
use candle_core::{
    DType, Device, Tensor,
    quantized::{QMatMul, gguf_file::Content},
};
use candle_nn::{
    attention::{AttnMask, flash_attn},
    kv_cache::ConcatKvCache,
    ops::rms_norm,
    rotary_emb::rope,
};
use std::io::{Read, Seek};

const QUERY_HEADS: usize = 16;
const KV_HEADS: usize = 8;
const WIDTH: usize = 128;
const EPSILON: f32 = 1e-6;

pub(super) struct ModelWeights {
    words: QMatMul,
    layers: Vec<Layer>,
    norm: Tensor,
    cos: Tensor,
    sin: Tensor,
}

struct Layer {
    attention_norm: Tensor,
    query: QMatMul,
    key: QMatMul,
    value: QMatMul,
    query_norm: Tensor,
    key_norm: Tensor,
    projection: QMatMul,
    ffn_norm: Tensor,
    gate: QMatMul,
    up: QMatMul,
    down: QMatMul,
}

impl ModelWeights {
    pub(super) fn load(content: Content, reader: &mut (impl Read + Seek)) -> Result<Self> {
        ensure!(
            !content.tensor_infos.contains_key("output.weight"),
            "expected tied vocabulary"
        );
        let mut load = |name: &str| content.tensor(reader, name, &Device::Cpu);
        let words = QMatMul::QTensor(load("token_embd.weight")?.into());
        let norm = load("output_norm.weight")?.dequantize(&Device::Cpu)?;
        let mut layers = Vec::new();
        for i in 0..28 {
            let mut get = |name: &str| load(&format!("blk.{i}.{name}.weight"));
            layers.push(Layer {
                attention_norm: get("attn_norm")?.dequantize(&Device::Cpu)?,
                query: QMatMul::QTensor(get("attn_q")?.into()),
                key: QMatMul::QTensor(get("attn_k")?.into()),
                value: QMatMul::QTensor(get("attn_v")?.into()),
                query_norm: get("attn_q_norm")?.dequantize(&Device::Cpu)?,
                key_norm: get("attn_k_norm")?.dequantize(&Device::Cpu)?,
                projection: QMatMul::QTensor(get("attn_output")?.into()),
                ffn_norm: get("ffn_norm")?.dequantize(&Device::Cpu)?,
                gate: QMatMul::QTensor(get("ffn_gate")?.into()),
                up: QMatMul::QTensor(get("ffn_up")?.into()),
                down: QMatMul::QTensor(get("ffn_down")?.into()),
            });
        }

        // Precompute the rotary positions for one bounded review, using
        // the model's half-precision sin/cos table on the f32 CPU path.
        let half = WIDTH / 2;
        let frequencies: Vec<f32> = (0..half)
            .map(|i| 1.0 / 1_000_000f64.powf(i as f64 / half as f64) as f32)
            .collect();
        let positions = (super::MAX_INPUT + 2) as u32;
        let angles = Tensor::arange(0u32, positions, &Device::Cpu)?
            .to_dtype(DType::F16)?
            .unsqueeze(1)?
            .matmul(
                &Tensor::from_vec(frequencies, (1, half), &Device::Cpu)?.to_dtype(DType::F16)?,
            )?;
        Ok(Self {
            words,
            layers,
            norm,
            cos: angles.cos()?.to_dtype(DType::F32)?,
            sin: angles.sin()?.to_dtype(DType::F32)?,
        })
    }

    /// The cache belongs to one decision and drops on every exit path.
    pub(super) fn session(&self) -> Session<'_> {
        Session {
            model: self,
            cache: vec![ConcatKvCache::new(1); self.layers.len()],
            offset: 0,
        }
    }
}

pub(super) struct Session<'a> {
    model: &'a ModelWeights,
    cache: Vec<ConcatKvCache>,
    offset: usize,
}

impl Session<'_> {
    pub(super) fn logits(&mut self, tokens: &[u32]) -> Result<Vec<f32>> {
        let n = tokens.len();
        let cos = self.model.cos.narrow(0, self.offset, n)?;
        let sin = self.model.sin.narrow(0, self.offset, n)?;
        let ids = Tensor::new(tokens, &Device::Cpu)?.unsqueeze(0)?;
        let mut state = self.model.words.embedding(&ids)?;
        for (layer, cache) in self.model.layers.iter().zip(&mut self.cache) {
            let h = rms_norm(&state, &layer.attention_norm, EPSILON)?;
            let rotate = |w: &QMatMul, norm: &Tensor, heads| -> candle_core::Result<Tensor> {
                let rows = h.apply(w)?.reshape((1, n, heads, WIDTH))?;
                let rows = rms_norm(&rows, norm, EPSILON)?
                    .transpose(1, 2)?
                    .contiguous()?;
                rope(&rows, &cos, &sin)?.transpose(1, 2)?.contiguous()
            };
            let q = rotate(&layer.query, &layer.query_norm, QUERY_HEADS)?;
            let k = rotate(&layer.key, &layer.key_norm, KV_HEADS)?;
            let v = h.apply(&layer.value)?.reshape((1, n, KV_HEADS, WIDTH))?;
            let (k, v) = cache.append(&k, &v)?;
            let heads = flash_attn::<f32>(
                &q,
                &k,
                &v,
                1.0 / (WIDTH as f32).sqrt(),
                AttnMask::causal_with_offset(self.offset),
                None,
                None,
            )?;
            let joined = heads
                .transpose(1, 2)?
                .reshape((1, n, QUERY_HEADS * WIDTH))?;
            let residual = (state + joined.apply(&layer.projection)?)?;
            let h = rms_norm(&residual, &layer.ffn_norm, EPSILON)?;
            let gated = (h.apply(&layer.gate)?.silu()? * h.apply(&layer.up)?)?;
            state = (residual + gated.apply(&layer.down)?)?;
        }
        self.offset += n;
        let last = rms_norm(&state.narrow(1, n - 1, 1)?, &self.model.norm, EPSILON)?;
        Ok(last.apply(&self.model.words)?.flatten_all()?.to_vec1()?)
    }
}

// Exercise the real CPU forward pass with eight tokens and one attention
// block without downloading the optional model.
#[cfg(test)]
pub(super) fn miniature_model() -> Result<ModelWeights> {
    use candle_core::quantized::{GgmlDType, QTensor, gguf_file};
    use std::io::Cursor;

    const HIDDEN: usize = 32;
    let cpu = &Device::Cpu;
    let norm = |width| QTensor::quantize(&Tensor::ones(width, DType::F32, cpu)?, GgmlDType::F32);
    let matrix = |rows, cols| {
        let values = (0..rows * cols)
            .map(|i| ((i * 37 + 5) % 101) as f32 * 0.001 - 0.05)
            .collect::<Vec<_>>();
        QTensor::quantize(
            &Tensor::from_vec(values, (rows, cols), cpu)?,
            GgmlDType::Q8_0,
        )
    };
    let scale = norm(HIDDEN)?;
    let head_scale = norm(WIDTH)?;
    let words = matrix(8, HIDDEN)?;
    let query = matrix(QUERY_HEADS * WIDTH, HIDDEN)?;
    let kv = matrix(KV_HEADS * WIDTH, HIDDEN)?;
    let projection = matrix(HIDDEN, QUERY_HEADS * WIDTH)?;
    let feed = matrix(HIDDEN, HIDDEN)?;
    let mut names = vec![
        ("token_embd.weight".into(), &words),
        ("output_norm.weight".into(), &scale),
    ];
    for i in 0..28 {
        for (name, tensor) in [
            ("attn_norm", &scale),
            ("attn_q", &query),
            ("attn_k", &kv),
            ("attn_v", &kv),
            ("attn_q_norm", &head_scale),
            ("attn_k_norm", &head_scale),
            ("attn_output", &projection),
            ("ffn_norm", &scale),
            ("ffn_gate", &feed),
            ("ffn_up", &feed),
            ("ffn_down", &feed),
        ] {
            names.push((format!("blk.{i}.{name}.weight"), tensor));
        }
    }
    let tensors: Vec<_> = names.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    let mut reader = Cursor::new(Vec::new());
    gguf_file::write(&mut reader, &[], &tensors)?;
    reader.set_position(0);
    let mut model = ModelWeights::load(Content::read(&mut reader)?, &mut reader)?;
    model.layers.truncate(1);
    Ok(model)
}

#[test]
fn cached_tokens_match_a_fresh_prompt_and_keep_prior_reviews_private() -> Result<()> {
    // The paired sequences end with the same token, so a broken cache
    // cannot pass by returning only its embedding.
    let model = miniature_model()?;
    let mut active = model.session();
    active.logits(&[5, 2])?;
    let unrelated = model.session().logits(&[0, 4, 1])?;
    let cached = active.logits(&[1])?;
    let fresh = model.session().logits(&[5, 2, 1])?;
    assert_eq!(cached.len(), 8);
    assert!(
        cached
            .iter()
            .zip(&fresh)
            .all(|(a, b)| (a - b).abs() < 0.001)
    );
    assert!(
        cached
            .iter()
            .zip(&unrelated)
            .any(|(a, b)| (a - b).abs() > 0.01)
    );
    Ok(())
}
