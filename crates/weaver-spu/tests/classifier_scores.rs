//! **The classifier's scores are the engine's own answer** (`weaver-spu-Spec`
//! section 11), on the processor, over a small model that this test writes.
//! The engine's head ends in its softmax, and what the classifier says is held
//! to that answer, for two labels and for more.
#![cfg(feature = "cuda")]

use std::collections::HashMap;

use candle_core::{DType, Device, Tensor};
use candle_nn::{VarBuilder, VarMap};
use candle_transformers::models::modernbert as engine;
use weaver_spu::family::modernbert::engine::{Classifier, ClassifyFault};

/// Two words and the unknown one, split at the space.
const TOKENIZER: &str = r#"{"version":"1.0","added_tokens":[],"normalizer":null,
    "pre_tokenizer":{"type":"Whitespace"},"post_processor":null,"decoder":null,
    "model":{"type":"WordLevel","vocab":{"[UNK]":0,"good":1,"day":2},"unk_token":"[UNK]"}}"#;

/// Perturbations: apply a softmax to the engine's answer once more, and each
/// row fails; hold a text to the model's own positions in place of the declared
/// bound, and the three words pass the bound of 2.
#[test]
fn the_classifier_answers_what_the_engines_head_says() {
    for count in [2, 3, 7] {
        let names: HashMap<String, String> = (0..count)
            .map(|index| (index.to_string(), format!("label-{index}")))
            .collect();
        let config = serde_json::json!({
            "vocab_size": 3, "hidden_size": 16, "num_hidden_layers": 2,
            "num_attention_heads": 2, "intermediate_size": 32,
            "max_position_embeddings": 32, "layer_norm_eps": 1e-5, "pad_token_id": 0,
            "global_attn_every_n_layers": 2, "global_rope_theta": 160000.0,
            "local_attention": 8, "local_rope_theta": 10000.0,
            "id2label": names,
            "label2id": names.iter().map(|(index, name)| (name.clone(), index.clone()))
                .collect::<HashMap<_, _>>(),
            "classifier_pooling": "mean",
        });
        let dir =
            std::env::temp_dir().join(format!("weaver-scores-{count}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.json"), config.to_string()).unwrap();
        std::fs::write(dir.join("tokenizer.json"), TOKENIZER).unwrap();
        let config: engine::Config = serde_json::from_value(config).unwrap();
        let vars = VarMap::new();
        let vb = VarBuilder::from_varmap(&vars, DType::F32, &Device::Cpu);
        let model = engine::ModernBertForSequenceClassification::load(vb, &config).unwrap();
        // The head's last layer is given, so that no draw of the rest makes
        // the scores come out even: label by label one step more.
        {
            let vars = vars.data().lock().unwrap();
            let weight = &vars["classifier.weight"];
            weight.set(&weight.zeros_like().unwrap()).unwrap();
            let steps = Tensor::arange(0f32, count as f32, &Device::Cpu).unwrap();
            vars["classifier.bias"].set(&steps).unwrap();
        }
        vars.save(dir.join("model.safetensors")).unwrap();

        let ids = Tensor::new(&[[1u32, 2, 0]], &Device::Cpu).unwrap();
        let mask = Tensor::ones((1, 3), DType::U32, &Device::Cpu).unwrap();
        let answer = model.forward(&ids, &mask).unwrap();
        let answer = answer.squeeze(0).unwrap().to_vec1::<f32>().unwrap();
        // The engine's answer is scores, and not all alike, or a second
        // softmax would leave them as they are.
        assert!(
            (answer.iter().sum::<f32>() - 1.0).abs() < 1e-5,
            "{answer:?}"
        );
        let even = 1.0 / count as f32;
        assert!(answer.iter().any(|s| (s - even).abs() > 0.02), "{answer:?}");

        let classifier = Classifier::admit(&dir, Device::Cpu, 32).unwrap();
        let scores = classifier.classify("good day there").unwrap();
        // The declared bound holds below the model's own, which is 32.
        let bounded = Classifier::admit(&dir, Device::Cpu, 2).unwrap();
        assert!(bounded.classify("good day").is_ok());
        assert!(matches!(
            bounded.classify("good day there"),
            Err(ClassifyFault::Oversized {
                requested: 3,
                bound: 2
            })
        ));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(scores.len(), count);
        for (index, ((label, score), said)) in scores.iter().zip(&answer).enumerate() {
            assert_eq!(*label, format!("label-{index}"));
            assert!(
                (score - f64::from(*said)).abs() < 1e-6,
                "{scores:?} {answer:?}"
            );
        }
    }
}
