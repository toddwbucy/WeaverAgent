//! conforms: spu-shard-widths-are-a-set
//! conforms: spu-widths-set-pinned-by-doctest
//! conforms: spu-registry-no-silent-substitution
//! conforms: spu-share-kernels-own-orchestration
//! conforms: spu-parse-reports-unrecovered-call
//! conforms: spu-system-folds-where-the-template-has-no-system-turn
//! conforms: spu-architecture-and-markers-are-unique
//!
//! The family surface and its registry, per `weaver-spu-Spec` section 5.
//!
//! **One module per family, and the kernels shared beneath.** Everything a
//! family defines lives in that family's module: its marker vocabulary, its
//! template rendering, the parse of its own output, and its stop conditions.
//! What is common sits here as machinery the families drive rather than as
//! behaviour they inherit, which is the archived tree's share-kernels-own-
//! orchestration rule promoted to structure. [`scan`] is that kernel: it walks
//! an emission against whatever [`Markers`] a family hands it and owns no
//! marker of its own.
//!
//! The placement is the whole of the claim, and Spec section 5 buys it by
//! non-purchase: a module boundary reads the same to a test as to a reader, so
//! no test is written for it here. What a reader checks is that no marker
//! string appears in this file and that each family's constants sit in its own.
//!
//! **The registry is compile-time and admission consults it.** A family the
//! binary does not carry is a refused admit **naming the family**, which is the
//! archived tree's own no-silent-substitution ruling carried forward from its
//! encoder registry. Nothing here falls back to a nearest match: a substitution
//! that succeeds quietly is how a model runs under the wrong template.
//!
//! **The shard widths are a set rather than a maximum.** The field's type is a
//! set, so a maximum can no longer be declared, only read wrongly. The doctest
//! below reads a declaration carrying a non-contiguous set literal, which is
//! what makes the type unable to express the maximum it replaced:
//!
//! ```
//! use weaver_spu::family::Declaration;
//! // A non-contiguous set: this backend shards across one device or four, and
//! // not across two or three. No maximum describes that, which is the point.
//! const SPARSE: Declaration = Declaration {
//!     family: "sparse-example",
//!     shard_widths: &[1, 4],
//!     template: "{message}",
//!     generation_opener: "",
//!     renderer: weaver_spu::family::qwen2::renderer,
//!     // Empty: this example's architecture is its own, so nothing competes
//!     // with it and no marker set is read to choose.
//!     selecting_markers: &[],
//!     flush: weaver_spu::decoder::backend::FlushMechanism::TruncateToPosition,
//!     taps_readout: true,
//!     taps_column: false,
//! };
//! assert!(SPARSE.shards_across(4));
//! assert!(!SPARSE.shards_across(2));
//! assert!(!SPARSE.shards_across(3));
//! ```

use weaver_traits::{ContentBlock, Message, Role};
use weaver_types::{LifecycleRefusal, TokenRefusal, ToolName};

use crate::decoder::backend::FlushMechanism;

pub mod gemma4;
pub mod gpt_oss;
pub mod granite;
pub mod llama;
pub mod mistral3;
pub mod modernbert;
pub mod phi;
pub mod qwen2;
mod recorded;
mod rendered;

pub use recorded::recover;
#[cfg(feature = "gguf")]
pub(crate) use recorded::stretches;
pub use rendered::{MarkerTexts, Rendered};

/// Why a family could not render a message.
///
/// **The crate's own vocabulary rather than the floor's**, for the reason
/// [`FamilyRefusal`] is: what a render refuses on is a family fact, and the
/// wire's word for it is the composition root's to choose. The [`From`] below
/// is where the two meet.
///
/// One case, and both of the floor's growth points feed it. `Role` and
/// `ContentBlock` are each `non_exhaustive`, so a family's rendering is a match
/// with a wildcard arm, and what the wildcard means is that this family has no
/// rendering for what arrived. **That is the contract's own case rather than
/// one invented here:** a family renders the tool shapes its template names,
/// as [`qwen2`] and [`granite`] do, and refuses the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderRefusal {
    /// The message carries a role or a block this family has no rendering for.
    MalformedForFamily,
}

impl From<RenderRefusal> for TokenRefusal {
    /// What crosses the seam. A render that refused is the delta malformed for
    /// the family, which is the only shape the decode contract carries for it.
    fn from(_: RenderRefusal) -> Self {
        TokenRefusal::MalformedDelta
    }
}

/// **The role names most families render, as a shared kernel they drive.**
///
/// A family calls this because its wire vocabulary happens to be the canonical
/// one, not because it inherits it. A family whose wire name differs writes its
/// own match and does not call this, which is the whole of how [`gemma4`]
/// renders its assistant as `model` without any other family learning the word.
///
/// The wildcard arm is the floor's growth point, `Role` being `non_exhaustive`.
/// No test can construct its subject today, every current case being rendered.
pub fn common_role_name(role: &Role) -> Result<&'static str, RenderRefusal> {
    Ok(match role {
        Role::System => "system",
        Role::User => "user",
        Role::Assistant => "assistant",
        Role::ToolResult => "tool",
        _ => return Err(RenderRefusal::MalformedForFamily),
    })
}

/// A message's text, joined, for the families that render text and nothing
/// else.
///
/// A block that is not text is unrenderable rather than skipped: a tool call
/// silently dropped from a prompt is a turn the model answers without knowing
/// what it was asked, which is the silent substitution this crate refuses
/// everywhere else.
///
/// **The role says whose text it is**, per SPU-RENDER: an assistant's turn is
/// the model's own emission and every other turn's text is from outside it.
pub fn text_content(message: &Message) -> Result<Rendered, RenderRefusal> {
    let mut content = Rendered::default();
    for block in &message.content {
        match block {
            ContentBlock::Text { text } if message.role == Role::Assistant => {
                content.push_own(text)
            }
            ContentBlock::Text { text } => content.push_outside(text),
            // An unrecovered call renders back as written in the assistant's
            // turn and nowhere else, per Spec section 5: the fragment's bytes
            // unchanged, so a rebuilt context matches what the model emitted.
            ContentBlock::UnrecoveredCall { fragment } if message.role == Role::Assistant => {
                content.push_own(fragment)
            }
            _ => return Err(RenderRefusal::MalformedForFamily),
        }
    }
    Ok(content)
}

/// **The shared rendering kernel: every message through the family's own delta
/// rendering, in order, and nothing else.**
///
/// It holds no marker, no role name, and no preamble, which is what keeps a
/// family's whole vocabulary inside that family's module. A family whose
/// identity prefix opens with something the turns do not repeat adds it around
/// this call rather than inside it - see [`gemma4::Gemma4::render_identity`],
/// where the once-per-prefix `<bos>` lives.
pub fn render_each(family: &dyn Family, messages: &[Message]) -> Result<Rendered, RenderRefusal> {
    // **The family's own preparation runs first, here and not at each call
    // site.** Every prefix rendering and the decode seam's delta rendering
    // both funnel through this function, so a family that folds is folded for
    // on both paths without either remembering to ask.
    let prepared = family.fold_for_template(messages)?;
    let mut rendered = Rendered::default();
    for message in &prepared {
        rendered.append(&family.render_delta(message)?);
    }
    Ok(rendered)
}

/// The complete generation input shared by append and placement measurement,
/// under SPU-RENDER. Schemas form one trailing user message before the family's
/// fold, so a final system message can fold into that message as usual.
///
/// This adapter authors no conversation event. It preserves the supplied
/// messages, takes no identity preamble, and appends the supplied generation
/// opener only after the complete sequence has rendered successfully. The
/// caller tokenizes the complete render against the resident vocabulary, its
/// outside text as plain text.
pub fn render_generation(
    family: &dyn Family,
    delta: &[Message],
    tool_schemas: &[String],
    generation_opener: &str,
) -> Result<Rendered, RenderRefusal> {
    let mut rendered = if tool_schemas.is_empty() {
        render_each(family, delta)?
    } else {
        let mut messages = delta.to_vec();
        messages.push(Message {
            role: Role::User,
            content: vec![ContentBlock::Text {
                text: tool_schemas.join("\n"),
            }],
        });
        render_each(family, &messages)?
    };
    rendered.push_own(generation_opener);
    Ok(rendered)
}

