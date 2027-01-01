//! conforms: spu-header-read-touches-no-device
//! conforms: spu-loader-shapes-pinned-by-doctest
//! conforms: spu-no-path-taking-loader
//! conforms: spu-devices-from-the-binding
//! conforms: spu-admission-judges-room-reach-and-width
//! conforms: spu-headroom-is-a-construction-parameter
//! conforms: spu-release-frees-before-answering
//! conforms: spu-no-idempotence-no-retry
//!
//! Admit and release, per `weaver-spu-Spec` section 3.
//!
//! Admit runs the charter's five steps and the first three are free: resolve
//! the binding to an artifact, read what the artifact declares about itself
//! without loading it, judge the assigned devices, take them in shard order and
//! load each shard, confirm. Every step before the fourth is refusable at no
//! cost, which converts the common shape of a bad binding, an artifact present
//! and wrong, into a refusal costing no device work.
//!
//! **The devices are the binding's and this crate selects none.** No device
//! survey, no ranking, no fallback: the archived tree's `auto_select_gpu` does
//! not cross.
//!
//! **Nothing is idempotent and nothing retries.** This crate begins empty,
//! admits once, and dies, so a second admit has no prior residency to match.
//!
//! **No path-taking model loader exists beyond the binding's own resolution.**
//! The one door to a load is [`Admission`], which only `admit` constructs, so
//! the loader cannot be handed a path that did not walk the free steps: the
//! resolution, the header read, and the judgments run first or the load is not
//! expressible. The two shapes the Spec names are pinned below, and the day
//! either compiles, the pin fires.
//!
//! ```compile_fail,E0308
//! fn pin(path: &str) -> weaver_spu::residency::Admission<'_> {
//!     // A loader door from a bare string does not exist.
//!     weaver_spu::residency::Admission::from(path)
//! }
//! ```
//!
//! ```compile_fail,E0308
//! fn pin(path: std::path::PathBuf) -> weaver_spu::residency::Admission<'static> {
//!     // Nor from a PathBuf outside the admission path.
//!     weaver_spu::residency::Admission::from(path)
//! }
//! ```
//!
//! A compile-fail pin passes on any compile error, so the two above would go
//! on passing if [`Admission`] were renamed or its accessors removed, proving
//! nothing. This one compiles, names the door and its surface, and fails
//! loudly the day either disappears:
//!
//! ```
//! fn reads<'a>(admission: &'a weaver_spu::residency::Admission<'a>) -> &'a std::path::Path {
//!     admission.path()
//! }
//! ```

use std::path::{Path, PathBuf};

use weaver_types::{DeviceOrdinal, LifecycleRefusal, ModelBinding};

use crate::artifact::{self, ArtifactHeader};
use crate::decoder::backend::{self, DecodeFault, FlushMechanism, TokenId};
use crate::decoder::session::Session;
use crate::devices::{self, DeviceQuery, DeviceRefusal, MaskRefusal, Visibility};
use crate::division::Division;
use crate::family::{self, FamilyRefusal};
use crate::readout::{self, ReadoutElection, ReadoutRefusal};
use crate::room::{Layout, Share};

/// The headroom term, in bytes, held beside the shard on each assigned device.
///
/// **A construction parameter until a measurement replaces it.** Charter
/// section 9 stages the figure and names the entry condition, a measurement on
/// a real artifact against a real device, so the admission inequality takes the
/// headroom from the worker's composition root rather than from an operator
/// election. A builder supplies it before the measurement exists.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Headroom(pub u64);

/// The weights hash that travels with every measurement.
///
/// Never empty from this crate: a hash that cannot be computed refuses the
/// admission, per Spec section 3 and the operator's ruling of 2026-10-01, and
/// apex section 8 rests replay on the identity being right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightsHash(pub String);

