//! conforms: spu-eval-callback-pinned-by-doctest
//!
//! The GGUF backend's residency half, per `weaver-spu-Spec` sections 3 and 4.1:
//! llama.cpp holds the model, the weights go to the binding's devices, and
//! dropping [`ResidentModel`] is what frees them. The decode half, the
//! [`crate::decoder::backend::Backend`] implementation over a llama.cpp
//! context, is the turn path's act and is not here.
//!
//! **The fork seam is a compile-time pin rather than a comment.** The fork
//! exists for one reason, the ggml scheduler's eval callback, which is the only
//! route to per-layer activations from a GGUF model without replacing the
//! engine, and the survey names this pin as the one thing standing between the
//! fork and a quiet loss. The doctest below calls the setter: it compiles
//! against the fork and fails to compile against the upstream crate, so
//! reverting the pin breaks the build rather than silently removing the
//! readout capability.
//!
//! ```
//! use llama_cpp_2::context::params::LlamaContextParams;
//! // The eval-callback seam: present in the fork, absent upstream. Reverting
//! // the pin makes this stop compiling, which is the pin firing. The callback
//! // is a real one and the assertion reads the state change, so the pin holds
//! // the seam open rather than only naming it.
//! unsafe extern "C" fn tap(
//!     _tensor: *mut llama_cpp_sys_2::ggml_tensor,
//!     _ask: bool,
//!     _user_data: *mut std::ffi::c_void,
//! ) -> bool {
//!     true
//! }
//! let params = LlamaContextParams::default();
//! assert!(!params.has_eval_callback());
//! let params = unsafe { params.with_eval_callback(Some(tap), std::ptr::null_mut()) };
//! assert!(params.has_eval_callback());
//! ```
//!
//! **The two loader shapes the Spec names cannot reach this module.** The one
//! entry is [`ResidentModel::load`], which takes the admission's proof, so a
//! bare `&str` or a `PathBuf` outside the admission path fails to compile:
//!
//! ```compile_fail,E0308
//! fn pin(path: &str) -> weaver_spu::decoder::gguf::ResidentModel {
//!     weaver_spu::decoder::gguf::ResidentModel::load(path).unwrap()
//! }
//! ```

use std::sync::OnceLock;

use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::context::params::{KvCacheType, LlamaContextParams};
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::{LlamaLoraAdapter, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::LlamaToken;
use llama_cpp_2::token::data::LlamaTokenData;
use llama_cpp_2::token::data_array::LlamaTokenDataArray;
use llama_cpp_2::token_type::LlamaTokenAttr;
use llama_cpp_2::vocab::LlamaVocab;

use crate::decoder::backend::{Backend, Blocks, DecodeFault, FlushMechanism, TokenId};
use crate::decoder::gguf_tap;
use crate::family::{MarkerTexts, Rendered, recover, stretches};
use crate::sampling::Sampling;
use llama_cpp_2::model::params::{LlamaModelParams, LlamaSplitMode};

use crate::division::Division;
use crate::residency::{Admission, AdmitRefusal};

/// The one llama.cpp backend this process holds.
///
/// `LlamaBackend::init` sets up global engine state and may be called once per
/// process, so it lives behind a `OnceLock`, the same one-owner discipline the
/// archived tree's own note records against itself. A failure is held as the
/// failure, so a second admit attempt reports the same fact instead of
/// re-initializing global state that half-exists.
static BACKEND: OnceLock<Result<LlamaBackend, String>> = OnceLock::new();

pub(crate) fn backend_started() -> bool {
    BACKEND.get().is_some()
}

fn backend() -> Result<&'static LlamaBackend, AdmitRefusal> {
    let state = BACKEND.get_or_init(|| {
        LlamaBackend::init().map_err(|error| format!("llama.cpp backend init: {error}"))
    });
    match state {
        Ok(backend) => Ok(backend),
        Err(detail) => Err(AdmitRefusal::LoadFailed {
            detail: detail.clone(),
        }),
    }
}

/// A GGUF model resident on the binding's devices.
///
/// Holding this is the residency. The drop frees the device: llama.cpp returns
/// the weights' memory when the model is dropped, which is what lets the
/// release's ordering hold by construction.
pub struct ResidentModel {
    // LORA-5: this inert handle drops before the model that owns its allocation.
    // Boxed, so an adapted residency does not widen `LoadedModel`'s variant.
    adapter: Option<Box<ResidentAdapter>>,
    model: LlamaModel,
    /// What the load resolved, for the `engine` and `device` blocks
    /// (`weaver-spu-Spec` section 3.1), gathered once here. Boxed, as the
    /// adapter is, so the facts do not widen `LoadedModel`'s variant.
    facts: Box<theta::ResidencyFacts>,
    /// The vocabulary's special-token texts, read once at load: what
    /// [`tokenize_rendered`] keeps out of outside text.
    markers: MarkerTexts,
}

struct ResidentAdapter {
    handle: std::cell::RefCell<LlamaLoraAdapter>,
    /// The record's statement of this adapter (ADP-3), built once at load:
    /// the path the request named, never compared, and the identity's digest
    /// and scale.
    record: crate::lora::RecordedAdapter,
    identity: crate::lora::Identity,
    placement: std::collections::BTreeMap<String, weaver_types::DeviceOrdinal>,
}