/// Renders a `System` message as user content, for the families whose
/// template names no system turn, merging it into the `User` turn that
/// follows where there is one.
///
/// **The canonical role is the floor's and the shape is the family's.**
/// `weaver-traits`' `Role` is the vocabulary the whole program speaks, and a
/// seated identity prefix is `System` in it, per `weaver-types-Spec` section
/// 2. A family whose template has no system turn is saying something about
/// its template, not about the vocabulary, so it renders that role rather
/// than refusing it.
///
/// **This is the template authority followed rather than a shape invented**,
/// which is the distinction `mistral3::Mistral3::render_delta` draws. Gemma
/// and Mistral both publish templates that carry system content into the
/// first user turn, so folding is what those authorities name; inventing
/// would be minting the `system` role into a template whose own marker set
/// has no such turn - `<|turn|>system` for gemma, a `[SYSTEM]` block for
/// mistral, neither of which either template names.
///
/// **Every `System` message folds, not only a leading one.** An earlier form
/// of this doc said otherwise while the code folded all of them, and the
/// code is the one that decides: a family that renders system content as
/// user content has no position at which the role becomes unrenderable, and
/// a mid-prefix system message refused while a leading one folded would be a
/// distinction with nothing behind it. `render_delta` renders a lone
/// `System` the same way for the same reason, which is what carries the
/// loop's own voice as well as the declaration's prefix.
///
/// A `System` message with no `User` after it becomes a user turn of its
/// own, there being nothing to fold into and a prefix that renders as
/// nothing being a prefix the record cannot account for. A prefix carrying
/// no `System` role is returned untouched.
///
/// **A block the family cannot render refuses rather than being dropped.**
/// The content is read through [`text_content`], so a `ToolCall` inside a
/// seated identity is `MalformedForFamily` as it was before this fold
/// existed. Copying only the text blocks would have opened the session on a
/// silently truncated prefix, which is an absence that reads as a
/// configuration.
///
/// conforms: spu-system-folds-where-the-template-has-no-system-turn
pub fn fold_system_into_first_user(messages: &[Message]) -> Result<Vec<Message>, RenderRefusal> {
    let mut out: Vec<Message> = Vec::with_capacity(messages.len());
    let mut carried: Option<String> = None;
    for message in messages {
        match (&message.role, carried.take()) {
            (Role::System, carried_before) => {
                // Several system messages in a row accumulate rather than
                // the last winning, an operator who wrote two having meant
                // both.
                let mut text = carried_before.unwrap_or_default();
                let piece = text_content(message)?.into_text();
                // Both sides are tested, not the buffer alone: an
                // empty-content `System` between two others would otherwise
                // contribute a separator and nothing to separate, giving
                // `one\n\n\n\nask`.
                if !text.is_empty() && !piece.is_empty() {
                    text.push_str("\n\n");
                }
                text.push_str(&piece);
                carried = Some(text);
            }
            (Role::User, Some(prefix)) => {
                let mut text = prefix;
                let piece = text_content(message)?.into_text();
                // Both sides, as the accumulate arm above.
                if !text.is_empty() && !piece.is_empty() {
                    text.push_str("\n\n");
                }
                text.push_str(&piece);
                out.push(Message {
                    role: Role::User,
                    content: vec![ContentBlock::Text { text }],
                });
            }
            (_, prefix) => {
                // The carried prefix has nothing of its own role to join, so
                // it stands as a user turn ahead of whatever this is.
                if let Some(text) = prefix {
                    out.push(Message {
                        role: Role::User,
                        content: vec![ContentBlock::Text { text }],
                    });
                }
                out.push(message.clone());
            }
        }
    }
    if let Some(text) = carried {
        out.push(Message {
            role: Role::User,
            content: vec![ContentBlock::Text { text }],
        });
    }
    Ok(out)
}

/// One piece of an emission, recovered.
#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    /// Ordinary assistant text.
    Text(String),
    /// A call the parser recovered whole: the marker opened and the name came
    /// back.
    Call { name: ToolName, arguments: String },
    /// A call the parser could not recover, kept as written in emission
    /// order, per Spec section 5 on the operator's ruling of 2026-10-13
    /// (#31): it crosses as an `UnrecoveredCall` block, never as text.
    Unrecovered { fragment: String },
}

/// A call the emission attempted and the parser could not recover.
///
/// **This is its own reported fact rather than a clean turn**, per Spec section
/// 5. The archived tree drew the same line between a call that could not be
/// rendered and a call whose name could not be recovered, and the second is
/// this. The fragment travels with it so the record holds what was attempted,
/// and it is deliberately not also emitted as [`Content::Text`]: a fragment
/// that arrives as ordinary prose is a failed call the turn reads as success.
/// It crosses the decode seam as data, its reason and grammar beside it, on
/// the operator's ruling of 2026-10-13 (#31), and never on standard error.
#[derive(Debug, Clone, PartialEq)]
pub struct Unrecovered {
    /// The span as written: from the family's opening marker through the
    /// closing marker that matches it, or to the end of the emission where that
    /// one never came or the family closes nothing, markers included, so the block and the report
    /// carry the same bytes and rendering the block back is a copy.
    pub fragment: String,
    /// Why the parse refused it.
    pub reason: Reason,
    /// The grammar that judged it.
    pub grammar: Grammar,
}

/// The scan kernel's closed reason set, per Spec section 5.
#[derive(Debug, Clone, PartialEq)]
pub enum Reason {
    /// The opening marker came and the closing marker that matches it never
    /// did, judged by the kernel before the family is asked.
    Unclosed,
    /// The family's recovery refused the fragment, with its parser's detail.
    Unparsed(String),
}

/// The family grammar that judged a fragment: the family's name and the
/// markers the kernel scanned with, read from the family's module.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grammar {
    pub family: &'static str,
    pub open: &'static str,
    pub close: Option<&'static str>,
}

/// What a parse answers with.
///
/// The verbatim emission rides alongside the canonical form because the decode
/// contract has both reaching the record, per the operator's end-to-end
/// requirement.
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub verbatim: String,
    pub content: Vec<Content>,
    pub unrecovered: Vec<Unrecovered>,
}

impl Parsed {
    /// Whether the emission attempted a call the parse could not recover.
    pub fn has_unrecovered_call(&self) -> bool {
        !self.unrecovered.is_empty()
    }

    /// The assistant text alone, joined. Used by tests that must show a
    /// fragment did **not** arrive as prose.
    pub fn text(&self) -> String {
        self.content
            .iter()
            .filter_map(|piece| match piece {
                Content::Text(text) => Some(text.as_str()),
                Content::Call { .. } | Content::Unrecovered { .. } => None,
            })
            .collect::<Vec<_>>()
            .join("")
    }
}

/// A family's control markers, handed to the shared kernel.
///
/// Every string here is the family's own and none is written in this module,
/// which is the placement rule stated as a type: the kernel cannot recognise a
/// marker no family gave it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Markers {
    /// The family's name, as the registry spells it, carried so the kernel
    /// can name the grammar that judged an unrecovered fragment.
    pub family: &'static str,
    /// What opens a call in this family's emissions.
    pub call_open: &'static str,
    /// What closes one, where the family closes them. `None` means the call
    /// runs to the end of the emission.
    pub call_close: Option<&'static str>,
}

/// The surface a family implements, small and named, per Spec section 5 and
/// charter section 14.
///
/// Six members and no seventh. Membership is the charter's enumeration and
/// takes no record of its own.
///
/// **The messages are the floor's, which is what section 5 says and what this
/// surface now reads.** It formerly took a message shape local to this module,
/// and nothing on the decode path called it: the render ran in the composition
/// root off the [`Declaration`]'s template string, so a family could hold no
/// rendering fact beyond that one constant. A family whose wire role differs
/// from the canonical one, or whose prefix opens with a string its turns do not
/// repeat, had nowhere to say so. Both arrived with [`gemma4`], and the repair
/// is this surface carrying the traffic Spec section 5 always said it carried.
pub trait Family {
    /// Render an identity prefix from canonical messages.
    ///
    /// The prefix's turns are all complete, so no generation opener belongs
    /// here. What may belong is a once-per-prefix preamble the per-turn
    /// rendering must not repeat.
    ///
    /// **It answers a text and no outside spans**, per SPU-RENDER: the seated
    /// identity is the operator's own words, and a marker in it is a marker.
    fn render_identity(&self, messages: &[Message]) -> Result<String, RenderRefusal>;

    /// Render a turn's delta, saying which of its text is from outside the
    /// model.
    fn render_delta(&self, message: &Message) -> Result<Rendered, RenderRefusal>;

