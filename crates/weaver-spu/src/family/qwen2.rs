//! The qwen2 family, per `weaver-spu-Spec` section 5.
//!
//! Everything qwen2 defines sits here: its ChatML markers, the rendering that
//! uses them, the parse of its own emissions, and its stop conditions. The
//! scanning beneath is [`super::scan`], shared with every other family and
//! holding no marker of its own.

use weaver_types::ToolName;

use super::{
    Declaration, Family, FamilyName, Markers, Message, Parsed, RenderRefusal, Rendered, lookup,
};

/// The ChatML turn markers. Written here and nowhere else in the crate.
pub const TURN_OPEN: &str = "<|im_start|>";
pub const TURN_CLOSE: &str = "<|im_end|>";

/// What opens and closes a call in this family's emissions.
pub const CALL_OPEN: &str = "<tool_call>";
pub const CALL_CLOSE: &str = "</tool_call>";

/// What wraps a tool's answer on its way back into the prompt, the family
/// template's own vocabulary for the other half of the bracket.
pub const RESPONSE_OPEN: &str = "<tool_response>";
pub const RESPONSE_CLOSE: &str = "</tool_response>";

/// **The markers this family's renderer emits into a prompt**, which is what
/// the inbound marker-promotion test of Spec section 10 tokenizes. The set is
/// the template's, because the template is what the renderer writes.
pub const RENDERED_MARKERS: &[&str] = &[TURN_OPEN, TURN_CLOSE];

/// The markers this family's **model** emits and this module's parser reads.
///
/// Outbound, so promotion does not bind them the way it binds
/// [`RENDERED_MARKERS`]: nothing here is tokenized by this crate, it is matched
/// as text against an emission. Both happen to promote under Qwen2.5's
/// tokenizer, which is a fact rather than a requirement this act asserts.
pub const PARSED_MARKERS: &[&str] = &[CALL_OPEN, CALL_CLOSE];

/// This family's template, the one authority for it. The registry cites this
/// constant and [`Family::render_delta`] renders through it, so the shape is
/// stated once.
pub const TEMPLATE: &str = "<|im_start|>{role}\n{message}<|im_end|>\n";

/// **What the delta's rendering closes with: the assistant's turn, opened and
/// left unfinished.** The generation continues from here, so the model
/// completes its own turn rather than electing a speaker, and the terminator
/// the engine makes resident after the stream is exactly this turn's close. A
/// rendering that ends at the user's `<|im_end|>` instead leaves the model
/// choosing who speaks next, which is how a completion opens with `user`. The
/// string restates [`TURN_OPEN`] because a const cannot concatenate one - the
/// marker-promotion test binds the marker itself, and this opener renders it
/// with the fixed role.
pub const GENERATION_OPENER: &str = "<|im_start|>assistant\n";

/// **The opener with thinking off**: the assistant's turn and an empty thought,
/// as Qwen 3's own form writes it for `enable_thinking=false` (#1068).
pub const EMPTY_THOUGHT_OPENER: &str = "<|im_start|>assistant\n<think>\n\n</think>\n\n";

/// **The forms this module opens with an empty thought**, by the sum of their
/// text: Qwen 3's four. A model of them thinks aloud unless its turn opens so,
/// and its form drops an earlier thought that the live cache keeps.
///
/// By the form and not by the kind, because `qwen3moe` has a form with thoughts
/// and one without, Qwen3-Coder's, whose turn opens bare.
pub const EMPTY_THOUGHT_FORMS: &[&str] = &[
    "57f1fd00f0013a2be96aa79b857391f27e23df5b5f847072b524c897e24d0361",
    "5da44855ab7e0641774d5ed0ff0b4f89671d01df7d316e54d06557a962211cb4",
    "87a2728cb8dc9fe424d624542f6060ec05a1d285ebbec578bb078900e33396b5",
    "a55ee1b1660128b7098723e0abcd92caa0788061051c62d51cbe87d9cf1974d8",
];

const STOP: &[&str] = &[TURN_CLOSE];

/// This family's renderer, cited by every registry entry it serves.
pub fn renderer() -> &'static dyn Family {
    &Qwen2
}

pub struct Qwen2;

impl Qwen2 {
    fn markers() -> Markers {
        Markers {
            family: "qwen2",
            call_open: CALL_OPEN,
            call_close: Some(CALL_CLOSE),
        }
    }