impl ResidentModel {
    /// Load the admission's artifact onto the admission's devices.
    ///
    /// The devices are the binding's and this crate selects none. **Under the
    /// PAIR-1 mask they are positions**: the process sees exactly the
    /// binding's devices, renumbered from zero in binding order, and the
    /// admission judged the mask before any device query. One device loads
    /// with no split. A wider binding splits by layer across positions 0 to
    /// N - 1 with the PAIR-3 tensor split, never the engine's free-memory
    /// default.
    ///
    /// **An assumption crosses here and is named rather than silent.**
    /// `with_devices` indexes ggml's registered-device enumeration, and under
    /// the mask the admission's position i is CUDA's device i. The two
    /// numberings coincide while the libllama this build links registers
    /// CUDA devices first and in CUDA's order, which holds for the library
    /// the pinned build script compiles. A deployment linking a libllama with
    /// another backend registered ahead of CUDA, RPC or Vulkan or SYCL,
    /// breaks the coincidence and puts weights on a device the admission
    /// never judged.
    pub fn load(admission: &Admission<'_>) -> Result<ResidentModel, AdmitRefusal> {
        use crate::lora::observation;
        // LORA-3: refuse absent observation before any backend allocation.
        if let Some(prepared) = admission.adapter() {
            observation::with_records(|_| ()).map_err(|detail| {
                AdmitRefusal::Adapter(prepared.failure(
                    crate::lora::FailureKind::Load,
                    "adapter-observer",
                    detail,
                ))
            })?;
        }
        // ADP-2: the placement window opens at load. A failed load ends the
        // judgment, and the first session's context ends it otherwise.
        observation::open_window();
        let loaded = Self::load_observed(admission);
        if loaded.is_err() {
            observation::close_window();
        }
        loaded
    }

    fn load_observed(admission: &Admission<'_>) -> Result<ResidentModel, AdmitRefusal> {
        let backend = backend()?;
        let devices = admission.devices();
        let division = admission
            .division()
            .ok_or_else(|| AdmitRefusal::LoadFailed {
                detail: "a GGUF admission carries no layer division".into(),
            })?;
        let mut params =
            placement_params(division).map_err(|detail| AdmitRefusal::LoadFailed { detail })?;
        if devices.len() > 1 {
            let positions: Vec<usize> = (0..devices.len()).collect();
            params = params
                .with_devices(&positions)
                .map_err(|error| AdmitRefusal::LoadFailed {
                    detail: format!("device positions {positions:?}: {error}"),
                })?;
        }

        // **A split artifact loads by its whole pinned set.** llama.cpp
        // resolves siblings from the first file's name only when the name
        // carries the split pattern, and a descriptor path carries none, so
        // the set is named explicitly, in split order, every member the
        // admission pinned. One path takes the single-file door it always
        // took.
        let paths = admission.paths();
        let mut model = if paths.len() > 1 {
            LlamaModel::load_from_splits(backend, paths, &params).map_err(|error| {
                AdmitRefusal::LoadFailed {
                    detail: format!("load_from_splits: {error}"),
                }
            })?
        } else {
            LlamaModel::load_from_file(backend, admission.path(), &params).map_err(|error| {
                AdmitRefusal::LoadFailed {
                    detail: format!("load_from_file: {error}"),
                }
            })?
        };
        // The load's own facts for the record, read while the parameters it
        // was handed stand.
        let facts = theta::gather(
            &model,
            &params,
            handed_split(division),
            admission.headroom(),
        )
        .map(Box::new)
        .map_err(|detail| AdmitRefusal::LoadFailed { detail })?;
        // LORA-3: load after the base. A failed observer drops both through
        // the model owner. A successful handle alone is not qualification.
        let adapter = if let Some(prepared) = admission.adapter() {
            use crate::lora::{FailureKind, observation};
            let failure = |detail| {
                AdmitRefusal::Adapter(prepared.failure(FailureKind::Load, "adapter-load", detail))
            };
            let start = observation::with_records(<[_]>::len).map_err(&failure)?;
            // The capture's lock is not held across the engine call, whose
            // log lines the capture takes.
            let handle = model
                .lora_adapter_init(prepared.path())
                .map_err(|error| failure(format!("lora_adapter_init: {error}")))?;
            let placement = observation::with_records(|records| {
                observation::judge(
                    records.get(start..).unwrap_or_default(),
                    &prepared.identity.targets,
                    devices,
                    division,
                )
            })
            .and_then(|judged| judged)
            .map_err(&failure)?;
            Some(Box::new(ResidentAdapter {
                handle: std::cell::RefCell::new(handle),
                record: crate::lora::RecordedAdapter {
                    artifact: prepared.artifact().display().to_string(),
                    sha256: prepared.identity.sha256.clone(),
                    scale: prepared.identity.scale,
                },
                identity: prepared.identity.clone(),
                placement,
            }))
        } else {
            None
        };
        let markers = marker_texts(&model.vocab());
        Ok(ResidentModel {
            adapter,
            model,
            facts,
            markers,
        })
    }

    /// The adapter as the record states it (ADP-3), `None` for a base-only
    /// load.
    pub fn adapter_record(&self) -> Option<&crate::lora::RecordedAdapter> {
        self.adapter.as_ref().map(|adapter| &adapter.record)
    }

    pub fn adapter_identity(&self) -> Option<&crate::lora::Identity> {
        self.adapter.as_ref().map(|a| &a.identity)
    }

    /// Each adapter target's observed device, by binding ordinal.
    pub fn adapter_placement(
        &self,
    ) -> Option<&std::collections::BTreeMap<String, weaver_types::DeviceOrdinal>> {
        self.adapter.as_ref().map(|a| &a.placement)
    }

    /// The engine's handle, for the decode acts that follow. Crate-visible so
    /// nothing outside reaches the engine around the seam. Nothing calls it
    /// yet, and the allow says so instead of widening the visibility to quiet
    /// the lint: the decode half is this module's next act, and the field it
    /// reads is what holding the residency means.
    #[allow(dead_code)]
    pub(crate) fn model(&self) -> &LlamaModel {
        &self.model
    }

    /// The vocabulary's special-token texts, as the load read them.
    pub(crate) fn marker_texts(&self) -> &MarkerTexts {
        &self.markers
    }
}

/// **Every text this vocabulary reads as one special token wherever it
/// stands**: the control, the user-defined and the unknown tokens, the three
/// attributes the engine's own special-token search takes.
///
/// The user-defined ones are why outside text is cut and not tokenized with
/// `parse_special` off: that switch hides the control and unknown tokens
/// alone, and gemma4's `<|tool_response>` and granite's `<think>` are
/// user-defined.
pub fn marker_texts(vocab: &LlamaVocab<'_>) -> MarkerTexts {
    let special = LlamaTokenAttr::Control | LlamaTokenAttr::UserDefined | LlamaTokenAttr::Unknown;
    MarkerTexts::new(
        vocab
            .tokens()
            .filter(|token| vocab.attr(*token).intersects(special))
            // A text that is not UTF-8 stands in no rendered text.
            .filter_map(|token| Some(vocab.text(token)?.to_str().ok()?.to_owned())),
    )
}