    /// **What this family must do to a message sequence before rendering it**,
    /// defaulting to nothing.
    ///
    /// A family whose template names a system turn renders one and folds
    /// nothing for it. A family whose template names none folds `System` into
    /// the user turn that follows, per Spec section 5, and says so by
    /// overriding this. A family whose template writes adjacent tool results
    /// as one turn joins them here, as [`granite`] does, per Spec section
    /// 5.1.
    ///
    /// **It hangs off the trait rather than off each `render_identity`
    /// because the prefix is not the only path.** The control loop's opening
    /// and its re-entry are `System` and travel as a delta, so a fold wired
    /// into `render_identity` alone left them to render as two adjacent user
    /// turns - a shape both published templates avoid by merging, and one
    /// mistral's own template raises on. Placed here, [`render_each`] applies
    /// it and every caller is covered.
    ///
    /// **The merge is within one render call and does not span the prefix and
    /// the delta**, which are two: the prefix renders at `Open` and the delta
    /// at `AppendAndGenerate`. So a seated identity folds to one user turn and
    /// the first delta folds to a second immediately after it, adjacent with
    /// no assistant between. That adjacency stands and is not something this
    /// fold can close, the prefix being tokenized and resident before any
    /// delta exists - seating it later would retire the ruling of 2026-08-20
    /// that the prefix is processed at load as the functionality test. What
    /// the fold removes is the adjacency *within* each call, which on the old
    /// `role: user` declarations was three turns rather than two.
    fn fold_for_template(&self, messages: &[Message]) -> Result<Vec<Message>, RenderRefusal> {
        Ok(messages.to_vec())
    }

    /// Parse an emission into canonical content, this family's markers
    /// recognised. `ended_by` is the stop condition that ended the generation,
    /// as the family declared it, or `None` where no stop did (a length cut, a
    /// cancel, or a re-feed, which holds no terminator of the source's): a
    /// closing marker absent from the emission is met only where it is that
    /// stop, per Spec section 5.
    fn parse(&self, emission: &str, ended_by: Option<&str>) -> Parsed;

    /// The stop conditions this family declares.
    fn stop_conditions(&self) -> &'static [&'static str];

    /// The capabilities admission judges against.
    ///
    /// **A module serving several architecture keys answers for the key it is
    /// named after, not for the artifact in hand.** [`qwen2`] serves seven keys,
    /// so `Qwen2::declaration()` is qwen2's row whichever of them was admitted.
    /// A per-artifact fact is read from the entry admission resolved instead: by
    /// [`lookup`] against the architecture the header declares, or by [`select`]
    /// against the artifact's chat template where that architecture is contested,
    /// and that entry is retained for the session.
    fn declaration(&self) -> &'static Declaration;
}

/// The shared parse kernel.
///
/// **It owns no marker.** Every string it matches on arrives in `markers`, so a
/// family's vocabulary lives in the family's module and this function is the
/// orchestration the families drive rather than inherit.
///
/// **Call markers are matched by depth**, per Spec section 5 on the operator's
/// ruling of 2026-12-25. An opening marker outside any call begins one at depth
/// one, each opening marker inside it adds a level and each closing marker
/// takes one away, and the span ends where the depth is back at zero. So no
/// call that starts inside another call's span is ever a call of its own.
///
/// `recover` is the family's own name extraction, because how a name sits
/// inside a call fragment is a family fact. It is asked once for each span that
/// closed, with everything between the span's own two markers. Returning the
/// parser's detail is what produces an [`Unrecovered`] of [`Reason::Unparsed`],
/// and the fragment does not also become text. **An unclosed call is the
/// kernel's own judgement and the family is never asked**, per Spec section 5:
/// the depth was above zero where the emission ended, so the rest of the
/// emission is one fragment of [`Reason::Unclosed`] whatever lies inside it.
pub fn scan(
    emission: &str,
    ended_by: Option<&str>,
    markers: Markers,
    recover: impl Fn(&str) -> Result<(ToolName, String), String>,
) -> Parsed {
    scan_with(emission, ended_by, markers, recover, |text, marker| {
        text.find(marker)
    })
}

/// [`scan`], over the search it is handed, so that a test can count the bytes
/// the scan reads.
fn scan_with(
    emission: &str,
    ended_by: Option<&str>,
    markers: Markers,
    recover: impl Fn(&str) -> Result<(ToolName, String), String>,
    find: impl FnMut(&str, &str) -> Option<usize>,
) -> Parsed {
    let grammar = Grammar {
        family: markers.family,
        open: markers.call_open,
        close: markers.call_close,
    };
    let mut content = Vec::new();
    let mut unrecovered = Vec::new();
    let mut walk = Walk::new(emission, markers, find);
    // Everything before this is already answered.
    let mut answered = 0;

    while let Some(open) = walk.next() {
        // A closing marker outside any call is text.
        if !open.opens {
            continue;
        }
        if answered < open.start {
            content.push(Content::Text(emission[answered..open.start].to_string()));
        }
        // `inner` is what the family reads; `written` is the span as the model
        // wrote it, markers included, which is what an unrecovered call keeps.
        let span = walk.span_end(ended_by);
        let inner = &emission[open.end..span.inner_end];
        let written = &emission[open.start..span.end];
        answered = span.end;

        let refused = if span.closed {
            match recover(inner) {
                Ok((name, arguments)) => {
                    content.push(Content::Call { name, arguments });
                    None
                }
                Err(detail) => Some(Reason::Unparsed(detail)),
            }
        } else {
            Some(Reason::Unclosed)
        };
        if let Some(reason) = refused {
            content.push(Content::Unrecovered {
                fragment: written.to_string(),
            });
            unrecovered.push(Unrecovered {
                fragment: written.to_string(),
                reason,
                grammar,
            });
        }
    }

    if answered < emission.len() {
        content.push(Content::Text(emission[answered..].to_string()));
    }

    Parsed {
        verbatim: emission.to_string(),
        content,
        unrecovered,
    }
}

/// One marker met in an emission: where it stands, and whether it opens a call
/// or closes one.
struct Met {
    start: usize,
    end: usize,
    opens: bool,
}

/// Where a call's span ends: its inner text, the span with its closing marker,
/// and whether that marker came.
struct SpanEnd {
    inner_end: usize,
    end: usize,
    closed: bool,
}

/// A walk over an emission's call markers, in the order they stand.
///
/// **Each marker's next place is kept until the walk passes it**, so the
/// emission is searched once for each marker and no more. Searching for the
/// closing marker again at every opening one reads the rest of the emission
/// each time, which is quadratic over an emission of opening markers alone.
struct Walk<'a, F> {
    emission: &'a str,
    markers: Markers,
    find: F,
    next_open: Option<usize>,
    next_close: Option<usize>,
}

impl<'a, F: FnMut(&str, &str) -> Option<usize>> Walk<'a, F> {
    fn new(emission: &'a str, markers: Markers, mut find: F) -> Self {
        let next_open = find(emission, markers.call_open);
        let next_close = markers.call_close.and_then(|close| find(emission, close));
        Walk {
            emission,
            markers,
            find,
            next_open,
            next_close,
        }
    }

    /// The next marker, and the walk moved past it.
    fn next(&mut self) -> Option<Met> {
        let open = self
            .next_open
            .map(|at| (at, self.markers.call_open.len(), true));
        let close = self
            .next_close
            .zip(self.markers.call_close)
            .map(|(at, close)| (at, close.len(), false));
        let (start, length, opens) = match (open, close) {
            (Some(open), Some(close)) if close.0 < open.0 => close,
            (Some(open), _) => open,
            (None, close) => close?,
        };
        let end = start + length;
        let Walk { emission, find, .. } = self;
        let mut pass = |place: &mut Option<usize>, marker: &str| {
            if place.is_some_and(|at| at < end) {
                *place = find(&emission[end..], marker).map(|at| end + at);
            }
        };
        pass(&mut self.next_open, self.markers.call_open);
        if let Some(marker) = self.markers.call_close {
            pass(&mut self.next_close, marker);
        }
        Some(Met { start, end, opens })
    }