/// Why an admit refused, with the step that refused it legible.
///
/// The step identity is the point: **section 10 buys the ordering rather than
/// the parsing**, and a test that could not tell which step refused would pass
/// with the whole ordering inverted.
#[derive(Debug, Clone, PartialEq)]
pub enum AdmitRefusal {
    /// LORA-2's adapter refusal, reached from the declared table (ADP-2) and
    /// from the fixture's supplied request, with its own account line.
    Adapter(crate::lora::Failure),
    /// The load elected residual readout and this family's engine cannot tap.
    /// Judged on the admit path, so the refusal costs the operator nothing
    /// beyond the header read.
    Readout(ReadoutRefusal),
    /// Step one: the binding did not resolve to an artifact, nothing standing
    /// at the path as this process. Carries the path and the step, because the
    /// account that stays on this side of the seam names them, per Spec
    /// section 3.
    Unresolvable { path: String, step: &'static str },
    /// Steps one and two: the artifact is present and could not be reached,
    /// opened, or read, its header or its size on disk, judged as this
    /// process's identity. Every read is of the artifact and every one is
    /// free. Carries the path the step failed on and the step, for the same
    /// account.
    Unreadable { path: String, step: &'static str },
    /// Step three, on the condition that reads nothing. Carries the family,
    /// because the no-silent-substitution test reads the name.
    Family(FamilyRefusal),
    /// Step three, on a condition that reads the driver, where no driver is
    /// compiled in to read.
    Device,
    /// Step three, on the set's own shape: an ordinal that appears twice. Two
    /// shards of one artifact on one card is not a two-device admission, and
    /// judging the pair as distinct would pass room on half the real demand and
    /// skip the peer check the pair would need. Free, so judged with the width.
    DuplicateDevice { ordinal: u32 },
    /// Step three, on the PAIR-1 mask: the process was launched with a device
    /// numbering the binding does not mean. Judged before any device query,
    /// and carries what the process held beside what the binding expects.
    Mask(MaskRefusal),
    /// Step three, on a condition the driver answered. Carries which device and
    /// which condition, because an operator meeting this needs to know whether
    /// to free a card or to reassign the binding.
    DeviceRefused(DeviceRefusal),
    /// Step four, on a container whose backend this build does not carry.
    /// Named distinctly so that a build with a device attached is not told it
    /// has a device problem.
    BackendNotBuilt,
    /// Step four, on the engine itself: the backend was asked to take the
    /// weights and could not. The detail is the engine's own account.
    LoadFailed { detail: String },
    /// A second admit. This crate admits once.
    AlreadyAttempted,
}

impl AdmitRefusal {
    /// The floor's artifact case with the account this side keeps, per Spec
    /// section 3: absent is unresolvable and everything else is unreadable,
    /// each naming the path the step failed on and the step.
    fn on_artifact(refusal: LifecycleRefusal, path: &std::path::Path, step: &'static str) -> Self {
        let path = path.display().to_string();
        match refusal {
            LifecycleRefusal::ArtifactUnresolvable => AdmitRefusal::Unresolvable { path, step },
            LifecycleRefusal::ArtifactUnreadable => AdmitRefusal::Unreadable { path, step },
            // The artifact module raises the two cases above and no other,
            // so a third arriving here is an act that added one without
            // saying where it lands, and it declares itself rather than
            // reading as unreadable.
            other => unreachable!("the artifact module raised {other:?}, which it does not raise"),
        }
    }
}

impl From<AdmitRefusal> for LifecycleRefusal {
    fn from(refusal: AdmitRefusal) -> Self {
        match refusal {
            AdmitRefusal::Adapter(failure) => failure.lifecycle(),
            AdmitRefusal::Unresolvable { .. } => LifecycleRefusal::ArtifactUnresolvable,
            AdmitRefusal::Unreadable { .. } => LifecycleRefusal::ArtifactUnreadable,
            AdmitRefusal::Family(inner) => inner.into(),
            // The floor's set carries no readout-naming case, so the election
            // failure maps onto the device's inability to admit, which is what
            // it is: this device's engine cannot serve what was elected. The
            // family name stays on this side of the seam with the rest of the
            // detail, per the same rule the family refusal follows.
            AdmitRefusal::Readout(_) => LifecycleRefusal::DeviceCannotAdmit,
            AdmitRefusal::Device => LifecycleRefusal::DeviceCannotAdmit,
            AdmitRefusal::DuplicateDevice { .. } => LifecycleRefusal::DeviceCannotAdmit,
            AdmitRefusal::Mask(_) => LifecycleRefusal::DeviceCannotAdmit,
            AdmitRefusal::DeviceRefused(_) => LifecycleRefusal::DeviceCannotAdmit,
            // The floor's closed set carries no case for a step this binary did
            // not build, and inventing one would be a floor edit this act has no
            // ruling for. It crosses as a device refusal, which is the nearest
            // true statement: this process cannot take the devices it was given.
            AdmitRefusal::BackendNotBuilt => LifecycleRefusal::DeviceCannotAdmit,
            // The charter's enumeration maps step-four failures onto the device
            // case: the admit was device work when it failed.
            AdmitRefusal::LoadFailed { .. } => LifecycleRefusal::DeviceCannotAdmit,
            AdmitRefusal::AlreadyAttempted => LifecycleRefusal::OutOfOrder,
        }
    }
}

/// The admission's proof, and the loader's one door.
///
/// Only `admit` constructs this, after the free steps have run, so a load from
/// a path that was never resolved, never header-read, and never judged is not
/// expressible. The fields are read-only views into the admit that made them.
pub struct Admission<'a> {
    #[cfg(feature = "gguf")]
    adapter: Option<&'a crate::lora::Prepared>,
    path: &'a Path,
    /// Every shard's descriptor path in split order, one entry for a
    /// single-file artifact. The loader that can take a set takes this, and
    /// `path` stays the first shard for the readers a single path serves.
    paths: &'a [PathBuf],
    /// The directory the container's sidecars are read from, the one holding
    /// it under the name the pin opened, `None` where that name is not
    /// absolute ([`crate::artifact::sidecar_dir_of_name`]). The native
    /// loader is its one reader.
    #[cfg(feature = "cuda")]
    sidecars: Option<&'a Path>,
    /// The context the session will open with. The native loader is its one
    /// reader, which refuses one longer than the model.
    #[cfg(feature = "cuda")]
    positions: u32,
    header: &'a ArtifactHeader,
    devices: &'a [DeviceOrdinal],
    /// The PAIR-3 division a multi-device GGUF load splits by, `None` for
    /// the native backend, whose pair keeps its own tensor-parallel design.
    division: Option<&'a Division>,
    /// The headroom the room judgment held beside each share, in bytes, which
    /// the record's `device` block states (`weaver-spu-Spec` section 3.1.2).
    #[cfg(feature = "gguf")]
    headroom: u64,
    /// What makes the door a door: nothing outside this module constructs one.
    _admitted: (),
}

impl Admission<'_> {
    #[cfg(feature = "gguf")]
    pub(crate) fn adapter(&self) -> Option<&crate::lora::Prepared> {
        self.adapter
    }
    #[cfg(feature = "gguf")]
    pub(crate) fn headroom(&self) -> u64 {
        self.headroom
    }
    pub fn path(&self) -> &Path {
        self.path
    }
    #[cfg(feature = "cuda")]
    pub(crate) fn sidecars(&self) -> Option<&Path> {
        self.sidecars
    }
    #[cfg(feature = "cuda")]
    pub(crate) fn positions(&self) -> u32 {
        self.positions
    }
    pub fn paths(&self) -> &[PathBuf] {
        self.paths
    }
    pub fn header(&self) -> &ArtifactHeader {
        self.header
    }
    pub fn devices(&self) -> &[DeviceOrdinal] {
        self.devices
    }
    pub fn division(&self) -> Option<&Division> {
        self.division
    }
}

/// The model a successful admit holds resident, one case per backend.
///
/// Holding it is the residency: dropping it is what frees the device, so the
/// release ordering is by construction rather than by a comment.
pub enum LoadedModel {
    /// A GGUF model held by llama.cpp, weights on the assigned devices.
    #[cfg(feature = "gguf")]
    Gguf(crate::decoder::gguf::ResidentModel),
    /// A safetensors model held by the pinned candle fork, weights on the
    /// assigned device. Boxed for the variant-size lint's reason: the
    /// tokenizer's tables ride the value, and an enum sized for its largest
    /// member would tax the GGUF case with the native one's weight.
    #[cfg(feature = "cuda")]
    Native(Box<crate::decoder::native::ResidentModel>),
}

impl std::fmt::Debug for LoadedModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            #[cfg(feature = "gguf")]
            LoadedModel::Gguf(_) => f.write_str("LoadedModel::Gguf"),
            #[cfg(feature = "cuda")]
            LoadedModel::Native(_) => f.write_str("LoadedModel::Native"),
            #[allow(unreachable_patterns)]
            _ => f.write_str("LoadedModel"),
        }
    }
}

/// A family's stop conditions, promoted against one artifact's vocabulary.
///
/// Built by [`Resident::stop_set`], which is where the family's declaration and
/// the artifact's vocabulary meet. Nothing here is read from the artifact
/// alone: the strings are the family's and this is what became of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StopSet {
    /// Every declared condition that promoted, plus the artifact's declared
    /// end-of-sequence as a backstop.
    pub tokens: Vec<TokenId>,
    /// The turn's close, made resident after a generation so the residency
    /// holds a closed turn. The family's first declared condition.
    pub terminator: TokenId,
    /// Declared conditions this artifact's vocabulary does not promote to one
    /// token, named so a run reports them rather than carrying a stop that
    /// could never fire.
    pub unpromoted: Vec<&'static str>,
    /// Each promoted condition beside its token, in declared order, so a
    /// generation's drawn stop names the condition that ended it, which the
    /// parse reads, per `weaver-spu-Spec` section 5.
    pub named: Vec<(&'static str, TokenId)>,
}