/// **A render against one vocabulary, its outside text as plain text**, per
/// `weaver-spu-Spec` section 5 and SPU-RENDER.
///
/// Public over the vocabulary alone so that the marker instruments drive the
/// function the residency serves through, without weights.
pub fn tokenize_rendered(
    vocab: &LlamaVocab<'_>,
    markers: &MarkerTexts,
    rendered: &Rendered,
) -> Result<Vec<TokenId>, DecodeFault> {
    let mut tokens = Vec::new();
    for (index, piece) in rendered.pieces(markers).into_iter().enumerate() {
        tokens.extend(tokenize_piece(vocab, index == 0, piece)?);
    }
    Ok(tokens)
}

/// **A recorded render against one vocabulary**, per `weaver-spu-Spec` section
/// 4.6: the whole text's tokens where they are the recorded ones, else the
/// tokens of the reading of its markers that gives the recorded ones, else the
/// whole text's, which the harness's comparison then finds to differ.
pub fn tokenize_recorded(
    vocab: &LlamaVocab<'_>,
    markers: &MarkerTexts,
    text: &str,
    recorded: &[TokenId],
) -> Result<Vec<TokenId>, DecodeFault> {
    let piece = |first, piece: &str| {
        let mut tokens = Vec::new();
        for (index, part) in stretches(piece, markers, STRETCH).into_iter().enumerate() {
            tokens.extend(tokenize_piece(vocab, first && index == 0, part)?);
        }
        Ok(tokens)
    };
    let whole = piece(true, text)?;
    if whole == recorded {
        return Ok(whole);
    }
    let read = |first, part: &str| piece(first, part).ok();
    Ok(recover(text, markers, recorded, read).unwrap_or(whole))
}

/// The most markers one engine call is handed on the recorded path, where a
/// text may hold many read as markers. It bounds the time and changes no token.
const STRETCH: usize = 1024;

/// One piece of a render: no leading special token, specials parsed, and
/// without the space some vocabularies add where it is not the first piece.
fn tokenize_piece(
    vocab: &LlamaVocab<'_>,
    first: bool,
    piece: &str,
) -> Result<Vec<TokenId>, DecodeFault> {
    let taken = vocab.tokenize(piece.as_bytes(), false, true);
    let taken = if first {
        taken
    } else {
        without_added_space(vocab, piece, taken)?
    };
    Ok(taken
        .into_iter()
        .map(|token| TokenId(token.0 as u32))
        .collect())
}

/// A later piece's tokens, without the space some vocabularies add.
///
/// A sentencepiece vocabulary puts a space before the text it is given, and a
/// piece that continues a word gains one the render does not hold. The piece
/// is then tokenized behind a line feed, which joins to nothing in such a
/// vocabulary, and the tokens spelling the space and the line feed are
/// dropped. Where they do not come apart from the piece the tokenization
/// faults, so no altered text reaches the model.
fn without_added_space(
    vocab: &LlamaVocab<'_>,
    piece: &str,
    taken: Vec<LlamaToken>,
) -> Result<Vec<LlamaToken>, DecodeFault> {
    let spelled = |tokens: &[LlamaToken]| {
        let mut bytes = Vec::new();
        for token in tokens {
            vocab.token_to_piece_into(*token, &mut bytes, true, None);
        }
        bytes
    };
    let spaces = |bytes: &[u8]| bytes.iter().take_while(|byte| **byte == b' ').count();
    let added = spaces(&spelled(&taken)) > spaces(piece.as_bytes());
    if !added {
        return Ok(taken);
    }
    let guarded = vocab.tokenize(format!("\n{piece}").as_bytes(), false, true);
    let behind = (1..=guarded.len().min(3)).find(|count| spelled(&guarded[..*count]) == b" \n");
    match behind {
        Some(count) => Ok(guarded[count..].to_vec()),
        None => Err(DecodeFault::Engine {
            detail: "the vocabulary joins an added space to outside text, so the text cannot \
                     be tokenized as it stands"
                .into(),
        }),
    }
}

/// **The model parameters every GGUF load sets before its device list**, per
/// the device pair amendment PAIR-3.
///
/// Every layer is offloaded: a partial offload would leave part of the model
/// in host memory, a residency the admission never judged, and the PAIR-3
/// mapping holds only with at least L + 1 layers offloaded, because the
/// engine's first offloaded slot is L + 1 minus the count. `u32::MAX` crosses
/// as `i32::MAX`.
///
/// One device loads with split mode none, where `main_gpu` selects the
/// device among those visible; under the mask position 0 is the only one. A
/// wider binding loads with layer split mode and the division's tensor split,
/// where `main_gpu` has no effect. The split is never empty for a
/// multi-device set, because an empty split restores the engine's
/// free-memory default.
///
/// `use_mmap` on and `use_mlock` off are the engine's defaults, set so the
/// record states them (`weaver-spu-Spec` section 3.1.2).
///
/// One defect stays on the pinned fork and upstream: `add_cpu_buft_override`
/// stores its pattern's pointer with no lifetime tied to the parameters, so a
/// pattern freed before load dangles. Nothing here calls it, and any later
/// use of buffer-type overrides must fix it first.
pub(crate) fn placement_params(division: &Division) -> Result<LlamaModelParams, String> {
    let params = LlamaModelParams::default()
        .with_n_gpu_layers(u32::MAX)
        .with_main_gpu(0)
        .with_use_mmap(true)
        .with_use_mlock(false);
    let split = handed_split(division);
    if split.is_empty() {
        return Ok(params.with_split_mode(LlamaSplitMode::None));
    }
    params
        .with_split_mode(LlamaSplitMode::Layer)
        .with_tensor_split(&split)
        .map_err(|error| format!("tensor split {split:?}: {error}"))
}

/// **The tensor split this crate hands the loader**: none on one device, and
/// the division's split values across several. The wrapper reads no split
/// back, so the record's `set.tensor_split` (`weaver-spu-Spec` section 3.1.1)
/// is this value, from the one function that hands it over.
fn handed_split(division: &Division) -> Vec<f32> {
    if division.counts().len() == 1 {
        Vec::new()
    } else {
        division.split_values()
    }
}