    /// Where the call whose opening marker the walk has just passed ends, and
    /// the walk moved to that end.
    ///
    /// Where the emission ends inside the call, **a closing marker that is the
    /// stop that ended the generation came as that stop**, drawn and not
    /// retained, and it closes one level. After a length cut, a cancel or
    /// another stop it never came, per Spec section 5. A family that closes
    /// nothing has no depth, and its call takes the rest of the emission.
    fn span_end(&mut self, ended_by: Option<&str>) -> SpanEnd {
        let whole = self.emission.len();
        let Some(close) = self.markers.call_close else {
            self.next_open = None;
            return SpanEnd {
                inner_end: whole,
                end: whole,
                closed: true,
            };
        };
        let mut depth = 1usize;
        while let Some(met) = self.next() {
            if met.opens {
                depth += 1;
                continue;
            }
            depth -= 1;
            if depth == 0 {
                return SpanEnd {
                    inner_end: met.start,
                    end: met.end,
                    closed: true,
                };
            }
        }
        SpanEnd {
            inner_end: whole,
            end: whole,
            closed: depth == 1 && ended_by == Some(close),
        }
    }
}

/// What a call's fragment holds before the first call inside it, for a family
/// whose recovery searches for its parts: a name or an arguments' opening
/// found past an inner opening marker is the inner call's, per Spec section 5.
pub fn before_an_inner_call<'a>(fragment: &'a str, call_open: &str) -> &'a str {
    fragment
        .split_once(call_open)
        .map_or(fragment, |(own, _)| own)
}

/// The detail of a recovery that met an inner call before the arguments.
pub const INNER_CALL_FIRST: &str = "another call opens before the arguments";

/// The detail of a recovery whose arguments hold an inner call and are not
/// whole around it, so that the inner call may stand after them and not in them.
pub const INNER_CALL_OUTSIDE: &str = "another call stands outside the arguments";

/// A family's name, as the artifact header declares it.
///
/// Held in the header's own spelling, which is what a refusal names. The
/// registry matches it by [`same_key`], so the spelling is kept for the record
/// and folded for the comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FamilyName(pub String);

/// What one family declares about itself, at compile time.
///
/// **No [`PartialEq`], and the reason is [`Declaration::renderer`].** A
/// function pointer's address is not guaranteed unique, so a derived comparison
/// would answer about addresses rather than about families and the compiler
/// says so. Nothing compares declarations - what callers read is a field - so
/// the derive is dropped rather than hand-written around the one member that
/// cannot answer.
#[derive(Debug, Clone, Copy)]
pub struct Declaration {
    /// The name an artifact header must carry to select this family.
    pub family: &'static str,
    /// **The widths this backend can shard across, as a set.** Membership is
    /// the test, never a comparison against a bound: a set is what lets a
    /// backend declare that it shards across one or four and not two.
    pub shard_widths: &'static [u32],
    /// The template this family renders the harness's canonical messages
    /// through.
    pub template: &'static str,
    /// **What a delta's rendering closes with: the assistant's turn opened
    /// and left unfinished**, so the generation completes that turn rather
    /// than electing a speaker. Appended to the delta's rendering only, never
    /// to the identity prefix, whose turns are all complete.
    pub generation_opener: &'static str,
    /// **The family's renderer, cited rather than written here**, for the
    /// reason [`Declaration::template`] is cited: the module is the authority
    /// and this table points at it.
    ///
    /// A function returning the object rather than the object itself, because
    /// a `&dyn` field would take this struct's derived [`PartialEq`] with it
    /// and the width judgment reads declarations by value. **One table, not
    /// two:** a second map from family name to renderer would be the same fact
    /// in two places with no authority named, which G5 files as a defect.
    pub renderer: fn() -> &'static dyn Family,
    /// **The markers this entry renders, which select it among the entries
    /// sharing its architecture**, per Spec section 5.
    ///
    /// Cited from the family module rather than written here, for the reason
    /// [`Declaration::template`] is cited: the module is the authority for
    /// what it emits, and a second spelling here would be one fact in two
    /// places with no authority named.
    ///
    /// **Read only where an architecture is contested.** An architecture
    /// carrying one entry selects on the architecture and never renders, which
    /// is what keeps a family the template detector does not recognise
    /// admissible. Gemma4 is such a family today.
    pub selecting_markers: &'static [&'static str],
    /// **How this family's flush reaches its fixed outcome**, per Spec section
    /// 4.4. Declared here rather than inferred from a version string, because
    /// a truncation that returns success while recurrent state stays is the
    /// silent failure the append-only discipline exists to prevent.
    pub flush: FlushMechanism,
    /// **Whether this family's engine can tap for residual readout**, per Spec
    /// section 5's capability list and section 7's admit judgment. Declared
    /// rather than probed, because an election judged at admit cannot wait for
    /// a forward to find out.
    ///
    /// **Every shipped family declares `false` today and that is the truthful
    /// value, not a placeholder.** Nothing implements [`crate::readout::Tap`],
    /// because neither backend exists, so a family advertising a tap it cannot
    /// perform would be admitted under an election nothing could honor, which
    /// is the expensive lie the admit judgment exists to prevent. Each flips in
    /// the act that stands its engine's tap up, and not before.
    pub taps_readout: bool,
    /// **Whether this family's tap holds a column to answer**, per
    /// `weaver-spu-Spec` section 7's diagnostic clause and charter section
    /// 13.7: the GGUF tap's one-column copy can continue instead of
    /// dropping, the native tap folds in place and holds none. Held to the
    /// tap flag's own bar - declared only where the answer has been shown
    /// on the engine that would serve it - so qwen2 declares it on the GGUF
    /// answer shown first and every other family declares `false` until its
    /// own act.
    pub taps_column: bool,
}

impl Declaration {
    /// **Whether this family's session state permits truncation to a
    /// position**, per Spec section 5's surface and section 4.4's mechanism.
    ///
    /// Derived from [`Declaration::flush`] rather than declared beside it,
    /// because 4.4 makes them one fact: truncation is permitted exactly where
    /// the flush is reached by truncating. It was a second declaration on the
    /// [`Family`] trait until 2026-08-17, which is one fact in two places with
    /// no authority named, and the two could disagree - every family said
    /// `true` there, including the two whose engines refuse to roll back.
    ///
    /// **It lives here and not on the trait because this is keyed per
    /// architecture.** A module serving several keys has one trait object and
    /// several rows, and the answer differs between them: the qwen2 module
    /// serves both a truncating qwen2 and a re-establishing qwen35.
    pub const fn permits_truncation(&self) -> bool {
        matches!(self.flush, FlushMechanism::TruncateToPosition)
    }

    /// Whether this backend shards across exactly this many devices.
    ///
    /// Membership rather than a bound. A wider set refuses against the
    /// declaration rather than against a hidden limit, so the day an N-way path
    /// lands the declaration changes and nothing else does.
    pub const fn shards_across(&self, width: u32) -> bool {
        let mut index = 0;
        while index < self.shard_widths.len() {
            if self.shard_widths[index] == width {
                return true;
            }
            index += 1;
        }
        false
    }
}