/// Promote a family's declared stop conditions against one vocabulary.
///
/// The judgment of [`Resident::stop_set`], separated from the model so it can
/// be read without one. The tokenizer arrives as a closure for that reason and
/// for no other: what this decides is the same whatever supplied the ids.
pub fn promote_stop_conditions(
    declared: &[&'static str],
    eos: TokenId,
    tokenize: impl Fn(&str) -> Result<Vec<TokenId>, DecodeFault>,
) -> Result<StopSet, DecodeFault> {
    let mut tokens = Vec::new();
    let mut unpromoted = Vec::new();
    let mut named = Vec::new();
    let mut terminator = None;

    for (position, condition) in declared.iter().enumerate() {
        match tokenize(condition)?.as_slice() {
            [token] => {
                if position == 0 {
                    terminator = Some(*token);
                }
                tokens.push(*token);
                named.push((*condition, *token));
            }
            _ => unpromoted.push(*condition),
        }
    }

    let Some(terminator) = terminator else {
        return Err(DecodeFault::Engine {
            detail: format!(
                "the family's turn close does not promote against this artifact's \
                 vocabulary, so no turn could be recognised as ended: declared {declared:?}"
            ),
        });
    };

    // The artifact's own end-of-sequence, added rather than assumed. A model
    // that ends the sequence stops whatever its family declares.
    if !tokens.contains(&eos) {
        tokens.push(eos);
    }

    Ok(StopSet {
        tokens,
        terminator,
        unpromoted,
        named,
    })
}

/// What this process holds after a successful admit.
#[derive(Debug)]
pub struct Resident {
    pub artifact: PathBuf,
    pub header: ArtifactHeader,
    /// **The registry entry this artifact was selected against, held rather
    /// than looked up again.** The selection hashes the artifact's chat
    /// template for every architecture (template identity amendment TID-3),
    /// so re-deriving it on the decode path would hash the same text once per
    /// turn. It is judged once, at admit, where Spec section 7 puts the family
    /// judgment, and what follows reads the answer.
    pub declaration: &'static family::Declaration,
    /// How a model of this artifact's chat form opens its turn
    /// ([`family::opener`]), judged once beside the entry.
    pub generation_opener: &'static str,
    pub devices: Vec<DeviceOrdinal>,
    pub weights_hash: WeightsHash,
    /// The readout election this residency was admitted under, judged at
    /// admit and read at session open: an elected residency taps, an
    /// unelected one runs the plain forward, and nothing later re-decides.
    pub readout: ReadoutElection,
    /// The surprisal election this residency was admitted under, per
    /// charter section 13.12.
    ///
    /// **It is judged against nothing and so takes no election type.** The
    /// readout is judged against what the family's engine can tap and the
    /// field's depth against the sampling cutoff, so each of those carries
    /// a type that records a judgment. This one sizes nothing and asks the
    /// engine for nothing the generation was not already computing, so it
    /// is carried and obeyed rather than tested, and a bare boolean is the
    /// whole of what there is to hold.
    pub surprisal_elected: bool,
    /// What the admission judged about placement, kept for the fixture
    /// report (LORA-6): the visible device set, the computed division and
    /// each device's share.
    pub placement: Placement,
    /// The model itself. Private: what the rest of the crate may do with a
    /// residency is a question for the decode acts, and nothing reaches the
    /// engine around the seam.
    model: LoadedModel,
}

/// What admission judged about where the model goes, per the device pair
/// amendment. Every device is named by its binding ordinal, in binding
/// order.
#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    /// The `CUDA_VISIBLE_DEVICES` value the mask judgment passed, which is
    /// the binding's ordinals in order.
    pub visible: String,
    /// The PAIR-3 division, `None` for the native backend.
    pub division: Option<Division>,
    /// Each device's PAIR-4 share, `None` where the even fraction stands
    /// (the native backend, and the recurrent and hybrid architectures
    /// deferred to the second child act).
    pub shares: Option<Vec<Share>>,
    /// The bytes the room judgment asked of each device, without the
    /// headroom, the second context's KV cache included on an adapted load
    /// (the adapter scale amendment SCL-3).
    pub needs: Vec<u64>,
    /// The input layer's host bytes for a GGUF artifact, charged to no
    /// device.
    pub input_bytes: Option<u64>,
}

impl Resident {
    /// The held model, for the decode acts that follow. On a build carrying no
    /// backend [`LoadedModel`] has no cases, which is the type stating that
    /// such a build holds no residency to reach.
    pub fn model(&self) -> &LoadedModel {
        &self.model
    }