/// **The context settings this crate sets rather than leaves to the engine**,
/// per `weaver-spu-Spec` section 3.1.1. Each is the value the engine resolved
/// before the set existed, so a set moves no draw (section 3.1), and each is
/// then a value the record can state rather than an engine default it cannot
/// read back. The placement's settings (the offloaded layers, the split mode,
/// the main device and the tensor split) are set already, by
/// [`placement_params`].
///
/// - `n_ubatch` 512, `type_k` and `type_v` f16, `offload_kqv`, `op_offload`
///   and `swa_full` on, `kv_unified` off, and `n_threads` and
///   `n_threads_batch` 4 (section 3.1.2): the engine's defaults at the pinned
///   engine, `1579b0254`, unchanged from `e21cdc11`
///   (`llama_context_default_params`). A watch holds each
///   to the engine's default, so an engine whose default moves fails it.
/// - **Flash attention enabled, never auto.** AUTO resolves during the
///   graph reserve and reports its choice only in the log, as `Flash
///   Attention was auto, set to enabled` or `... disabled`. It resolved to
///   enabled on every lane measured on 2026-11-11: the host, one card and two
///   cards under layer split, across the qwen2, qwen3, gemma4 and granite
///   families. AUTO disables it only where some layer's attention op cannot
///   sit on that layer's device. There this set would move the placement's
///   draws, which section 3.1.4 records as not fixed.
fn engine_settings(params: LlamaContextParams) -> LlamaContextParams {
    params
        .with_n_ubatch(512)
        .with_type_k(KvCacheType::F16)
        .with_type_v(KvCacheType::F16)
        .with_flash_attention_policy(llama_cpp_sys_2::LLAMA_FLASH_ATTN_TYPE_ENABLED)
        .with_offload_kqv(true)
        .with_op_offload(true)
        .with_swa_full(true)
        .with_kv_unified(false)
        .with_n_threads(4)
        .with_n_threads_batch(4)
}

/// **The sequences a context holds, one**, per the adapter scale amendment
/// SCL-5: every forward pass carries one request on sequence 0 of one
/// context. Set explicitly on the context so that a later default does not
/// change it.
const SEQUENCES: u32 = 1;

/// One token's entry in a forward pass's batch.
#[derive(Debug, PartialEq)]
struct BatchEntry {
    token: LlamaToken,
    position: i32,
    sequences: &'static [i32],
    logits: bool,
}

/// **A forward pass's batch, one request on sequence 0** (SCL-5): the
/// tokens at consecutive positions from `position`, logits asked on the
/// last alone.
fn batch_plan(ids: &[LlamaToken], position: usize) -> Result<Vec<BatchEntry>, DecodeFault> {
    let last = ids.len().saturating_sub(1);
    ids.iter()
        .enumerate()
        .map(|(offset, id)| {
            // **The addition needs no overflow check and carries none.** The
            // review asked for one, and there is no input that reaches it:
            // offsets run from zero, so the first pass converts `position`
            // itself, and any position large enough to overflow a `usize`
            // when an offset is added has already failed this conversion and
            // returned. A guard here would be a mechanic whose premise the
            // loop's own order removes.
            let position = i32::try_from(position + offset).map_err(|_| DecodeFault::Engine {
                detail: "position exceeds the engine's range".into(),
            })?;
            // **Logits are asked for on the last token only.** Every earlier
            // token is context being made resident, and asking for its
            // distribution would allocate a vocabulary-wide buffer per token
            // for a reading nothing takes.
            Ok(BatchEntry {
                token: *id,
                position,
                sequences: &[0],
                logits: offset == last,
            })
        })
        .collect()
}

/// **The typed line for a context whose placement went unrecorded**: the
/// scale it was made at and the capture's own words, so the empty
/// `placement` its `model.context` carries is not read as a context that
/// logged nothing.
fn placement_unrecorded_line(scale: Option<f32>, detail: &str) -> String {
    serde_json::json!({"placement_unrecorded": {"scale": scale, "detail": detail}}).to_string()
}

/// **A new context's capture-window records, as its `model.context`
/// carries them** (SCL-3, SCL-4): every record the window caught, one line
/// each without its newline, recorded and never judged.
fn placement_lines(records: &[crate::lora::observation::Record]) -> Vec<String> {
    records
        .iter()
        .map(|record| {
            String::from_utf8_lossy(&record.bytes)
                .trim_end_matches('\n')
                .to_string()
        })
        .collect()
}

/// **The context parameters every open starts from**: the capacity as the
/// context and the batch, and the sequence count set to [`SEQUENCES`]
/// (SCL-5), before the engine settings.
fn context_params(base: LlamaContextParams, capacity: std::num::NonZeroU32) -> LlamaContextParams {
    base.with_n_ctx(Some(capacity))
        .with_n_batch(capacity.get())
        .with_n_seq_max(SEQUENCES)
}