/// The compile-time table.
///
/// **Today the salvaged tensor-parallel path is a two-device implementation,**
/// `forward_tp2` with an all-reduce kernel written for a pair, so the declared
/// set is one or two. It is written as a set rather than as the maximum two so
/// that a three-device path arriving without a two-device path is expressible.
/// **The template strings are each family's own and are referenced here rather
/// than written here**, per the placement rule of Spec section 5. A template
/// spelled in this file would be family-specific material outside its module,
/// and once the family module renders through the same constant it would also
/// be one fact in two places with no authority named, which G5 files as a
/// defect rather than something to resolve by picking. The family module is the
/// authority and this table cites it.
pub const REGISTRY: &[Declaration] = &[
    Declaration {
        family: "llama",
        shard_widths: &[1, 2],
        template: llama::TEMPLATE,
        generation_opener: llama::GENERATION_OPENER,
        renderer: llama::renderer,
        selecting_markers: llama::RENDERED_MARKERS,
        flush: FlushMechanism::TruncateToPosition,
        taps_readout: false,
        taps_column: false,
    },
    Declaration {
        // **The llama architecture's second reading, and the entry that makes
        // the architecture contested.** SmolLM2 declares `general.architecture
        // = llama` and renders ChatML, so the entry above hands it a Llama 3
        // stop set it was never trained against and the load refuses. The
        // refusal is correct and the gap was the table, which had one row for
        // an architecture its artifacts read two ways.
        //
        // **Everything here is the ChatML module's**, cited for the reason
        // `nemotron_h_moe` cites it: the format is that module's to explain
        // and this row points at it. What distinguishes this row from that one
        // is the architecture it answers for, which is the key.
        family: "llama",
        shard_widths: &[1, 2],
        template: qwen2::TEMPLATE,
        generation_opener: qwen2::GENERATION_OPENER,
        renderer: qwen2::renderer,
        selecting_markers: qwen2::RENDERED_MARKERS,
        flush: FlushMechanism::TruncateToPosition,
        taps_readout: false,
        taps_column: false,
    },
    Declaration {
        // **The llama architecture's third reading.** Mistral Small 3.2
        // declares `general.architecture = llama` and renders `[INST]`, so
        // before this row the two-field key refused it - correctly, per the
        // 2026-08-17 sweep, where every model-needing test recorded the
        // refusal (#186). The format is the mistral3 module's and this row
        // cites it, the way the row above cites qwen2.
        //
        // The selecting set is [`mistral3::SELECTING_MARKERS`] rather than the
        // module's full rendered set, because a rendering never emits `<s>`:
        // the BOS is the tokenizer's. Measured against the artifact's own
        // template through the detector before this row was written.
        family: "llama",
        shard_widths: &[1, 2],
        template: mistral3::TEMPLATE,
        generation_opener: mistral3::GENERATION_OPENER,
        renderer: mistral3::renderer,
        selecting_markers: mistral3::SELECTING_MARKERS,
        flush: FlushMechanism::TruncateToPosition,
        taps_readout: false,
        taps_column: false,
    },
    Declaration {
        family: "qwen2",
        shard_widths: &[1, 2],
        template: qwen2::TEMPLATE,
        generation_opener: qwen2::GENERATION_OPENER,
        renderer: qwen2::renderer,
        selecting_markers: qwen2::RENDERED_MARKERS,
        flush: FlushMechanism::TruncateToPosition,
        // The native tap stands for this family, 2026-08-19: the fork's
        // forward_with_intermediates for qwen2 on the single device and the
        // pair's own per-layer fold. The GGUF side cannot tap - standing
        // that tap up is code this program has not written - and the judge
        // reads the container beside this flag, per readout::judge.
        taps_readout: true,
        // The GGUF tap's column answer, shown for this family first, per
        // Spec section 7's diagnostic clause.
        taps_column: true,
    },
    Declaration {
        // **Qwen3 declares its own architecture and renders the same ChatML
        // scaffolding**, so it cites the qwen2 module rather than growing a
        // second one that would hold the same two markers. Measured: the
        // marker vocabulary is identical and both promote to one token, and the
        // turn shape this template encodes is what both models' own templates
        // produce.
        //
        // Their full templates are not identical. Qwen3's is longer and adds
        // `<think>` reasoning blocks and an `enable_thinking` switch. That is
        // outbound, so it reaches the parse rather than the render: a reasoning
        // block arrives as ordinary assistant text today. Named here so the day
        // it needs separating is a change with a stated starting point rather
        // than a surprise in a trace.
        family: "qwen3",
        shard_widths: &[1, 2],
        template: qwen2::TEMPLATE,
        generation_opener: qwen2::GENERATION_OPENER,
        renderer: qwen2::renderer,
        selecting_markers: qwen2::RENDERED_MARKERS,
        flush: FlushMechanism::TruncateToPosition,
        // **Declared on a measurement, 2026-09-02**, per charter section
        // 13.7's bar and the rule that flipping this is a claim about the
        // family rather than a line in a table. The claim is that the GGUF
        // tap reads this architecture's residual correctly and changes no
        // token doing it, bought by `tests/readout_neutral.rs` against
        // Qwen3-8B-BF16 on a real device: two seeds, sixty-four tokens
        // each, byte-identical with the election on and off, 2,340 figures
        // folded over sixty-five forwards at thirty-six layers. The column
        // half is bought beside it by `tests/loaded.rs` against the same
        // artifact, one message per sampled position at thirty-six by four
        // thousand and ninety-six. **The sibling keys are not flipped by
        // this act**: `qwen3moe` and `qwen35` declare their own
        // architectures and each owes its own measurement.
        taps_readout: true,
        taps_column: true,
    },
    Declaration {
        // **Qwen3's sparse sibling declares its own architecture**, so it is
        // its own key citing the qwen2 module for the reason the dense one
        // does. Measured by the marker probe against a Qwen3-30B-A3B
        // tokenizer: the rendered set is qwen2's exactly, carrying not even
        // the vision markers the qwen35 artifacts do.
        family: "qwen3moe",
        shard_widths: &[1, 2],
        template: qwen2::TEMPLATE,
        generation_opener: qwen2::GENERATION_OPENER,
        renderer: qwen2::renderer,
        selecting_markers: qwen2::RENDERED_MARKERS,
        flush: FlushMechanism::TruncateToPosition,
        taps_readout: false,
        taps_column: false,
    },
    Declaration {
        // **Qwen3.5 declares its own architecture and renders the same ChatML
        // scaffolding**, so it cites the qwen2 module for the reason qwen3
        // does rather than growing a third holding the same two markers.
        // Measured by the marker probe of `tests/markers.rs` against a
        // Qwen3.6 tokenizer, which is what declares this architecture: the
        // rendered set promotes to one token each, and a lookalike that no
        // family declares does not, so the vocabulary agrees rather than the
        // tokenizer promoting everything.
        //
        // The artifacts also carry vision markers, `<|vision_start|>` and its
        // neighbours, which no text turn renders. They are named here as
        // present and unused rather than left for a later reader to wonder at.
        //
        // **The flush is by re-establishing, and this is the first entry where
        // it is.** Corrected 2026-08-17: it declared truncation, copied from
        // the qwen2 entry along with the template it legitimately shares.
        // Sharing a marker vocabulary says nothing about how state rolls back.
        //
        // `llm_arch_is_hybrid` in the pinned llama.cpp names `QWEN35` and
        // `QWEN35MOE`, so these artifacts carry recurrent layers beside their
        // attention. A recurrent state is a running summary rather than a
        // per-position cache, so it cannot be partially erased, and the engine
        // says so: measured on a Qwen3.6 artifact, `seq_rm` answered `false`
        // while the seam reported the turn flushed.
        family: "qwen35",
        shard_widths: &[1, 2],
        template: qwen2::TEMPLATE,
        generation_opener: qwen2::GENERATION_OPENER,
        renderer: qwen2::renderer,
        selecting_markers: qwen2::RENDERED_MARKERS,
        flush: FlushMechanism::ReestablishAndReprefill,
        taps_readout: false,
        taps_column: false,
    },
    Declaration {
        // The sparse sibling declares its own architecture again, so it is its
        // own key and its own probe. Two keys citing one module is a claim
        // about their markers agreeing, and this one is measured rather than
        // inherited from the dense entry above.
        // Its sparse sibling is hybrid for the same reason and by the same
        // list, and it is the artifact the measurement above was taken on.
        family: "qwen35moe",
        shard_widths: &[1, 2],
        template: qwen2::TEMPLATE,
        generation_opener: qwen2::GENERATION_OPENER,
        renderer: qwen2::renderer,
        selecting_markers: qwen2::RENDERED_MARKERS,
        flush: FlushMechanism::ReestablishAndReprefill,
        // **Declared on a measurement, 2026-08-23**, per charter section
        // 13.7's bar and the Spec's rule that flipping this is a claim about
        // the family rather than a line in a table. The claim is that the
        // GGUF tap reads this architecture's residual correctly and changes
        // no token doing it, and it is bought by
        // `tests/readout_neutral.rs` against the deployed artifact on a real
        // device. This is the architecture the workshop serves, so the
        // election it grants is one an operator can actually make.
        taps_readout: true,
        taps_column: false,
    },
    Declaration {
        // **The first entry that had to grow a module rather than cite one.**
        // Every qwen key above renders qwen2's scaffolding under its own
        // architecture, so the entry was the whole act. This family renames a
        // role and opens its prefix with a token its turns do not repeat, and
        // neither is a string a table row can hold.
        //
        // Measured by the marker probe of `tests/markers.rs` against
        // `gemma-4-26B-A4B-it-qat-UD-Q4_K_XL.gguf`, whose header declares this
        // architecture: all five rendered markers promote to exactly one token,
        // and the lookalike control does not, so the vocabulary agrees rather
        // than the tokenizer promoting everything. Two of the five, the channel
        // pair, are `USER_DEFINED` rather than `CONTROL` in that artifact's
        // token table, which is why reading the template was not enough.
        //
        // The flush is by truncation for the reason every entry above declares
        // it: attention KV rolls back by position. The interleaved sliding
        // window this family's attention uses is a window over positions and
        // does not change that. It is declared rather than inferred from the
        // architecture string, per Spec section 4.4.
        family: "gemma4",
        shard_widths: &[1, 2],
        template: gemma4::TEMPLATE,
        generation_opener: gemma4::GENERATION_OPENER,
        renderer: gemma4::renderer,
        selecting_markers: gemma4::RENDERED_MARKERS,
        flush: FlushMechanism::TruncateToPosition,
        taps_readout: false,
        taps_column: false,
    },
    Declaration {
        // **The same module as the qwen keys, and a different flush.** Its
        // template is `<|im_start|>role\n ... <|im_end|>\n`, qwen2's
        // scaffolding exactly, so it cites that module for the reason qwen3
        // does. Measured by the marker probe against a Nemotron 3 Nano 30B A3B
        // artifact: the rendered set is qwen2's and both markers promote.
        //
        // **What it does not share is how state rolls back.**
        // `llm_arch_is_hybrid` names `NEMOTRON_H_MOE`, so this entry declares
        // `ReestablishAndReprefill` beside four qwen keys citing the same
        // module, two of which truncate and two of which do not. That is the
        // whole reason the flush is declared per architecture here rather than
        // answered by the shared renderer: one module, one trait object, and
        // three different answers across the rows it serves.
        //
        // The `<think>` pair its model emits is outbound, reaching the parse
        // rather than the render, on the same footing as qwen3's and named at
        // that entry.
        family: "nemotron_h_moe",
        shard_widths: &[1, 2],
        template: qwen2::TEMPLATE,
        generation_opener: qwen2::GENERATION_OPENER,
        renderer: qwen2::renderer,
        selecting_markers: qwen2::RENDERED_MARKERS,
        flush: FlushMechanism::ReestablishAndReprefill,
        taps_readout: false,
        taps_column: false,
    },
    Declaration {
        // **The first family that names no role**, wrapping the user's text in
        // `[INST]` and `[/INST]` and leaving the model's bare, so the shape
        // carries the speaker and there is nothing for a placeholder to fill.
        // Its generation opener is empty because `[/INST]` is the assistant's
        // turn already opened. Both are the module's to explain.
        //
        // Measured by the marker probe against
        // `Devstral-Small-2-24B-Instruct-2512-Q4_K_M.gguf`: all four rendered
        // markers promote to one token, at ids 1, 2, 3 and 4, and the lookalike
        // control does not.
        //
        // **Most Mistral artifacts do not declare this architecture.**
        // Mistral-Small 3.1, Mistral-Small 3.2 and Magistral-Small report
        // `llama` and would resolve to that entry's llama-3 header markers,
        // which their tokenizers do not promote. That is #88's open case and
        // this entry does not close it: what this entry serves is the artifacts
        // whose header says `mistral3`.
        //
        // The flush is by truncation: this family is absent from
        // `llm_arch_is_hybrid` and from `llm_arch_is_recurrent`, so its
        // attention KV rolls back by position, and `tests/markers.rs` checks
        // that declaration against the artifact rather than trusting this
        // comment.
        family: "mistral3",
        shard_widths: &[1, 2],
        template: mistral3::TEMPLATE,
        generation_opener: mistral3::GENERATION_OPENER,
        renderer: mistral3::renderer,
        // [`mistral3::SELECTING_MARKERS`], not the full rendered set: a
        // selecting set carrying `<s>` can never match a rendering, and a
        // value that is only read when the architecture is contested must
        // still be one that can be read.
        selecting_markers: mistral3::SELECTING_MARKERS,
        flush: FlushMechanism::TruncateToPosition,
        taps_readout: false,
        taps_column: false,
    },
    Declaration {
        // **The second contested architecture, and the first where a vendor's
        // own current line is what contests it.** Three first-party Microsoft
        // artifacts declare `phi3`: the minis render role tags and Phi-4 14B
        // renders ChatML with a separator token. The marker sets are disjoint
        // to the point that the mini's vocabulary carries no `<|im_start|>`
        // at all, so the two rows cannot be ambiguous under any rendering.
        //
        // Measured by the marker probe against
        // `microsoft_Phi-4-mini-instruct-Q4_K_M.gguf`: the three tag markers
        // promote to one token each, ids 200021, 200019, 200020, and the
        // lookalike control does not. The flush is by truncation, `phi3`
        // absent from both of the engine's cannot-roll-back lists, and the
        // probe's cross-check reads that against the artifact rather than
        // trusting this comment.
        family: "phi3",
        shard_widths: &[1, 2],
        template: phi::TAG_TEMPLATE,
        generation_opener: phi::TAG_GENERATION_OPENER,
        renderer: phi::tag_renderer,
        selecting_markers: phi::TAG_RENDERED_MARKERS,
        flush: FlushMechanism::TruncateToPosition,
        taps_readout: false,
        taps_column: false,
    },
    Declaration {
        // The separator row of the pair above, serving Phi-4 14B artifacts.
        // **Not a qwen2 citation on purpose**: `<|im_sep|>` stands where
        // qwen2's ChatML puts a newline and no newline follows the close, so
        // the format is phi's own and lives in phi's module.
        family: "phi3",
        shard_widths: &[1, 2],
        template: phi::SEP_TEMPLATE,
        generation_opener: phi::SEP_GENERATION_OPENER,
        renderer: phi::sep_renderer,
        selecting_markers: phi::SEP_RENDERED_MARKERS,
        flush: FlushMechanism::TruncateToPosition,
        taps_readout: false,
        taps_column: false,
    },
    Declaration {
        // The key is what llama.cpp writes into `general.architecture`, which
        // is hyphenated. A key spelled any other way is a family no artifact
        // header ever selects, unreachable rather than wrong-looking.
        family: "gpt-oss",
        shard_widths: &[1, 2],
        template: gpt_oss::TEMPLATE,
        generation_opener: gpt_oss::GENERATION_OPENER,
        renderer: gpt_oss::renderer,
        selecting_markers: gpt_oss::RENDERED_MARKERS,
        flush: FlushMechanism::TruncateToPosition,
        taps_readout: false,
        taps_column: false,
    },
    Declaration {
        // **ChatML turns under its own module, every fact its own copy.** IBM
        // adopted ChatML for this lineage by choice, and the pinned template
        // opens the model's turn with an empty thought. Model configurations
        // stay segregated by family (the operator's ruling of 2026-11-08), so
        // the template, the markers, the opener and the renderer cited here
        // are the granite module's and no other family's change moves them.
        //
        // Measured on Granite 4.2 30B, 2026-11-08: its header declares this
        // architecture, its template re-renders the R1 held-out prompts with
        // this opener, and its `<think>` pair is `USER_DEFINED` and promotes
        // to one token each. The marker probe of `tests/markers.rs` reads the
        // set against the artifact.
        //
        // The flush is by truncation: `granite` is a dense attention
        // architecture, absent from `llm_arch_is_hybrid` and from
        // `llm_arch_is_recurrent`, and the probe's cross-check reads that
        // against the artifact.
        family: "granite",
        shard_widths: &[1, 2],
        template: granite::TEMPLATE,
        generation_opener: granite::GENERATION_OPENER,
        renderer: granite::renderer,
        selecting_markers: granite::SELECTING_MARKERS,
        flush: FlushMechanism::TruncateToPosition,
        taps_readout: false,
        taps_column: false,
    },
];