    /// Recover a call's name from a qwen2 fragment.
    ///
    /// The family emits a JSON object carrying `name`. A fragment that is not
    /// that, or that is an object with no usable `name`, is unrecoverable, and
    /// the caller turns that into a reported fact rather than into text.
    fn recover(fragment: &str) -> Result<(ToolName, String), String> {
        let value: serde_json::Value =
            serde_json::from_str(fragment.trim()).map_err(|e| format!("not JSON: {e}"))?;
        let name = value
            .get("name")
            .ok_or("no `name` member")?
            .as_str()
            .ok_or("`name` is not a string")?;
        if name.is_empty() {
            return Err("`name` is empty".to_string());
        }
        let arguments = value
            .get("arguments")
            .map(|a| a.to_string())
            .unwrap_or_else(|| "{}".to_string());
        Ok((ToolName(name.to_string()), arguments))
    }
}

impl Family for Qwen2 {
    fn render_identity(&self, messages: &[Message]) -> Result<String, RenderRefusal> {
        super::render_each(self, messages).map(Rendered::into_text)
    }

    /// **The wire role is the canonical one here**, so this family calls the
    /// shared name kernel rather than holding a map of its own - with the
    /// tool bracket's two exceptions, which are this family's template
    /// speaking: a tool result renders as a `user` turn wrapping its content
    /// in `<tool_response>` tags, and an assistant's recovered calls render
    /// back inside `<tool_call>` tags, both the forms the family's tuning
    /// expects and [`parse`](Family::parse) recovers.
    fn render_delta(&self, message: &Message) -> Result<Rendered, RenderRefusal> {
        if message.role == super::Role::ToolResult {
            let mut content = Rendered::default();
            for block in &message.content {
                let weaver_traits::ContentBlock::ToolResult(result) = block else {
                    return Err(RenderRefusal::MalformedForFamily);
                };
                if !content.text().is_empty() {
                    content.push_own("\n");
                }
                content.push_own(RESPONSE_OPEN);
                content.push_own("\n");
                content.push_outside(&result.content);
                content.push_own("\n");
                content.push_own(RESPONSE_CLOSE);
            }
            return Ok(super::render_template(TEMPLATE, "user", &content));
        }
        let assistant = message.role == super::Role::Assistant;
        let mut body = Rendered::default();
        for block in &message.content {
            match block {
                // The assistant's text is the model's own emission, and every
                // other turn's is from outside it.
                weaver_traits::ContentBlock::Text { text } if assistant => body.push_own(text),
                weaver_traits::ContentBlock::Text { text } => body.push_outside(text),
                weaver_traits::ContentBlock::ToolCall(call) => {
                    // A call is the assistant's speech and no other role's:
                    // one in a user turn is a shape no party authors,
                    // refused rather than rendered.
                    if !assistant {
                        return Err(RenderRefusal::MalformedForFamily);
                    }
                    if !body.text().is_empty() {
                        body.push_own("\n");
                    }
                    body.push_own(CALL_OPEN);
                    body.push_own("\n");
                    // The arguments are JSON text as the parse recovered
                    // them, and the family form carries them as an object:
                    // embedding the string as a string would add a quoting
                    // layer the model never spoke and the recover cannot
                    // round-trip. A fragment that is not JSON rides as the
                    // string it is rather than being repaired.
                    let arguments = serde_json::from_str::<serde_json::Value>(&call.arguments)
                        .unwrap_or_else(|_| serde_json::Value::String(call.arguments.clone()));
                    // The model wrote the arguments' strings and the name as
                    // characters, so a marker spelled in one stays text, per
                    // Spec section 5. The wrapper around them is the form's.
                    body.push_own("{\"arguments\":");
                    body.push_json(&arguments);
                    body.push_own(",\"name\":");
                    body.push_json_string(&call.name);
                    body.push_own("}");
                    body.push_own("\n");
                    body.push_own(CALL_CLOSE);
                }
                // An unrecovered call renders back as written, per Spec
                // section 5: the fragment's bytes unchanged, in the
                // assistant's turn alone.
                weaver_traits::ContentBlock::UnrecoveredCall { fragment } if assistant => {
                    body.push_own(fragment)
                }
                // A tool result inside any other role, or a block this
                // family has not learned, refuses rather than guesses.
                _ => return Err(RenderRefusal::MalformedForFamily),
            }
        }
        Ok(super::render_template(
            TEMPLATE,
            super::common_role_name(&message.role)?,
            &body,
        ))
    }

    fn parse(&self, emission: &str, ended_by: Option<&str>) -> Parsed {
        super::scan(emission, ended_by, Self::markers(), Self::recover)
    }

    fn stop_conditions(&self) -> &'static [&'static str] {
        STOP
    }

    fn declaration(&self) -> &'static Declaration {
        lookup(&FamilyName("qwen2".into())).expect("the registry carries qwen2")
    }
}

#[cfg(test)]
mod system_role_tests;