    /// Open a session over this residency.
    ///
    /// **The one door from a residency to a serving session.** The container
    /// derivation of `weaver-spu-Spec` section 4.1 decides which engine serves,
    /// read from the header this admit already validated rather than from a
    /// configuration field, and a container this build cannot serve refuses by
    /// name before an engine is asked for.
    ///
    /// **The session borrows this residency.** An engine holds a context, a
    /// context borrows its model, and this holds the model, so the returned
    /// session cannot outlive the residency it decodes against. The lifetime
    /// carries that rather than a rule a caller has to keep.
    pub fn open_session(&self, capacity: u32) -> Result<Session<'_>, DecodeFault> {
        backend::for_container(self.header.container)?;
        // On a build carrying no engine the capacity is consumed by no arm,
        // and saying so here is cheaper than shaping the signature around a
        // build that cannot serve anything anyway.
        #[cfg(not(any(feature = "gguf", feature = "cuda")))]
        let _ = capacity;
        match &self.model {
            #[cfg(feature = "gguf")]
            LoadedModel::Gguf(model) => {
                let engine = crate::decoder::gguf::GgufEngine::open(
                    model,
                    capacity,
                    self.readout.elected(),
                )?;
                let flush = self.flush_mechanism()?;
                // The blocks are read once the context is made, and every
                // measurement of the session carries them (Spec section 3.1).
                let blocks = crate::decoder::gguf::render_blocks(model, &engine, flush)?;
                Ok(Session::new(
                    Box::new(engine),
                    capacity as usize,
                    flush,
                    self.surprisal_elected,
                )
                .with_blocks(blocks))
            }
            #[cfg(feature = "cuda")]
            LoadedModel::Native(model) => {
                let engine = crate::decoder::native::NativeEngine::open(
                    model,
                    capacity,
                    self.readout.elected(),
                )?;
                Ok(Session::new(
                    Box::new(engine),
                    capacity as usize,
                    self.flush_mechanism()?,
                    self.surprisal_elected,
                ))
            }
            // On a build carrying no backend `LoadedModel` has no cases, so
            // this arm is unreachable rather than unwritten.
            #[cfg(not(any(feature = "gguf", feature = "cuda")))]
            _ => Err(DecodeFault::ContainerNotBuilt {
                container: self.header.container,
            }),
        }
    }

    /// **Make a context at `scale` beside the load's**, per the adapter scale
    /// amendment SCL-3: the same engine, capacity and elections as the
    /// load's session, attached once at `scale`, its identity prefix not yet
    /// decoded. A failure names the stage it failed at, `create` or
    /// `attach`, and a build or container with no per-context attachment
    /// refuses at `create`.
    pub fn open_scaled_session(
        &self,
        capacity: u32,
        scale: f32,
    ) -> Result<crate::decoder::scales::Made<'_>, crate::decoder::scales::MakeFailure> {
        use crate::decoder::scales::MakeFailure;
        let create = |fault| MakeFailure {
            stage: weaver_types::ScaleStage::Create,
            fault,
        };
        #[cfg(not(feature = "gguf"))]
        let _ = (capacity, scale);
        match &self.model {
            #[cfg(feature = "gguf")]
            LoadedModel::Gguf(model) => {
                let (engine, placement) = crate::decoder::gguf::GgufEngine::open_at(
                    model,
                    capacity,
                    self.readout.elected(),
                    scale,
                )?;
                let flush = self.flush_mechanism().map_err(create)?;
                let blocks =
                    crate::decoder::gguf::render_blocks(model, &engine, flush).map_err(create)?;
                Ok(crate::decoder::scales::Made {
                    session: Session::new(
                        Box::new(engine),
                        capacity as usize,
                        flush,
                        self.surprisal_elected,
                    )
                    .with_blocks(blocks),
                    placement,
                })
            }
            // The native engine attaches no adapter, so no load it serves
            // holds one, and the lanes refuse a number before this is asked.
            #[allow(unreachable_patterns)]
            _ => Err(create(DecodeFault::ContainerNotBuilt {
                container: self.header.container,
            })),
        }
    }

    /// Tokenize a text against the resident model's vocabulary, every marker
    /// in it read as a marker.
    ///
    /// The callers are the ones whose text is not from outside the model: the
    /// seated identity and a family's stop conditions. A delta's render goes
    /// through [`Self::tokenize_rendered`], and a re-feed's recorded form
    /// through [`Self::tokenize_recorded`].
    ///
    /// On the residency rather than in the engine because the vocabulary is
    /// the model's and not the context's: rendering and tokenizing precede
    /// any session, and their product is what a session is opened with. On a
    /// build carrying no backend `LoadedModel` has no cases and the match
    /// says so.
    pub fn tokenize(&self, text: &str) -> Result<Vec<TokenId>, DecodeFault> {
        #[cfg(not(feature = "gguf"))]
        let _ = text;
        match &self.model {
            #[cfg(feature = "gguf")]
            // The engine's vocabulary at v1.1.1: no leading special token,
            // specials parsed, as `str_to_token(.., AddBos::Never)` called
            // `llama_tokenize` before. The call cannot fail any more: the
            // old one refused a text with an interior NUL, and this one
            // hands the engine the text's bytes as they are.
            LoadedModel::Gguf(model) => Ok(model
                .model()
                .vocab()
                .tokenize(text.as_bytes(), false, true)
                .into_iter()
                .map(|t| TokenId(t.0 as u32))
                .collect()),
            #[cfg(feature = "cuda")]
            LoadedModel::Native(model) => model.tokenize(text),
            #[allow(unreachable_patterns)]
            _ => Err(DecodeFault::ContainerNotBuilt {
                container: self.header.container,
            }),
        }
    }

    /// **Tokenize a render, its outside text as plain text**, per
    /// `weaver-spu-Spec` section 5 and SPU-RENDER: a marker spelled in text
    /// that came from outside the model becomes ordinary tokens spelling the
    /// same characters. A render whose outside text spells no marker is
    /// tokenized exactly as [`Self::tokenize`] tokenizes its text.
    pub fn tokenize_rendered(
        &self,
        rendered: &family::Rendered,
    ) -> Result<Vec<TokenId>, DecodeFault> {
        #[cfg(not(feature = "gguf"))]
        let _ = rendered;
        match &self.model {
            #[cfg(feature = "gguf")]
            LoadedModel::Gguf(model) => crate::decoder::gguf::tokenize_rendered(
                &model.model().vocab(),
                model.marker_texts(),
                rendered,
            ),
            #[cfg(feature = "cuda")]
            LoadedModel::Native(model) => model.tokenize_rendered(rendered),
            #[allow(unreachable_patterns)]
            _ => Err(DecodeFault::ContainerNotBuilt {
                container: self.header.container,
            }),
        }
    }

    /// **Tokenize a recorded render, its plain-text markers found from the
    /// recorded identifiers**, per `weaver-spu-Spec` section 4.6: the record
    /// holds the string and not its spans of outside text.
    ///
    /// The answer is always this vocabulary's own tokenization of the text.
    /// It equals `recorded` where some reading of the text's markers gives
    /// exactly that, and is the whole text's, as [`Self::tokenize`] gives it,
    /// where none does. No recorded identifier reaches an engine call.
    pub fn tokenize_recorded(
        &self,
        text: &str,
        recorded: &[TokenId],
    ) -> Result<Vec<TokenId>, DecodeFault> {
        #[cfg(not(feature = "gguf"))]
        let _ = (text, recorded);
        match &self.model {
            #[cfg(feature = "gguf")]
            LoadedModel::Gguf(model) => crate::decoder::gguf::tokenize_recorded(
                &model.model().vocab(),
                model.marker_texts(),
                text,
                recorded,
            ),
            #[cfg(feature = "cuda")]
            LoadedModel::Native(model) => model.tokenize_recorded(text, recorded),
            #[allow(unreachable_patterns)]
            _ => Err(DecodeFault::ContainerNotBuilt {
                container: self.header.container,
            }),
        }
    }

    /// The emission verbatim, as the record's `model.output` carries it: the
    /// sampled tokens' bytes as the replaced decode, with a mark for each
    /// sequence that was not UTF-8, per `weaver-spu-Spec` section 6 (#493).
    /// On the GGUF container no piece faults: the vocabulary renders every
    /// piece whole. On the Native container the bytes are the tokenizer's
    /// already-replaced text, so the marks are empty there: the model's bytes
    /// were never seen.
    ///
    /// Beside it stands how many bytes of the text each token wrote. A token
    /// that cannot be rendered alone leaves that out and faults nothing.
    pub fn emission(&self, tokens: &[TokenId]) -> Result<crate::emission::Emission, DecodeFault> {
        let bytes = self.emission_bytes(tokens)?;
        let pieces: Result<Vec<_>, _> = tokens
            .iter()
            .map(|token| self.emission_bytes(std::slice::from_ref(token)))
            .collect();
        let (text, invalid_utf8) = crate::emission::replaced(&bytes);
        Ok(crate::emission::Emission {
            text,
            invalid_utf8,
            token_bytes: pieces
                .ok()
                .and_then(|pieces| crate::emission::token_bytes(&bytes, &pieces)),
        })
    }

    /// The sampled tokens back as text under the strict conversion, so bytes
    /// that are not UTF-8 fault here. The serve path takes [`Self::emission`];
    /// this stays for the device tests that assert a text is UTF-8 whole.
    pub fn detokenize(&self, tokens: &[TokenId]) -> Result<String, DecodeFault> {
        String::from_utf8(self.emission_bytes(tokens)?).map_err(|error| DecodeFault::Engine {
            detail: error.to_string(),
        })
    }

    /// The emission's bytes: each sampled token's piece, concatenated, before
    /// any text conversion on the GGUF container. [`Self::emission`] is these
    /// bytes as the replaced decode, and [`Self::detokenize`] the same bytes
    /// converted strictly. **On the Native container the
    /// tokenizer decodes to text itself and replaces what is not UTF-8 as it
    /// does**, so there the bytes are that text's, always UTF-8, and the
    /// model's raw bytes are not recoverable.
    pub fn emission_bytes(&self, tokens: &[TokenId]) -> Result<Vec<u8>, DecodeFault> {
        #[cfg(not(feature = "gguf"))]
        let _ = tokens;
        match &self.model {
            #[cfg(feature = "gguf")]
            LoadedModel::Gguf(model) => {
                // The whole sequence decodes together: a multi-byte character
                // split across two tokens is ordinary under a byte-pair
                // vocabulary, and per-token conversion would break it where
                // the split fell. The bytes are gathered per token here and
                // the conversion takes the concatenation in one pass, so a
                // split character is joined there rather than rendering
                // wrong, and the stream's pending buffer holds the bytes of
                // one until the token that completes it. Each piece is
                // appended by the vocabulary's own call, which grows the
                // buffer to the size the engine reports for a piece that
                // does not fit and renders it again, so a piece of any length
                // lands whole and none faults.
                let mut bytes = Vec::new();
                for token in tokens {
                    let token = llama_cpp_2::token::LlamaToken(token.0 as i32);
                    model
                        .model()
                        .vocab()
                        .token_to_piece_into(token, &mut bytes, true, None);
                }
                Ok(bytes)
            }
            // The tokenizer's text, already replaced (see the doc above).
            #[cfg(feature = "cuda")]
            LoadedModel::Native(model) => model.detokenize(tokens).map(String::into_bytes),
            #[allow(unreachable_patterns)]
            _ => Err(DecodeFault::ContainerNotBuilt {
                container: self.header.container,
            }),
        }
    }

    /// The artifact's declared end-of-sequence token.
    ///
    /// **Kept as a backstop and no longer as the turn's close.** It was both
    /// until [`Self::stop_set`] landed, on the reading that "for every shipped
    /// chat family the EOS is the turn-close marker itself", which held for the
    /// qwen artifacts declaring `<|im_end|>` there and fails for gemma4, whose
    /// EOS is `<eos>` and whose turn closes with `<turn|>` in `eot_token_id`.
    /// A model that ends the sequence outright should still stop, so this joins
    /// the family's set rather than leaving it.
    pub fn declared_eos(&self) -> Result<TokenId, DecodeFault> {
        match &self.model {
            #[cfg(feature = "gguf")]
            LoadedModel::Gguf(model) => Ok(TokenId(model.model().vocab().eos().0 as u32)),
            #[cfg(feature = "cuda")]
            LoadedModel::Native(model) => Ok(model.declared_eos()),
            #[allow(unreachable_patterns)]
            _ => Err(DecodeFault::ContainerNotBuilt {
                container: self.header.container,
            }),
        }
    }

    /// **The stop set this artifact and this family agree on**, per
    /// `weaver-spu-Spec` sections 4.3 and 5.
    ///
    /// The family declares its stop conditions as strings and this promotes
    /// them against the artifact's own vocabulary, which is the only place the
    /// two can be checked against each other. **The declaration is the
    /// authority and the artifact is the check**, the reverse of what this
    /// crate did before: a stop set read from `token_eos` alone is a set the
    /// family never declared, and it agreed with the family only for as long
    /// as every carried artifact happened to put its turn-close marker there.
    ///
    /// **The first declared condition is the turn's close**, and that ordering
    /// is what [`StopSet::terminator`] reads. It is the token made resident
    /// after a generation, so the residency holds a closed turn rather than a
    /// turn ended by whatever the artifact calls end-of-sequence. All four
    /// carried families declare their turn-close first.
    ///
    /// A condition that does not promote to exactly one token is **named
    /// rather than dropped**, in [`StopSet::unpromoted`]. Llama's `<|eom_id|>`
    /// is the standing case: it arrived with 3.1 and the tokenizer this
    /// workshop can reach is 3.0-era, which splits it. A stop condition that
    /// reaches the sampler as several tokens can never match one drawn token,
    /// so carrying it would be a stop that silently never fires.
    ///
    /// **The turn's close failing to promote refuses**, because a family whose
    /// close cannot be recognised generates to the token cap on every turn and
    /// leaves the marker in the emission as prose.
    pub fn stop_set(&self, family: &dyn family::Family) -> Result<StopSet, DecodeFault> {
        promote_stop_conditions(
            family.stop_conditions(),
            self.declared_eos()?,
            |condition| self.tokenize(condition),
        )
    }

    /// The flush mechanism this residency's family declares, per Spec section
    /// 4.4. Read from the declaration rather than inferred from a version
    /// string, which is the whole of that section's claim.
    ///
    /// Reached only from the engine arm, so a build carrying no engine has no
    /// caller for it. The allow says that rather than widening the build's
    /// surface to quiet a lint.
    #[cfg_attr(not(feature = "gguf"), allow(dead_code))]
    fn flush_mechanism(&self) -> Result<FlushMechanism, DecodeFault> {
        Ok(self.declaration.flush)
    }

    /// **The adapter this residency holds, as the record states it**, per
    /// the adapter binding amendment ADP-3: `None` for a base-only load. The
    /// identity is the resident's own (LORA-5), so the record names what was
    /// loaded rather than what was declared.
    pub fn adapter(&self) -> Option<&crate::lora::RecordedAdapter> {
        match &self.model {
            #[cfg(feature = "gguf")]
            LoadedModel::Gguf(model) => model.adapter_record(),
            #[allow(unreachable_patterns)]
            _ => None,
        }
    }
}