/// Render one message through a family's template, in a single pass.
///
/// **The shared kernel again, and it holds no marker.** The two placeholders
/// are the template's own vocabulary rather than any family's. A single pass is
/// what keeps a message whose text contains `{role}` from being substituted
/// into: successive `replace` calls would rewrite the output of the one before.
///
/// The template and the role are the renderer's own text, and the message
/// keeps the spans it arrives with.
pub fn render_template(template: &str, role: &str, message: &Rendered) -> Rendered {
    let mut rendered = Rendered::default();
    let mut rest = template;
    while let Some(at) = rest.find('{') {
        rendered.push_own(&rest[..at]);
        let tail = &rest[at..];
        if let Some(stripped) = tail.strip_prefix("{role}") {
            rendered.push_own(role);
            rest = stripped;
        } else if let Some(stripped) = tail.strip_prefix("{message}") {
            rendered.append(message);
            rest = stripped;
        } else {
            // Not a placeholder. Emit the brace and continue past it, so a
            // template carrying a literal brace renders unharmed.
            rendered.push_own("{");
            rest = &tail[1..];
        }
    }
    rendered.push_own(rest);
    rendered
}

/// Why a family lookup or a width judgment refused.
///
/// This is the crate's own vocabulary rather than the floor's, because the
/// floor's refusal set carries no case that names a family, and **what the
/// no-silent-substitution test reads is the family the refusal names.** A
/// refusal arriving on some other ground does not satisfy it, so the name has to
/// survive to the place the test reads.
#[derive(Debug, Clone, PartialEq)]
pub enum FamilyRefusal {
    /// The artifact header names a family this binary does not carry. The name
    /// travels with the refusal rather than being flattened to a generic
    /// unreadable, which is what makes the substitution visible.
    UnknownFamily(FamilyName),
    /// **More than one entry declares this architecture, and the caller asked
    /// with the architecture alone.** Answering by position would make the
    /// table's order the selector, so this is a refusal rather than a first
    /// match. The caller holding the artifact's template reaches [`select`].
    ArchitectureContested(FamilyName),
    /// The architecture is contested and the artifact declares no chat
    /// template, so the fact that would choose between the entries is absent.
    TemplateAbsent(FamilyName),
    /// The architecture is contested and the template detector did not
    /// recognise this artifact's template, so no marker set was derived.
    TemplateUnrecognised(FamilyName),
    /// The artifact rendered, and its markers match no entry sharing its
    /// architecture. The refusal names the architecture it declared, per Spec
    /// section 5, rather than reporting the family as uncarried.
    MarkersMatchNoEntry(FamilyName),
    /// **The artifact's markers match more than one entry.** The compile-time
    /// uniqueness pin should make this unreachable, and it is carried because
    /// a table this crate cannot read unambiguously is one it must not read by
    /// position. Belt and braces, per Spec section 5: order decides nothing at
    /// either.
    MarkersAmbiguous(FamilyName),
    /// **The registry carries this family and the named backend does not serve
    /// it.** Distinct from [`FamilyRefusal::UnknownFamily`], which says the
    /// binary carries no such family at all: a reader told that about a family
    /// the registry does serve goes looking for a row that is present. The
    /// backend travels with the name because which of the two peers was asked
    /// is the whole of the fact.
    BackendDoesNotServe {
        family: FamilyName,
        backend: &'static str,
    },
    /// The family is carried, but it does not shard across the requested width.
    WidthNotDeclared {
        family: FamilyName,
        requested: u32,
        declared: &'static [u32],
    },
}