/// The GGUF engine, per `weaver-spu-Spec` section 4.
///
/// **It borrows the residency it decodes against.** `LlamaContext` borrows the
/// model, and that is the relationship in life as well as in types: a session
/// cannot outlive the residency it was opened over, and the borrow is what says
/// so without a rule anyone has to remember.
///
/// **The loop above this is `session.rs`'s and stays there.** What lives here is
/// the five primitives the seam declares and nothing else, so the terminator
/// discipline and the cancel bound hold for this engine by construction rather
/// than by this file remembering them.
pub struct GgufEngine<'a> {
    context: LlamaContext<'a>,
    /// The chain, built at each generation's reseed from the values it
    /// carried (`weaver-spu-Spec` section 8). `None` until the first
    /// generation builds one, so a draw before any reseed faults rather than
    /// drawing under values nobody sent.
    sampler: Option<LlamaSampler>,
    /// The draw's candidate array, one entry per vocabulary token, refilled
    /// at each draw. Held so a draw after the first allocates nothing: the
    /// chain's filters shorten the array and leave its capacity standing.
    candidates: LlamaTokenDataArray,
    /// The vocabulary width, which the engine's penalty sampler takes at
    /// construction since llama.cpp v1.1.1 (`llama_sampler_init_penalties`).
    n_vocab: i32,
    /// The batch index whose logits the last decode left standing, which is the
    /// only position `distribution` and `sample` may read. `None` before the
    /// first decode, so a sample before any decode refuses rather than reading
    /// a buffer nothing filled.
    logits_at: Option<i32>,
    closed: bool,
    /// The residual tap's state where the load elected readout, per Spec
    /// section 7, and `None` where it did not.
    ///
    /// **Deliberately a raw pointer rather than a `Box`.** The ggml
    /// scheduler calls back into this state from inside `decode`, which
    /// runs under `&mut self`, and a `Box` field would have that borrow
    /// claim the state exclusively for the whole of the call the callback
    /// writes during. A raw pointer makes no such claim. Ownership is not
    /// thereby shared: this struct is the one owner and [`Drop`] is what
    /// frees it.
    tap: Option<std::ptr::NonNull<gguf_tap::TapState>>,
    /// What the context was handed, read from its parameters, for the
    /// record's `set` members (`weaver-spu-Spec` section 3.1.1).
    set: theta::ContextSet,
    /// The scale the adapter was attached at, the very value handed to the
    /// attach, `None` where nothing was attached (SCL-3).
    attached: Option<f32>,
}

impl Drop for GgufEngine<'_> {
    fn drop(&mut self) {
        if let Some(state) = self.tap.take() {
            // Safety: allocated by `Box::into_raw` in `open`, handed to
            // nothing but this context, and taken here so a second drop
            // cannot reach it. The context is still standing when this
            // runs, holding the pointer as its `cb_eval_user_data`, and
            // never dereferences it: freeing a context computes no graph.
            drop(unsafe { Box::from_raw(state.as_ptr()) });
        }
    }
}