/// The residency, which begins empty and admits once.
#[derive(Debug, Default)]
pub struct Residency {
    resident: Option<Resident>,
    /// Set once an admit has been attempted, successfully or not. Once-only is
    /// a property of the process rather than of whether the first attempt
    /// happened to succeed.
    admit_attempted: bool,
}

impl Residency {
    pub fn new() -> Self {
        Residency::default()
    }

    pub fn resident(&self) -> Option<&Resident> {
        self.resident.as_ref()
    }

    /// Run the charter's five steps in order.
    ///
    /// `positions` is the context capacity the session will open with, which
    /// sizes the KV term of each device's share (PAIR-4).
    pub fn admit(
        &mut self,
        binding: &ModelBinding,
        headroom: Headroom,
        positions: u32,
        readout: ReadoutElection,
        surprisal_elected: bool,
    ) -> Result<&Resident, AdmitRefusal> {
        self.admit_declared_on(
            binding,
            headroom,
            positions,
            readout,
            surprisal_elected,
            &DeviceSide::of_process(),
        )
    }

    /// **The declaration is the caller**, per the adapter binding amendment
    /// ADP-2: the adapter request is the binding's declared table, member
    /// for member, admitted on the one path LORA-1 has the fixture share. A
    /// base-only binding admits with no request.
    pub(crate) fn admit_declared_on(
        &mut self,
        binding: &ModelBinding,
        headroom: Headroom,
        positions: u32,
        readout: ReadoutElection,
        surprisal_elected: bool,
        side: &DeviceSide<'_>,
    ) -> Result<&Resident, AdmitRefusal> {
        let request = binding.adapter.as_deref().map(crate::lora::Request::from);
        self.admit_on(
            binding,
            headroom,
            positions,
            readout,
            surprisal_elected,
            request.as_ref(),
            side,
        )
    }

