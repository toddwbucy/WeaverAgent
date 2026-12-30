//! **The classifier's count of its working memory against the engine that it
//! counts** (`weaver-spu-Spec` section 11): one forward pass of the pinned
//! engine on the processor, over random weights, with a counter on the live
//! memory. A change of the engine's pin that takes more fails here.
//!
//! No card is asked. What a card's own allocator adds is not measured, and the
//! headroom stands for it. The first pass of the process is not counted, since
//! the processor's matrix routine takes a buffer in it that it keeps.
//! The shortest text here has 128 tokens. One of 16 took 30 KB more than is
//! counted, which the headroom covers many times over.
#![cfg(feature = "cuda")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

use candle_core::{DType, Device, Tensor};
use candle_nn::{VarBuilder, VarMap};
use candle_transformers::models::modernbert as engine;
use weaver_spu::family::modernbert::room::Shape;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

struct Counted;

// SAFETY: each call goes to the system's allocator as it came. The counters
// beside it touch no memory of the caller's.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let size = layout.size();
        PEAK.fetch_max(LIVE.fetch_add(size, SeqCst) + size, SeqCst);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), SeqCst);
        unsafe { System.dealloc(at, layout) }
    }
}

#[global_allocator]
static COUNTED: Counted = Counted;

/// The most that one forward pass over `tokens` tokens holds beside the model.
fn measured(shape: Shape, tokens: usize) -> u64 {
    let label = |a: &str, b: &str| (a.to_string(), b.to_string());
    let config = engine::Config {
        vocab_size: 100,
        hidden_size: shape.hidden as usize,
        num_hidden_layers: 3,
        num_attention_heads: shape.heads as usize,
        intermediate_size: shape.intermediate as usize,
        max_position_embeddings: shape.positions as usize,
        layer_norm_eps: 1e-5,
        pad_token_id: 0,
        global_attn_every_n_layers: 3,
        global_rope_theta: 160000.0,
        local_attention: 128,
        local_rope_theta: 10000.0,
        classifier_config: Some(engine::ClassifierConfig {
            id2label: [label("0", "a"), label("1", "b")].into(),
            label2id: [label("a", "0"), label("b", "1")].into(),
            classifier_pooling: engine::ClassifierPooling::CLS,
        }),
    };
    let load = |vb| engine::ModernBertForSequenceClassification::load(vb, &config).unwrap();
    let vars = VarMap::new();
    drop(load(VarBuilder::from_varmap(
        &vars,
        DType::F32,
        &Device::Cpu,
    )));
    // Weights that keep no graph, as a loaded file's do.
    let weights = vars.data().lock().unwrap();
    let weights = weights
        .iter()
        .map(|(name, var)| (name.clone(), var.as_detached_tensor()))
        .collect();
    let model = load(VarBuilder::from_tensors(weights, DType::F32, &Device::Cpu));
    let text = |tokens| Tensor::ones((1, tokens), DType::U32, &Device::Cpu).unwrap();
    let (first, text) = (text(128), text(tokens));
    model.forward(&first, &first).unwrap();
    let before = LIVE.load(SeqCst);
    PEAK.store(before, SeqCst);
    model.forward(&text, &text).unwrap();
    (PEAK.load(SeqCst) - before) as u64
}

/// Perturbation: count four tables in place of five, or leave out the masks,
/// and it fails.
#[test]
fn the_count_covers_the_engines_forward_pass() {
    let shape = |heads, hidden, intermediate| Shape {
        hidden,
        heads,
        intermediate,
        positions: 8192,
    };
    for (shape, tokens) in [
        (shape(12, 768, 1152), 128),
        (shape(12, 768, 1152), 512),
        (shape(16, 1024, 2624), 128),
        (shape(6, 384, 576), 512),
    ] {
        let (counted, measured) = (shape.working(tokens as u64), measured(shape, tokens));
        println!("{shape:?} {tokens}: counted {counted}, measured {measured}");
        assert!(counted >= measured, "{shape:?} {tokens}");
        assert!(
            tokens < 512 || counted < measured + measured / 10,
            "{shape:?} {tokens}"
        );
    }
}