impl<'a> GgufEngine<'a> {
    /// Open a context over a resident model.
    ///
    /// **No sampling value is taken here.** Each generation carries its own,
    /// per Spec section 8, and the chain is built from them at that
    /// generation's reseed, per section 8.5.
    /// **The readout election arrives here and nowhere later.** `cb_eval`
    /// is a context parameter, so a tap can only be installed as the context
    /// is created, which is why the election travels from admit rather than
    /// from the turn that would like it.
    pub fn open(
        model: &'a ResidentModel,
        capacity: u32,
        readout: bool,
    ) -> Result<GgufEngine<'a>, DecodeFault> {
        Self::open_with(model, capacity, readout, engine_settings)
    }

    /// **A context at `scale` beside the load's**, per the adapter scale
    /// amendment SCL-3: made with the session's readout election, attached
    /// once at `scale` before its first token, `0` attaching nothing, and
    /// never set again. The capture window reopens for its making, and the
    /// records it caught are returned for that context's `model.context`
    /// event, recorded and never judged. A failure names its stage.
    pub fn open_at(
        model: &'a ResidentModel,
        capacity: u32,
        readout: bool,
        scale: f32,
    ) -> Result<(GgufEngine<'a>, Vec<String>), crate::decoder::scales::MakeFailure> {
        Self::make(model, capacity, readout, engine_settings, Some(scale), true)
    }

    /// The scale the load's context attaches at: the declared one, or none
    /// where no adapter is resident.
    fn declared(model: &ResidentModel) -> Option<f32> {
        model.adapter.as_ref().map(|adapter| adapter.identity.scale)
    }

    /// [`GgufEngine::open`] with the context settings a parameter, so the
    /// identity watch can open the engine with its own defaults beside the
    /// settings this crate sets. Every serving open passes
    /// [`engine_settings`].
    fn open_with(
        model: &'a ResidentModel,
        capacity: u32,
        readout: bool,
        settings: impl FnOnce(LlamaContextParams) -> LlamaContextParams,
    ) -> Result<GgufEngine<'a>, DecodeFault> {
        Self::make(
            model,
            capacity,
            readout,
            settings,
            Self::declared(model),
            false,
        )
        .map(|(engine, _)| engine)
        .map_err(|failure| failure.fault)
    }

    /// The one making of a context. `attach_at` is the scale it attaches at,
    /// `None` and `0` attaching nothing (SCL-3), and `observe` reopens the
    /// capture window for a context other than the load's.
    fn make(
        model: &'a ResidentModel,
        capacity: u32,
        readout: bool,
        settings: impl FnOnce(LlamaContextParams) -> LlamaContextParams,
        attach_at: Option<f32>,
        observe: bool,
    ) -> Result<(GgufEngine<'a>, Vec<String>), crate::decoder::scales::MakeFailure> {
        use crate::decoder::scales::MakeFailure;
        use weaver_types::ScaleStage;
        let create = |fault| MakeFailure {
            stage: ScaleStage::Create,
            fault,
        };
        let backend = backend().map_err(|_| {
            create(DecodeFault::Engine {
                detail: "the llama backend is not initialised".into(),
            })
        })?;
        // **A zero capacity refuses rather than being substituted.**
        // `NonZeroU32::new(0)` is `None`, and `with_n_ctx(None)` leaves `n_ctx`
        // at zero, which llama.cpp reads as the model's own training context.
        // A caller asking for nothing would be served the whole window, and
        // the session above would hold a capacity the context does not have,
        // which is the disagreement `decode_at` exists to prevent.
        let capacity = std::num::NonZeroU32::new(capacity).ok_or_else(|| {
            create(Self::engine_fault(
                "a session capacity of zero serves nothing",
            ))
        })?;
        let params = settings(context_params(LlamaContextParams::default(), capacity));
        let set = theta::ContextSet::of(&params);
        // The state is allocated before the context because the context is
        // handed its address, and it is leaked out of its box here so that
        // no later `&mut self` claims the pointee the callback writes to.
        let tap = readout.then(|| {
            std::ptr::NonNull::from(Box::leak(gguf_tap::TapState::new(
                model.model().n_layer() as usize
            )))
        });
        let params = match tap {
            // Safety: the pointer is this engine's own allocation, freed by
            // its `Drop` and by nothing else, and the context that holds it
            // is a field of the same struct, so it cannot outlive it.
            Some(state) => unsafe {
                params.with_eval_callback(
                    Some(gguf_tap::tap),
                    state.as_ptr() as *mut std::ffi::c_void,
                )
            },
            None => params,
        };
        let n_vocab = model.model().n_vocab();
        // SCL-3: the window reopens for a further context's making, and what
        // it catches is that context's. A record the capture lost is said on
        // the operator's channel rather than read as an empty placement.
        let new_context = || {
            model
                .model()
                .new_context(backend, params)
                .map_err(|error| DecodeFault::Engine {
                    detail: format!("new_context: {error}"),
                })
        };
        let (context_result, placement) = if observe {
            let (made, caught) = crate::lora::observation::caught_during(new_context);
            let placement = caught
                .map(|records| placement_lines(&records))
                .unwrap_or_else(|why| {
                    eprintln!("{}", placement_unrecorded_line(attach_at, &why));
                    Vec::new()
                });
            (made, placement)
        } else {
            (new_context(), Vec::new())
        };
        // ADP-2: the first session's cache records are in, and the placement
        // window closes. Every later open finds it closed, and a further
        // context's making closes the window it reopened.
        crate::lora::observation::close_window();
        let context = match context_result {
            Ok(context) => context,
            Err(error) => {
                if let Some(state) = tap {
                    // No context survived to retain this allocation.
                    drop(unsafe { Box::from_raw(state.as_ptr()) });
                }
                return Err(create(error));
            }
        };

        // LORA-4: attach before the caller can decode even one prefix token.
        // Every recreated context comes through this same open operation.
        // SCL-3: once, at the context's scale, and at `0` not at all: the
        // base model is a context with nothing attached.
        let attached = crate::decoder::scales::attached_at(attach_at)
            .and_then(|scale| model.adapter.as_ref().map(|adapter| (adapter, scale)));
        let context = match crate::lora::attach_before_use(
            context,
            attached.as_ref(),
            |context, (adapter, scale)| {
                context.lora_adapter_set(&mut adapter.handle.borrow_mut(), *scale)
            },
        ) {
            Ok(context) => context,
            Err(error) => {
                if let Some(state) = tap {
                    // LORA-5: destroy the failed context before its callback state.
                    drop(unsafe { Box::from_raw(state.as_ptr()) });
                }
                return Err(MakeFailure {
                    stage: ScaleStage::Attach,
                    fault: Self::engine_fault(format!("adapter attachment failed: {error}")),
                });
            }
        };

        Ok((
            GgufEngine {
                context,
                sampler: None,
                candidates: LlamaTokenDataArray::new(Vec::new(), false),
                logits_at: None,
                closed: false,
                n_vocab,
                tap,
                set,
                attached: attached.map(|(_, scale)| scale),
            },
            placement,
        ))
    }

    /// The sampler chain, built from one generation's carried values and its
    /// derived seed.
    ///
    /// **The chain order is the one llama.cpp's own samplers assume**:
    /// penalties, then the truncating filters, then temperature, then the
    /// draw. A distribution sampler last is what makes the seed mean
    /// something.
    ///
    /// One function so every generation's build is the same build. The two
    /// counts convert without loss because the carried set's range keeps
    /// them below 2^31 (`weaver-types`' `Sampling::out_of_range`), judged
    /// before any generation reaches this.
    fn chain(sampling: &Sampling, seed: u64, n_vocab: i32) -> LlamaSampler {
        LlamaSampler::chain_simple([
            LlamaSampler::penalties(
                n_vocab,
                sampling.repetition_window as i32,
                sampling.repetition_penalty,
                0.0,
                0.0,
            ),
            LlamaSampler::top_k(sampling.top_k as i32),
            LlamaSampler::top_p(sampling.top_p, 1),
            LlamaSampler::temp(sampling.temperature),
            // **Both halves fold in**, per `weaver-spu-Spec` section 8.5's
            // derivation. This sampler takes a `u32` where the derivation
            // answers a `u64` and the native path consumes the whole of
            // it, so a plain truncation would drop every distinction above
            // bit 31 and leave the two engines drawing from different
            // amounts of one seed. Folding keeps the upper half's
            // contribution in the value that reaches the draw.
            LlamaSampler::dist(((seed >> 32) ^ (seed & 0xFFFF_FFFF)) as u32),
        ])
    }

    /// One draw from `logits` through the chain, **with nothing accepted**,
    /// per `weaver-spu-Spec` section 8.5: the window holds the tokens made
    /// resident, and [`Backend::decode_at`] is where a token becomes
    /// resident, so the accept is there and not here.
    ///
    /// **The array is the one the engine's own sample builds.**
    /// `llama_sampler_sample` on its host path fills one entry per
    /// vocabulary token in token order, each the token's logit with a zero
    /// probability, marks it unsorted with nothing selected, applies the
    /// chain and answers the selected entry. This builds the same array and
    /// applies the same chain, so a generation draws what the engine's
    /// sample drew. What it leaves out is the accept that sample makes
    /// before answering, which in a re-feed put the draw in the window
    /// where the recorded token is what became resident.
    fn draw(
        sampler: &mut LlamaSampler,
        candidates: &mut LlamaTokenDataArray,
        logits: &[f32],
    ) -> Result<TokenId, DecodeFault> {
        // The width is checked once, so every id below it converts.
        let width = i32::try_from(logits.len())
            .map_err(|_| Self::engine_fault("the vocabulary exceeds the engine's range"))?;
        candidates.data.clear();
        candidates.data.extend(
            (0..width)
                .zip(logits)
                .map(|(id, logit)| LlamaTokenData::new(LlamaToken(id), *logit, 0.0)),
        );
        candidates.selected = None;
        candidates.sorted = false;
        sampler.apply(candidates);
        let token = candidates
            .selected_token()
            .ok_or_else(|| Self::engine_fault("the chain selected no token"))?;
        u32::try_from(token.0)
            .map(TokenId)
            .map_err(|_| Self::engine_fault("the engine answered a negative token"))
    }

    /// **The crate's tokens as the engine's, converted rather than wrapped.**
    /// The draw refuses a value it cannot represent, and a `TokenId` is a
    /// `u32`, so the inbound half owes the same posture: `as i32` would turn
    /// anything above `i32::MAX` into a negative id and hand it to llama.cpp
    /// without a word.
    fn engine_ids(tokens: &[TokenId]) -> Result<Vec<LlamaToken>, DecodeFault> {
        tokens
            .iter()
            .map(|token| {
                i32::try_from(token.0)
                    .map(LlamaToken)
                    .map_err(|_| Self::engine_fault("the token is outside the engine's range"))
            })
            .collect()
    }

    /// **Each token enters the window or the engine faults**, per
    /// `weaver-spu-Spec` section 8.5. `accept_many` drops the status each
    /// accept answers, so a token the chain refused would leave the window a
    /// position short and every later draw reading the wrong one, with
    /// nothing in the record to say so.
    fn enter_window(sampler: &mut LlamaSampler, ids: &[LlamaToken]) -> Result<(), DecodeFault> {
        for id in ids {
            sampler.try_accept(*id).map_err(|error| {
                Self::engine_fault(format!("the window refused a token: {error}"))
            })?;
        }
        Ok(())
    }

    /// The tap's state where one stands.
    fn tap_mut(&mut self) -> Option<&mut gguf_tap::TapState> {
        // Safety: the pointer came from `Box::leak`, this struct is its one
        // owner, and the reference borrows `self` so it cannot outlive the
        // engine or coexist with a second one.
        self.tap.map(|state| unsafe { &mut *state.as_ptr() })
    }

    fn engine_fault(detail: impl Into<String>) -> DecodeFault {
        DecodeFault::Engine {
            detail: detail.into(),
        }
    }
}