    /// The admission against a stated environment and driver. Production
    /// reaches it through [`DeviceSide::of_process`]; a test states both, so
    /// the order of the device judgments is watched with no device.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn admit_on(
        &mut self,
        binding: &ModelBinding,
        headroom: Headroom,
        positions: u32,
        readout: ReadoutElection,
        surprisal_elected: bool,
        adapter: Option<&crate::lora::Request>,
        side: &DeviceSide<'_>,
    ) -> Result<&Resident, AdmitRefusal> {
        if self.admit_attempted {
            return Err(AdmitRefusal::AlreadyAttempted);
        }
        self.admit_attempted = true;

        if let Some(request) = adapter {
            request.validate().map_err(AdmitRefusal::Adapter)?;
        }

        // Step one. Resolve the binding to an artifact. Free.
        let (path, reference_kind) =
            artifact::resolve_with_kind(&binding.artifact).map_err(|refusal| {
                AdmitRefusal::on_artifact(
                    refusal,
                    std::path::Path::new(&binding.artifact.0),
                    "resolve",
                )
            })?;

        // Open it once and hold it. Every read after this, the header, the
        // load, and the hash, goes through this descriptor, so a name replaced
        // mid-admit cannot make the three observe three different files, and
        // the kind check runs on what was opened rather than on the name.
        let mut pinned = artifact::pin(&path)
            .map_err(|refusal| AdmitRefusal::on_artifact(refusal, &path, "pin"))?;

        // Step two. Read what the artifact declares about itself, without
        // loading it and without touching a device. Free.
        let header = artifact::read_header(&mut pinned, reference_kind)
            .map_err(|refusal| AdmitRefusal::on_artifact(refusal, &path, "header"))?;
        // **PAIR-4: the header read reaches every shard's tensor directory**,
        // still reading no tensor data and touching no device. A directory
        // that does not parse refuses as the header read refuses, naming the
        // shard. The floor's refusal carries no detail, so the fault's own
        // account goes to standard error as one typed line, the operator's
        // record of why.
        let layout = match header.container {
            artifact::Container::Gguf => Some(Layout::read(&pinned.paths()).map_err(|fault| {
                let shard = pinned.names().get(fault.shard).unwrap_or(&path);
                eprintln!("{}", layout_fault_line(shard, &fault.detail));
                AdmitRefusal::on_artifact(LifecycleRefusal::ArtifactUnreadable, shard, "header")
            })?),
            artifact::Container::Safetensors => None,
        };

        if let Some(request) = adapter
            && header.container != artifact::Container::Gguf
        {
            return Err(AdmitRefusal::Adapter(crate::lora::Failure::new(
                request,
                crate::lora::FailureKind::Incompatible,
                "adapter-backend",
                "an adapter requires the GGUF backend",
            )));
        }

        // LORA-2: directory checks precede device judgment and allocation.
        let mut adapter = adapter
            .map(|request| {
                crate::lora::prepare(request, &pinned.paths(), &header.family.0)
                    .map_err(AdmitRefusal::Adapter)
            })
            .transpose()?;

        // Step three, cheapest first. The width condition is a comparison
        // between the binding's count and the family's declaration and reads
        // nothing; the room and reach conditions each cost a driver query. A
        // set failing more than one condition refuses on the cheapest, which is
        // what puts the width refusal inside a test on a machine with no device.
        // **The entry is selected here, at the first step that needs it.**
        // This step already resolved the family, because the width it compares
        // against is a property of an entry rather than of an architecture.
        // Selecting hashes the artifact's chat template for every key
        // (template identity amendment TID-3), which is text the header read
        // already holds and no device query, so the cheapest-first ordering
        // is unchanged.
        let form = header.chat_templates.reading();
        let declaration = family::select(&header.family, form).map_err(|refusal| {
            // TID-4: the refusal carries no detail, so the account of what
            // to do goes to standard error as one typed line.
            if header.container == artifact::Container::Safetensors
                && reference_kind == artifact::Reference::File
                && matches!(refusal, family::FamilyRefusal::TemplateAbsent(_))
            {
                eprintln!("{}", file_binding_line(&path));
            }
            AdmitRefusal::Family(refusal)
        })?;
        let generation_opener = match form {
            family::TemplateReading::One(text) => family::opener(declaration, text),
            _ => declaration.generation_opener,
        };
        family::judge_width(declaration, binding.devices.len() as u32)
            .map_err(AdmitRefusal::Family)?;

        // **The readout election is judged against the entry selected above**,
        // per Spec
        // section 7 and the charter's fail-cheap-or-lie-expensive rule. It
        // reads the family's declaration and nothing else, so it costs no
        // device query and sits with the other free judgments. Moved to the
        // first turn instead, the load succeeds and the turn fails, which is
        // the expensive lie the rule forbids and what section 10's watch
        // perturbs.
        readout::judge(readout, declaration).map_err(AdmitRefusal::Readout)?;
        // **The context against the file's own number** (Spec section 3): past
        // it the engine only writes a warning to its log and runs on. The
        // native loader judges its config's.
        if let Some(trained) = header.trained_context
            && u64::from(positions) > trained
        {
            return Err(AdmitRefusal::LoadFailed {
                detail: format!(
                    "a context of {positions} is past the {trained} tokens that the model was trained for, and its file names no stretching of its positions"
                ),
            });
        }
        judge_distinct(&binding.devices)?;
        // **PAIR-1: the mask, before any device query.** Free: it reads two
        // variables of this process.
        devices::judge_mask(&binding.devices, &side.visibility).map_err(AdmitRefusal::Mask)?;
        // **The division and each device's share**, both free: arithmetic
        // over the header and the directories read above.
        let plan = plan(
            layout.as_ref(),
            &binding.devices,
            positions,
            adapter.as_ref().map(|adapter| &adapter.identity),
            || {
                pinned
                    .len()
                    .map_err(|refusal| AdmitRefusal::on_artifact(refusal, &path, "size"))
            },
        )?;
        // **PAIR-2, then room and reach**, the conditions that cost a driver
        // query. A build with no driver refuses at the first of them.
        let Some(query) = side.query else {
            return Err(AdmitRefusal::Device);
        };
        devices::judge_identical(&binding.devices, query).map_err(AdmitRefusal::DeviceRefused)?;
        judge_room(&binding.devices, &plan, headroom.0, query)?;

        // **The weights hash is judged here, the last free step**, per Spec
        // section 3: computed by reading the artifact, never taken from a
        // manifest handed in, fresh with no cache across an artifact change,
        // and an artifact whose identity cannot be computed refuses before any
        // device is taken, on the operator's ruling of 2026-10-01. The members
        // the load reads are hashed through the descriptors it will read them
        // through. The hash's subject is the operator's reference, which may
        // name a directory whose members beyond the container are part of the
        // artifact's identity.
        let reference = std::path::PathBuf::from(&binding.artifact.0);
        let weights_hash = artifact::weights_hash(&reference, reference_kind, &mut pinned, &header)
            .map_err(|refusal| AdmitRefusal::on_artifact(refusal, &reference, "hash"))?;
        // **The header is read again beside the hash** (TID-3): a chat form
        // that changed, appeared or went since it selected the entry would
        // leave a record that names another one, so the load refuses.
        artifact::unchanged(&mut pinned, reference_kind, &header)
            .map_err(|refusal| AdmitRefusal::on_artifact(refusal, &path, "header"))?;

        if let Some(adapter) = &mut adapter {
            adapter
                .verify(&weights_hash.0)
                .map_err(AdmitRefusal::Adapter)?;
        }

        // Step four. Take the devices in shard order and load each shard. The
        // binding's order is the shard order, and the loader's one door is the
        // admission this function just proved.
        // The loader is handed the descriptor's own path, not the operator's
        // name, so it opens the file the judgments were made against.
        //
        // **This carries no instrument and the ground is stated.** Handing the
        // operator's name here instead loads the same file on every path a
        // fixture can build, so the perturbation passes: what the pin defends
        // against is a replacement landing inside the load, and watching it
        // needs a concurrent replacer this suite does not introduce. The kind
        // check on the descriptor is watched, the identity of the descriptor
        // is not.
        let pinned_path = pinned.path();
        let pinned_paths = pinned.paths();
        #[cfg(feature = "cuda")]
        let sidecars = pinned.sidecar_dir();
        let admission = Admission {
            #[cfg(feature = "gguf")]
            adapter: adapter.as_ref(),
            path: &pinned_path,
            paths: &pinned_paths,
            #[cfg(feature = "cuda")]
            sidecars: sidecars.as_deref(),
            #[cfg(feature = "cuda")]
            positions,
            header: &header,
            devices: &binding.devices,
            division: plan.division.as_ref(),
            #[cfg(feature = "gguf")]
            headroom: headroom.0,
            _admitted: (),
        };
        let model = load(&admission)?;

        // Step five. Confirm.
        self.resident = Some(Resident {
            artifact: path,
            header,
            declaration,
            generation_opener,
            devices: binding.devices.clone(),
            weights_hash,
            readout,
            surprisal_elected,
            placement: Placement {
                visible: Visibility::mask(&binding.devices),
                division: plan.division,
                shares: plan.shares,
                needs: plan.needs,
                input_bytes: layout.as_ref().map(Layout::input_bytes),
            },
            model,
        });
        Ok(self.resident.as_ref().expect("set immediately above"))
    }

    /// Free the device, then answer.
    ///
    /// Stop serving, free the weights and the working allocations and the cache
    /// together because they are one residency, then confirm. A confirmation is
    /// a fact about the device rather than a statement of intent, and the
    /// archived tree's inverse ordering is what its own record names as
    /// producing an overcommit. The free happens inside this function, so the
    /// caller cannot answer before it: the ordering is by construction rather
    /// than by a comment asking the caller to wait.
    pub fn release(&mut self) -> Result<(), LifecycleRefusal> {
        let Some(resident) = self.resident.take() else {
            return Err(LifecycleRefusal::NoResidency);
        };
        // ADP-2: a load released before any session opened leaves the
        // placement window open, and the release is its last chance to close.
        #[cfg(feature = "gguf")]
        crate::lora::observation::close_window();
        // The drop is the free: the weights, the working allocations, and the
        // cache go together because they are one residency, and they go here,
        // inside this function, so the caller cannot answer before the device
        // is free. The engine's own drop is what returns the memory.
        drop(resident);
        Ok(())
    }
}