impl From<FamilyRefusal> for LifecycleRefusal {
    /// What crosses the seam. The floor's set is closed at `weaver-types` and
    /// carries no family-naming case, so the name is lost at the boundary and
    /// kept on this side of it. Both cases are admission judgments about a
    /// device set or an artifact this binary cannot serve.
    fn from(refusal: FamilyRefusal) -> Self {
        match refusal {
            FamilyRefusal::UnknownFamily(_)
            // **Every unresolved selection crosses as unreadable**, which is
            // what the floor's closed set carries for an artifact this binary
            // cannot serve. The distinctions above are this crate's to act on
            // and the operator's to read in the refusal, and none of them is a
            // device condition, so none maps to `DeviceCannotAdmit`.
            | FamilyRefusal::ArchitectureContested(_)
            | FamilyRefusal::TemplateAbsent(_)
            | FamilyRefusal::TemplateUnrecognised(_)
            | FamilyRefusal::MarkersMatchNoEntry(_)
            | FamilyRefusal::MarkersAmbiguous(_)
            // A family one peer serves and the other does not is a fact about
            // the artifact and the backend it was handed to, and no more a
            // device condition than the rest.
            | FamilyRefusal::BackendDoesNotServe { .. } => LifecycleRefusal::ArtifactUnreadable,
            FamilyRefusal::WidthNotDeclared { .. } => LifecycleRefusal::DeviceCannotAdmit,
        }
    }
}

/// Byte equality for two string constants, in a const context.
const fn same_text(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    if left.len() != right.len() {
        return false;
    }
    let mut index = 0;
    while index < left.len() {
        if left[index] != right[index] {
            return false;
        }
        index += 1;
    }
    true
}

/// Whether a byte is a separator the family key does not read.
///
/// **The rule of the key lives here and in [`key_byte_folded`], once.** The two
/// containers do not spell one architecture alike: GGUF writes `qwen35moe` and
/// `gpt-oss` where a safetensors `config.json` writes `qwen3_5_moe` and
/// `gpt_oss`, so the separators are what the spellings differ by and the key
/// drops them, per Spec section 5.
const fn key_byte_ignored(byte: u8) -> bool {
    matches!(byte, b'_' | b'-' | b'.')
}

/// A byte folded to the family key's case. ASCII letters fold to lower case
/// and every other byte stands as written.
const fn key_byte_folded(byte: u8) -> u8 {
    byte.to_ascii_lowercase()
}

/// The next byte of `text` from `at` that the key reads, folded, with the
/// index after it. `None` once the text is spent.
const fn next_key_byte(text: &[u8], mut at: usize) -> Option<(u8, usize)> {
    while at < text.len() {
        let byte = text[at];
        at += 1;
        if !key_byte_ignored(byte) {
            return Some((key_byte_folded(byte), at));
        }
    }
    None
}

/// **Whether two spellings name one family key**, in a const context, per Spec
/// section 5.
///
/// Both sides pass through the same fold before they meet, so the registry's
/// spelling stays whatever container it was measured against and the artifact's
/// spelling stays whatever its header declared. What is compared is the key and
/// what is refused by is the spelling: a miss names the string the header
/// carried, not the fold of it.
pub const fn same_key(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    let (mut at_left, mut at_right) = (0, 0);
    loop {
        match (next_key_byte(left, at_left), next_key_byte(right, at_right)) {
            (None, None) => return true,
            (Some((l, next_left)), Some((r, next_right))) => {
                if l != r {
                    return false;
                }
                at_left = next_left;
                at_right = next_right;
            }
            _ => return false,
        }
    }
}

/// The family key a spelling folds to, as a string, by the same walk
/// [`same_key`] compares by.
///
/// Read by the tests and by nothing on the admission path, which compares
/// without allocating. `same_key(a, b)` and `normalised_key(a) ==
/// normalised_key(b)` are one rule reached two ways, and the test module holds
/// them to that.
pub fn normalised_key(spelled: &str) -> String {
    let bytes = spelled.as_bytes();
    let mut folded = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some((byte, next)) = next_key_byte(bytes, at) {
        folded.push(byte);
        at = next;
    }
    // The fold drops and lowercases ASCII bytes only, and a multi-byte
    // sequence has no ASCII byte in it, so what remains is the UTF-8 that
    // arrived minus some ASCII.
    String::from_utf8(folded).expect("dropping and folding ASCII bytes preserves UTF-8")
}

/// Whether every marker in `inner` appears in `outer`.
const fn contained_in(inner: &[&str], outer: &[&str]) -> bool {
    let mut i = 0;
    while i < inner.len() {
        let mut found = false;
        let mut j = 0;
        while j < outer.len() {
            if same_text(inner[i], outer[j]) {
                found = true;
            }
            j += 1;
        }
        if !found {
            return false;
        }
        i += 1;
    }
    true
}

/// **Whether the table can be read unambiguously**, which is the compile-time
/// property Spec section 5 requires of it.
///
/// **The pin is subset-freedom rather than inequality, and the difference is
/// what makes the guarantee true.** Selection matches an entry when every one
/// of its markers appears in what the artifact rendered, so two entries whose
/// sets merely differ can still both match: where one set is contained in the
/// other, an artifact rendering the larger satisfies both. Pinning inequality
/// alone would leave ambiguity reachable while reading as though it were
/// closed, and section 5 says the compile-time check is what makes ambiguity
/// unreachable. Equal sets are contained in each other, so this subsumes the
/// uniqueness the section names rather than replacing it.
///
/// Marker sets are compared only within one architecture, because entries that
/// declare different architectures never compete. Sharing is judged by
/// [`same_key`] rather than by spelling, so that the pin reads the table the
/// way selection reads it.
const fn table_reads_unambiguously() -> bool {
    let mut i = 0;
    while i < REGISTRY.len() {
        let mut j = i + 1;
        while j < REGISTRY.len() {
            if same_key(REGISTRY[i].family, REGISTRY[j].family)
                && (contained_in(REGISTRY[i].selecting_markers, REGISTRY[j].selecting_markers)
                    || contained_in(REGISTRY[j].selecting_markers, REGISTRY[i].selecting_markers))
            {
                return false;
            }
            j += 1;
        }
        i += 1;
    }
    true
}