impl Backend for GgufEngine<'_> {
    /// **Built afresh, and the window restored from the tail**, per
    /// `weaver-spu-Spec` section 8.5.
    ///
    /// The chain accumulates its penalty window from the tokens it
    /// accepts, so a chain built new has an empty one and would leave a
    /// generation's opening tokens unpenalised against what preceded them.
    /// The caller supplies the resident tail the carried penalty describes and it is
    /// fed straight in, which is the same window read from the state
    /// rather than carried in the sampler. The native path already read
    /// the tail directly, so one source makes the two engines agree by
    /// construction rather than by two implementations staying in step.
    ///
    /// **Nothing is reset.** `LlamaSampler::reset` reaches every sampler
    /// in the chain, which reseeded the draw while clearing the window and
    /// is the coupling this retires. A chain that is built rather than
    /// reset has nothing to clear.
    fn reseed(
        &mut self,
        seed: u64,
        sampling: &Sampling,
        window: &[TokenId],
    ) -> Result<(), DecodeFault> {
        if self.closed {
            return Err(Self::engine_fault("the engine is closed"));
        }
        let ids = Self::engine_ids(window)?;
        let mut sampler = Self::chain(sampling, seed, self.n_vocab);
        Self::enter_window(&mut sampler, &ids)?;
        self.sampler = Some(sampler);
        Ok(())
    }

    fn decode_at(&mut self, tokens: &[TokenId], position: usize) -> Result<(), DecodeFault> {
        if self.closed {
            return Err(Self::engine_fault("the engine is closed"));
        }
        if tokens.is_empty() {
            return Ok(());
        }
        // Converted once, before the batch, because the batch and the
        // window's accept below both take the ids, and a token the engine
        // cannot represent refuses before anything is decoded.
        let ids = Self::engine_ids(tokens)?;
        let last = ids.len() - 1;
        let mut batch = LlamaBatch::new(ids.len(), SEQUENCES as i32);
        for entry in batch_plan(&ids, position)? {
            batch
                .add(entry.token, entry.position, entry.sequences, entry.logits)
                .map_err(|error| Self::engine_fault(format!("batch add: {error}")))?;
        }
        self.context
            .decode(&mut batch)
            .map_err(|error| Self::engine_fault(format!("decode: {error}")))?;
        // **What became resident enters the window, once per position**, per
        // `weaver-spu-Spec` section 8.5, and only after the decode answered,
        // so a refused decode leaves the window as it was. In a generation
        // this is the draw, so a generation's window is what the engine's own
        // sample built. In a re-feed it is the recorded token, which is what
        // the native path's window reads from its resident tail. A decode
        // outside a generation's loop (the prefill, the terminator, a
        // flush's re-prefill) enters a chain the next reseed replaces, or
        // none where no generation has built one yet.
        //
        // **A fault from here on follows a decode that ran**: a refused
        // accept, or the tap's commit below. The tokens stand in the cache,
        // and the window holds what it accepted. The fault poisons the
        // session, which closes this engine, so nothing draws from either.
        if let Some(sampler) = self.sampler.as_mut() {
            Self::enter_window(sampler, &ids)?;
        }
        self.logits_at = Some(last as i32);
        // **The tap's fault is raised by the decode it happened in.** The
        // callback cannot fail the graph without abandoning the rest of it,
        // so the walk latches and this is where an elected readout that
        // stopped observing becomes a fault rather than a shorter reduction.
        if let Some(state) = self.tap_mut() {
            state.commit()?;
        }
        Ok(())
    }

    fn distribution(&self) -> Result<&[f32], DecodeFault> {
        if self.closed {
            return Err(Self::engine_fault("the engine is closed"));
        }
        // **Nothing to read before a decode has left logits standing.** A
        // zeroed buffer would measure as a uniform distribution over the
        // vocabulary, which is a reading rather than an absence.
        let at = self
            .logits_at
            .ok_or_else(|| Self::engine_fault("no decode has left a distribution to read"))?;
        Ok(self.context.get_logits_ith(at))
    }

    fn sample(&mut self) -> Result<TokenId, DecodeFault> {
        if self.closed {
            return Err(Self::engine_fault("the engine is closed"));
        }
        let at = self
            .logits_at
            .ok_or_else(|| Self::engine_fault("no decode has left a distribution to sample"))?;
        // **The draw accepts nothing**, per `weaver-spu-Spec` section 8.5:
        // the window is the last `repetition_window` resident positions, and
        // the token that becomes resident is accepted by the decode that
        // makes it so. In a generation that is this draw, one call later. In
        // a re-feed it is the recorded token, which the draw may disagree
        // with.
        let logits = self.context.get_logits_ith(at);
        let sampler = self
            .sampler
            .as_mut()
            .ok_or_else(|| Self::engine_fault("no generation has built a sampler to draw from"))?;
        Self::draw(sampler, &mut self.candidates, logits)
    }

    fn truncate_to(&mut self, position: usize) -> Result<(), DecodeFault> {
        if self.closed {
            return Err(Self::engine_fault("the engine is closed"));
        }
        let from = i32::try_from(position)
            .map_err(|_| Self::engine_fault("position exceeds the engine's range"))?;
        // Everything at or after the position leaves the cache. The open end is
        // what makes this a truncation rather than a hole.
        //
        // **The engine's answer is read.** `clear_kv_cache_seq` returns
        // `Result<bool, _>` where the error is the argument conversion and the
        // **bool is llama.cpp's own account of whether the removal happened**.
        // Discarding it is how a family that cannot roll back reports a flush it
        // did not perform: `llama_memory_recurrent::seq_rm` refuses a partial
        // erase that includes the final position, because a recurrent state is
        // a running summary and not a per-position cache, and
        // `llama_memory_hybrid::seq_rm` tries the recurrent half first and
        // returns its refusal. Measured on 2026-08-17: a Qwen3.6 artifact
        // answers `false` here while the seam answered `Flushed`.
        let rolled_back = self
            .context
            .clear_kv_cache_seq(Some(0), Some(from as u32), None)
            .map_err(|error| Self::engine_fault(format!("clear_kv_cache_seq: {error}")))?;
        if !rolled_back {
            // Nothing was mutated on this path, so the state is the state
            // before the attempt. It is still a fault: the caller asked for a
            // truncation and did not get one, and the session closing is what
            // keeps a resident length from outrunning the engine's real state.
            return Err(Self::engine_fault(format!(
                "the engine refused to roll back to position {from}, which is a \
                 family whose state cannot be partially erased declaring a \
                 truncating flush"
            )));
        }
        // **The standing distribution belongs to a position that is gone.**
        // Leaving it readable would let a sample after a truncation draw from
        // the state the truncation removed.
        self.logits_at = None;
        // **Nothing is cleared here as of 2026-08-21**, per
        // `weaver-spu-Spec` section 8.5. The penalty window is read from
        // the resident tail when each generation reseeds, so after this
        // rewrite the next read is of the rewritten tail. The reset that
        // stood here cleared the window and reseeded the draw together,
        // llama.cpp's chain reset reaching every sampler in it, which is
        // the coupling that ruling retires.
        Ok(())
    }

    fn reestablish(&mut self) -> Result<(), DecodeFault> {
        if self.closed {
            return Err(Self::engine_fault("the engine is closed"));
        }
        self.context.clear_kv_cache();
        self.logits_at = None;
        // **Nothing is cleared here as of 2026-08-21**, per
        // `weaver-spu-Spec` section 8.5. The penalty window is read from
        // the resident tail when each generation reseeds, so after this
        // rewrite the next read is of the rewritten tail. The reset that
        // stood here cleared the window and reseeded the draw together,
        // llama.cpp's chain reset reaching every sampler in it, which is
        // the coupling that ruling retires.
        Ok(())
    }

    fn take_reduction(&mut self) -> Option<crate::readout::Reduction> {
        self.tap_mut().map(|state| state.drain())
    }

    fn hold_columns(&mut self, hold: bool) {
        if let Some(state) = self.tap_mut() {
            state.set_hold_columns(hold);
        }
    }

    fn take_columns(&mut self) -> Option<Vec<Vec<f32>>> {
        self.tap_mut().and_then(|state| state.take_columns())
    }

    fn made_with(&self) -> super::backend::MadeWith {
        super::backend::MadeWith {
            attached: self.attached,
            readout: self.tap.is_some(),
        }
    }

    fn close(&mut self) {
        // The context and the sampler release with this value. What close marks
        // is that nothing further may be asked, which every method above reads.
        self.closed = true;
        self.logits_at = None;
    }
}