/// The set's ordinals must be distinct, judged with the free conditions.
fn judge_distinct(devices: &[DeviceOrdinal]) -> Result<(), AdmitRefusal> {
    for (index, device) in devices.iter().enumerate() {
        if devices[..index].contains(device) {
            return Err(AdmitRefusal::DuplicateDevice { ordinal: device.0 });
        }
    }
    Ok(())
}

/// The typed standard-error line for a tensor directory that does not parse:
/// the shard and the reader's own account, which the refusal cannot carry.
fn layout_fault_line(shard: &Path, detail: &str) -> String {
    serde_json::json!({
        "layout_fault": {"shard": shard.display().to_string(), "detail": detail}
    })
    .to_string()
}

/// The typed standard-error line for a safetensors binding that names a file:
/// what stands beside it is not read, and what to declare instead.
fn file_binding_line(file: &Path) -> String {
    serde_json::json!({
        "file_binding": {
            "file": file.display().to_string(),
            "detail": "a safetensors model's chat form stands beside its weights and is read \
                       only where the artifact names the directory: declare the directory",
        }
    })
    .to_string()
}

/// The environment and driver an admission judges against.
pub(crate) struct DeviceSide<'a> {
    pub visibility: Visibility,
    /// `None` where no driver is compiled in: the first condition that needs
    /// one refuses, rather than pretending it passed.
    pub query: Option<&'a dyn DeviceQuery>,
}