const _: () = assert!(
    table_reads_unambiguously(),
    "two registry entries share an architecture and neither marker set \
     distinguishes them, so the table's order would be the selector"
);

/// **Whether no two spellings in the table fold to one key**, which Spec
/// section 5 requires of it beside the marker-set uniqueness above.
///
/// Two entries spelled alike are one contested architecture and are allowed,
/// `llama` and `phi3` being the standing cases. Two entries spelled differently
/// that fold to one key would be one architecture the table admits under two
/// names, one per container, with nothing saying which row a given artifact
/// reaches, so the build refuses the table rather than admission reading it.
const fn spellings_do_not_collapse() -> bool {
    let mut i = 0;
    while i < REGISTRY.len() {
        let mut j = i + 1;
        while j < REGISTRY.len() {
            if same_key(REGISTRY[i].family, REGISTRY[j].family)
                && !same_text(REGISTRY[i].family, REGISTRY[j].family)
            {
                return false;
            }
            j += 1;
        }
        i += 1;
    }
    true
}

const _: () = assert!(
    spellings_do_not_collapse(),
    "two registry entries spelled differently fold to one family key, so the \
     table carries one architecture under two names"
);

/// The conversation every contested artifact is asked to render.
///
/// **Frozen here rather than built where it is called**, per Spec section 5. A
/// derivation whose input varies by call site compares two artifacts against
/// two different questions, and the comparison is only meaningful where every
/// artifact answered the same one. The contents carry no meaning: what is read
/// is the scaffolding the template puts around them, so the bodies are single
/// characters and the roles are the three the canonical shape names.
///
/// Read only by the detector arm below, so a build carrying no engine has no
/// reader for it. The allow says that rather than widening the build's surface
/// to quiet a lint, which is the form [`crate::residency`] already uses for the
/// flush mechanism.
#[cfg_attr(not(feature = "gguf"), allow(dead_code))]
const PROBE_CONVERSATION: &[(&str, &str)] = &[("system", "s"), ("user", "u"), ("assistant", "a")];

/// Render the probe through the template detector and return what it emits.
///
/// **This is a detector rather than an evaluator**, per Spec section 5: it
/// matches the template text against a table of families it carries and emits
/// its own rendering of the one it settles on. It is not a jinja parser and
/// upstream says so. It takes no model handle, so this reaches no weights.
#[cfg(feature = "gguf")]
fn render_probe(template: &str) -> Option<String> {
    use std::ffi::CString;
    let template = CString::new(template).ok()?;
    let held: Vec<(CString, CString)> = PROBE_CONVERSATION
        .iter()
        .map(|(role, body)| (CString::new(*role).unwrap(), CString::new(*body).unwrap()))
        .collect();
    let chat: Vec<llama_cpp_sys_2::llama_chat_message> = held
        .iter()
        .map(|(role, body)| llama_cpp_sys_2::llama_chat_message {
            role: role.as_ptr(),
            content: body.as_ptr(),
        })
        .collect();
    // The rendering is the probe's scaffolding around six bytes of body, so a
    // fixed buffer is sufficient and a refusal is what an overrun becomes.
    let mut buffer = vec![0u8; 8192];
    // SAFETY: the template and the messages outlive the call, `chat` describes
    // its own length, and the buffer's length is passed as written.
    let written = unsafe {
        llama_cpp_sys_2::llama_chat_apply_template(
            template.as_ptr(),
            chat.as_ptr(),
            chat.len(),
            true,
            buffer.as_mut_ptr().cast::<std::os::raw::c_char>(),
            buffer.len() as i32,
        )
    };
    let written = usize::try_from(written).ok()?;
    if written > buffer.len() {
        return None;
    }
    buffer.truncate(written);
    String::from_utf8(buffer).ok()
}

/// **A build carrying no GGUF backend carries no detector**, so a contested
/// architecture has no derivation available and refuses rather than picking.
/// Such a build serves no GGUF artifact at all, so nothing that could reach
/// this is admissible for other reasons first.
#[cfg(not(feature = "gguf"))]
fn render_probe(_template: &str) -> Option<String> {
    None
}

/// Look a family up in the compile-time table.
///
/// **No silent substitution.** A miss is a refusal naming the family, never a
/// nearest match and never a default declaration.
///
/// **A contested architecture refuses here rather than answering by position.**
/// Where more than one entry declares the name, this function cannot choose
/// between them and returning the first would make the table's order the
/// selector. [`select`] is the door that can choose, because it holds the
/// artifact's template as well as its architecture.
///
/// **The name is matched by key rather than by spelling**, per Spec section 5:
/// [`same_key`] folds the entry's spelling and the header's alike, so a
/// safetensors `qwen3_5_moe` finds the row spelled `qwen35moe`. The refusal
/// still carries the spelling the header declared.
pub fn lookup(name: &FamilyName) -> Result<&'static Declaration, FamilyRefusal> {
    let mut found = None;
    for declaration in REGISTRY {
        if same_key(declaration.family, &name.0) {
            if found.is_some() {
                return Err(FamilyRefusal::ArchitectureContested(name.clone()));
            }
            found = Some(declaration);
        }
    }
    found.ok_or_else(|| FamilyRefusal::UnknownFamily(name.clone()))
}

/// Select the entry this artifact belongs to, from its architecture and, where
/// the architecture is contested, the marker set it renders.
///
/// **Where one architecture carries one entry the key is unchanged and nothing
/// is rendered**, per Spec section 5. That is every family this binary carried
/// before the act that added this function, and it is what keeps a family the
/// detector does not recognise admissible: gemma4's template returns an error
/// rather than a rendering, so an unconditional render would refuse a family
/// the registry serves.
///
/// **Where it is contested the artifact's own rendering decides**, and a
/// derivation that produces no set refuses rather than falling back to the
/// architecture, because falling back is the silent substitution this reached
/// for the template to prevent.
///
/// **The candidates are gathered by key rather than by spelling**, per Spec
/// section 5, so the two containers' spellings of one architecture reach one
/// set of rows. What the fold bridges is a spelling and nothing more: a
/// safetensors `mistral` is not the registry's `mistral3` under any fold, and a
/// family the registry spells differently from a container is a row owed
/// rather than a wider fold.
pub fn select(
    name: &FamilyName,
    chat_template: Option<&str>,
) -> Result<&'static Declaration, FamilyRefusal> {
    let candidates: Vec<&'static Declaration> = REGISTRY
        .iter()
        .filter(|declaration| same_key(declaration.family, &name.0))
        .collect();
    match candidates.as_slice() {
        [] => return Err(FamilyRefusal::UnknownFamily(name.clone())),
        [only] => return Ok(only),
        _ => {}
    }

    let Some(template) = chat_template else {
        return Err(FamilyRefusal::TemplateAbsent(name.clone()));
    };
    let Some(rendered) = render_probe(template) else {
        return Err(FamilyRefusal::TemplateUnrecognised(name.clone()));
    };

    let mut matched = candidates.iter().filter(|declaration| {
        declaration
            .selecting_markers
            .iter()
            .all(|marker| rendered.contains(marker))
    });
    match (matched.next(), matched.next()) {
        (Some(one), None) => Ok(one),
        (Some(_), Some(_)) => Err(FamilyRefusal::MarkersAmbiguous(name.clone())),
        (None, _) => Err(FamilyRefusal::MarkersMatchNoEntry(name.clone())),
    }
}

/// Judge a requested shard width against what the selected entry declares.
///
/// The width condition reads nothing, which is why Spec section 3 judges it
/// before the room and reach conditions that each cost a driver query.
///
/// **It takes the entry rather than the architecture, because an architecture
/// is not always enough to find one.** Where two entries share an
/// architecture, resolving it needs the artifact's template, and the caller
/// has already done that: admit selects once and judges width against what it
/// selected, so the width answer and everything after it read one declaration
/// rather than two resolutions that could disagree.
pub fn judge_width(declaration: &Declaration, requested: u32) -> Result<(), FamilyRefusal> {
    if declaration.shards_across(requested) {
        return Ok(());
    }
    Err(FamilyRefusal::WidthNotDeclared {
        family: FamilyName(declaration.family.to_string()),
        requested,
        declared: declaration.shard_widths,
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod generation_tests;