/// Load a model on the host alone, for the unit suite.
///
/// Test builds only. [`ResidentModel::load`] is the one path a shipped binary
/// has and it takes an [`Admission`], which is the proof that the judgments of
/// Spec section 3 ran. This takes a path and no proof, so it cannot stand in a
/// shipped build, and it puts no layer on a device: what it buys is that the
/// engine's own behaviour is watchable on a machine with no card, which is what
/// the feature comment in `Cargo.toml` says the `gguf` build exists for.
// Test-only hook kept here (#118): the host-only load the gguf suite drives.
#[cfg(test)]
pub(crate) fn host_only(path: &std::path::Path) -> Result<ResidentModel, DecodeFault> {
    let backend = backend().map_err(|_| DecodeFault::Engine {
        detail: "backend".into(),
    })?;
    // The engine's own split mode stays: under split mode none the loader
    // checks `main_gpu` against the device count, and with the cards hidden
    // that count is zero, so the load refuses.
    let params = LlamaModelParams::default().with_n_gpu_layers(0);
    let model = LlamaModel::load_from_file(backend, path, &params).map_err(|error| {
        DecodeFault::Engine {
            detail: format!("host_only load: {error}"),
        }
    })?;
    let facts = theta::gather(&model, &params, Vec::new(), 0)
        .map(Box::new)
        .map_err(|detail| DecodeFault::Engine { detail })?;
    let markers = marker_texts(&model.vocab());
    Ok(ResidentModel {
        adapter: None,
        model,
        facts,
        markers,
    })
}

/// **The residency's `engine` and `device` blocks**, rendered from what the
/// load resolved and what this engine's context resolved, per
/// `weaver-spu-Spec` section 3.1. Called once, where the session opens.
pub(crate) fn render_blocks(
    model: &ResidentModel,
    engine: &GgufEngine<'_>,
    flush: FlushMechanism,
) -> Result<Blocks, DecodeFault> {
    theta::render(&model.facts, &engine.set, &engine.context, flush)
}

mod theta;

#[cfg(test)]
mod tests;