impl DeviceSide<'static> {
    /// This process's environment and the driver this build carries.
    pub(crate) fn of_process() -> DeviceSide<'static> {
        DeviceSide {
            visibility: Visibility::of_process(),
            #[cfg(feature = "cuda")]
            query: Some(&crate::gpu::Driver),
            #[cfg(not(feature = "cuda"))]
            query: None,
        }
    }
}

/// The division and the per-device needs the room judgment reads.
struct Plan {
    division: Option<Division>,
    shares: Option<Vec<Share>>,
    needs: Vec<u64>,
    /// Whether the load is adapted, so the room judgment adds the second
    /// context's headroom (SCL-3). Carried here so the judgment reads the
    /// same adapter the charge was computed from.
    adapted: bool,
}

/// **The free half of the device judgment**: the PAIR-3 division and each
/// device's PAIR-4 share, from the header and the directories, reading no
/// device.
///
/// A GGUF artifact divides by its layer count, and the load places every
/// architecture by that division. Its devices are charged their own shares,
/// unless its architecture is recurrent or hybrid ([`Layout::deferred`]):
/// then no cache is charged until the second child act, and a device is asked
/// for the even fraction of the file or for the tensors the division puts on
/// it, whichever is more (#490). A native artifact keeps the even fraction: its
/// tensor-parallel pair shards every layer across both devices, so no device
/// holds whole layers. The even fraction charges each device the whole
/// adapter, the preflight bound LORA-2 set before placement was declared.
fn plan(
    layout: Option<&Layout>,
    devices: &[DeviceOrdinal],
    positions: u32,
    adapter: Option<&crate::lora::Identity>,
    file_bytes: impl FnOnce() -> Result<u64, AdmitRefusal>,
) -> Result<Plan, AdmitRefusal> {
    let overflow = || AdmitRefusal::LoadFailed {
        detail: "the room judgment's byte count overflowed".into(),
    };
    let division = layout.and_then(|layout| Division::even(layout.layers(), devices.len()));
    if let (Some(layout), Some(even)) = (layout, division.as_ref())
        && !layout.deferred()
    {
        let shares = layout
            .shares(even, positions, adapter.map(|a| &a.target_bytes))
            .ok_or_else(overflow)?;
        let needs = shares
            .iter()
            .map(|share| charged(share, adapter.is_some()).ok_or_else(overflow))
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(Plan {
            division,
            shares: Some(shares),
            needs,
            adapted: adapter.is_some(),
        });
    }
    // The width was judged before this, so the divisor is known non-zero.
    // **This path charges no KV cache, for either context** (SCL-3): the
    // file over the width and the whole adapter, until PAIR-4's second child
    // act classifies the recurrent and hybrid layouts. An adapted load still
    // takes the second headroom. Where the layers are divided, a device that
    // holds more than the fraction is asked for what it holds.
    let shard = file_bytes()? / devices.len() as u64;
    let adapter_bytes = adapter.map_or(0, |a| a.tensor_bytes);
    let held = match (layout, division.as_ref()) {
        (Some(layout), Some(even)) => layout.held(even).ok_or_else(overflow)?,
        _ => vec![Share::default(); devices.len()],
    };
    let needs = held
        .iter()
        .map(|held| held.total()?.max(shard).checked_add(adapter_bytes))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(overflow)?;
    Ok(Plan {
        division,
        shares: None,
        needs,
        adapted: adapter.is_some(),
    })
}

/// **A device's charge, the second context's cache included on an adapted
/// load**, per the adapter scale amendment SCL-3 and PAIR-4: the session
/// may hold a context at a second scale, and its KV cache is computed as
/// the first's. `None` on overflow.
fn charged(share: &Share, adapted: bool) -> Option<u64> {
    let total = share.total()?;
    if adapted {
        total.checked_add(share.cache)
    } else {
        Some(total)
    }
}

/// **The headroom the room judgment adds to each device's charge**: the
/// residency's own, and on an adapted load the same again, the stand-in for
/// the second context's compute and output buffers (SCL-3, PAIR-4). No
/// compute-buffer estimate is made. `None` on overflow.
fn room_headroom(headroom: u64, adapted: bool) -> Option<u64> {
    if adapted {
        headroom.checked_mul(2)
    } else {
        Some(headroom)
    }
}

/// **Room and reach with an adapted load's second headroom** (SCL-3): the
/// plan's needs already carry the second context's cache, and on an adapted
/// plan the headroom is added a second time here, the stand-in for its
/// compute and output buffers.
fn judge_room(
    devices: &[DeviceOrdinal],
    plan: &Plan,
    headroom: u64,
    query: &dyn devices::DeviceQuery,
) -> Result<(), AdmitRefusal> {
    let room = room_headroom(headroom, plan.adapted).ok_or_else(|| AdmitRefusal::LoadFailed {
        detail: "the room judgment's byte count overflowed".into(),
    })?;
    devices::judge_room_and_reach(devices, &plan.needs, room, query)
        .map_err(AdmitRefusal::DeviceRefused)
}

/// Step four: load by the container the header declared.
///
/// **Both paths are real where the build carries them.** A container whose
/// backend this build does not carry refuses by name rather than reporting a
/// device condition, so an operator with a healthy card is not sent to look
/// at it.
fn load(admission: &Admission<'_>) -> Result<LoadedModel, AdmitRefusal> {
    match admission.header().container {
        #[cfg(feature = "gguf")]
        crate::artifact::Container::Gguf => {
            crate::decoder::gguf::ResidentModel::load(admission).map(LoadedModel::Gguf)
        }
        #[cfg(not(feature = "gguf"))]
        crate::artifact::Container::Gguf => Err(AdmitRefusal::BackendNotBuilt),
        #[cfg(feature = "cuda")]
        crate::artifact::Container::Safetensors => {
            crate::decoder::native::ResidentModel::load(admission)
                .map(|model| LoadedModel::Native(Box::new(model)))
        }
        #[cfg(not(feature = "cuda"))]
        crate::artifact::Container::Safetensors => Err(AdmitRefusal::BackendNotBuilt),
    }
}

#[cfg(test)]
mod tests;
