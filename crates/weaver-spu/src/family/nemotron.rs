//! The Nemotron 3 Nano family, per `weaver-spu-Spec` sections 5 and 5.2.
//!
//! **Its form writes ChatML turns, an empty thought in front of every earlier
//! answer, and a call as function and parameter tags.** Every fact the module
//! renders with is its own copy, the parse of a call included, because model
//! configurations stay segregated by family (the operator's ruling of
//! 2026-11-08). With thinking off the form writes today what Granite 4.2's
//! writes, and either may change without the other.
//!
//! **The model's turn opens with thinking off**, `<think></think>`, which is
//! what the form writes for `enable_thinking=false`. The form's default opens
//! `<think>\n` instead, and then drops each thought from the talk once the user
//! speaks again. The live cache keeps what it drew, so under that opener the
//! second turn would stand on characters the form never writes. With the empty
//! thought the two agree at every turn. No member of the declaration chooses
//! between them (Spec section 5.2).
//!
//! **An assistant turn carries the empty thought the opener gave it**, whatever
//! its text holds, and none is trimmed: the live cache held the emission as
//! emitted. The form trims an answer and adds no thought to one that quotes a
//! thought marker, and there this module departs from it.
//!
//! **What a tool or a user wrote is plain text to the tokenizer**, and so are
//! the name, the parameter names and the values of a call written back, per
//! Spec section 5.1.
//!
//! **Two parts of the form are not built.** It writes an empty system turn
//! where no system message leads, and offered tools into its system turn. The
//! seated prompt carries the instruction for tools, as Granite's does.

use weaver_traits::ToolCall;
use weaver_types::ToolName;

use super::{
    Content, ContentBlock, Declaration, Family, FamilyName, Markers, Message, Parsed,
    RenderRefusal, Rendered, Role, common_role_name, lookup, render_each, render_template, scan,
};

/// The ChatML turn markers as this family's template writes them.
pub const TURN_OPEN: &str = "<|im_start|>";
pub const TURN_CLOSE: &str = "<|im_end|>";

/// What opens and closes a call in this family's emissions. The call between
/// them is the function and parameter tags below, per Spec section 5.1.
pub const CALL_OPEN: &str = "<tool_call>";
pub const CALL_CLOSE: &str = "</tool_call>";

/// The function tag inside a call. Its opener ends at the first `>` after the
/// function's name.
pub const FUNCTION_OPEN: &str = "<function=";
pub const FUNCTION_CLOSE: &str = "</function>";

/// The parameter tag inside a function. Its opener ends at the first `>`
/// after the parameter's name, and the value runs to the closer.
pub const PARAMETER_OPEN: &str = "<parameter=";
pub const PARAMETER_CLOSE: &str = "</parameter>";

/// The line endings the form puts around a parameter's value, the longer
/// first: the template writes a line feed, and a model seated with a prompt
/// whose lines end in a carriage return and a line feed may write that.
const LINE_ENDINGS: &[&str] = &["\r\n", "\n"];

/// What wraps a tool's answer on its way back into the prompt.
pub const RESPONSE_OPEN: &str = "<tool_response>";
pub const RESPONSE_CLOSE: &str = "</tool_response>";

/// The thought markers. The generation opener renders both, so they are
/// inbound and the marker-promotion test of Spec section 10 tokenizes them.
pub const THINK_OPEN: &str = "<think>";
pub const THINK_CLOSE: &str = "</think>";

/// This family's turn template, the one authority for it. The registry cites
/// this constant and [`Family::render_delta`] renders through it. The string
/// restates [`TURN_OPEN`] and [`TURN_CLOSE`] because a const cannot
/// concatenate them, and a test binds the three.
pub const TEMPLATE: &str = "<|im_start|>{role}\n{message}<|im_end|>\n";

/// **The markers this family's renderer emits into a prompt**: the turn
/// markers and the thought pair the opener carries.
pub const RENDERED_MARKERS: &[&str] = &[TURN_OPEN, TURN_CLOSE, THINK_OPEN, THINK_CLOSE];

/// The markers that tell this entry apart, read by the marker probe alone: the
/// detector renders ChatML with no thought pair.
pub const SELECTING_MARKERS: &[&str] = &[TURN_OPEN, TURN_CLOSE];

/// **The assistant's turn, opened, with thinking off**, as the module's head
/// says. The string restates the markers because a const cannot concatenate
/// them, and a test binds them.
pub const GENERATION_OPENER: &str = "<|im_start|>assistant\n<think></think>";

const STOP: &[&str] = &[TURN_CLOSE];

/// This family's renderer, cited by its registry entry.
pub fn renderer() -> &'static dyn Family {
    &Nemotron
}

pub struct Nemotron;

impl Nemotron {
    fn markers() -> Markers {
        Markers {
            family: "nemotron_h_moe",
            call_open: CALL_OPEN,
            call_close: Some(CALL_CLOSE),
        }
    }

    /// Recover a call from what stands between the call markers, per Spec
    /// section 5.1: one function tag holding parameter tags, white space
    /// alone between the parts.
    ///
    /// **No value is typed.** The form writes every value as text and the
    /// parse sees no schema, so each value is recovered as a JSON string
    /// holding the text as written, less the one line ending the form puts
    /// after the tag and the one it puts before the closer. The members keep
    /// the order the model wrote them in.
    ///
    /// The name is judged for its form and never against a set of tools: a
    /// name no tool carries recovers as a call, and the harness or the gate
    /// answers it.
    fn recover(body: &str) -> Result<(ToolName, String), String> {
        let rest = body
            .trim_start()
            .strip_prefix(FUNCTION_OPEN)
            .ok_or_else(|| format!("no `{FUNCTION_OPEN}` opens the call"))?;
        let (name, mut rest) = tag_name(rest, "function")?;
        let mut given: Vec<&str> = Vec::new();
        let mut arguments = String::from("{");
        loop {
            rest = rest.trim_start();
            if let Some(after) = rest.strip_prefix(FUNCTION_CLOSE) {
                if !after.trim().is_empty() {
                    return Err(format!("text after `{FUNCTION_CLOSE}`"));
                }
                break;
            }
            let Some(after) = rest.strip_prefix(PARAMETER_OPEN) else {
                return Err(if rest.is_empty() {
                    format!("no `{FUNCTION_CLOSE}` closes the function")
                } else {
                    format!("text where `{PARAMETER_OPEN}` or `{FUNCTION_CLOSE}` belongs")
                });
            };
            let (parameter, after) = tag_name(after, "parameter")?;
            if given.contains(&parameter) {
                return Err(format!("parameter `{parameter}` is given twice"));
            }
            let end = after
                .find(PARAMETER_CLOSE)
                .ok_or_else(|| format!("parameter `{parameter}` has no `{PARAMETER_CLOSE}`"))?;
            let value = &after[..end];
            // A second opener before the closer is the first parameter left
            // open: recovering it would hand the tool one value holding the
            // next parameter.
            if value.contains(PARAMETER_OPEN) {
                return Err(format!(
                    "parameter `{parameter}` holds `{PARAMETER_OPEN}` before its `{PARAMETER_CLOSE}`"
                ));
            }
            let value = LINE_ENDINGS
                .iter()
                .find_map(|ending| value.strip_prefix(ending))
                .unwrap_or(value);
            let value = LINE_ENDINGS
                .iter()
                .find_map(|ending| value.strip_suffix(ending))
                .unwrap_or(value);
            if !given.is_empty() {
                arguments.push(',');
            }
            arguments.push_str(&json_string(parameter));
            arguments.push(':');
            arguments.push_str(&json_string(value));
            given.push(parameter);
            rest = &after[end + PARAMETER_CLOSE.len()..];
        }
        arguments.push('}');
        Ok((ToolName(name.to_string()), arguments))
    }

    /// A recovered call in the form the parse reads, per Spec section 5.1,
    /// with no line feed before it or after it: the text blocks beside it
    /// carry what the model wrote there.
    ///
    /// **The call's own white space is the template's and not the model's.**
    /// The common call holds a name and arguments and no fragment, so a call
    /// the model wrote in other spacing is rebuilt in this one, a named limit
    /// of Spec section 5.1.
    ///
    /// A string value renders as its text and any other JSON value as its
    /// JSON text. **A call the form cannot carry refuses**: arguments that
    /// are not one JSON object, a name [`carries_name`] refuses, a member
    /// given twice, a value holding a parameter marker, and values whose call
    /// markers leave the rendered call anything but one span of the scan. Each
    /// would render a call the parse reads back as another call.
    ///
    /// **The name, the parameter names and the values are plain text**, per
    /// Spec section 5.1: the message holds them as characters, and a value may
    /// be a copy of a tool's output. A value's whole text is one span, JSON
    /// text included. The tags and the line feeds are the renderer's.
    fn render_call(call: &ToolCall) -> Result<Rendered, RenderRefusal> {
        let members = members(&call.arguments).ok_or(RenderRefusal::MalformedForFamily)?;
        if !carries_name(&call.name) {
            return Err(RenderRefusal::MalformedForFamily);
        }
        let mut rendered = Rendered::own(format!("{CALL_OPEN}\n{FUNCTION_OPEN}"));
        rendered.push_outside(&call.name);
        rendered.push_own(">\n");
        for (at, (name, value)) in members.iter().enumerate() {
            let text = match value {
                serde_json::Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            let twice = members[..at].iter().any(|(earlier, _)| earlier == name);
            if twice || !carries_name(name) || !carries_value(&text) {
                return Err(RenderRefusal::MalformedForFamily);
            }
            rendered.push_own(PARAMETER_OPEN);
            rendered.push_outside(name);
            rendered.push_own(">\n");
            rendered.push_outside(&text);
            rendered.push_own("\n");
            rendered.push_own(PARAMETER_CLOSE);
            rendered.push_own("\n");
        }
        rendered.push_own(FUNCTION_CLOSE);
        rendered.push_own("\n");
        rendered.push_own(CALL_CLOSE);
        let read = scan(rendered.text(), None, Self::markers(), Self::recover);
        match read.content[..] {
            [Content::Call { .. }] => Ok(rendered),
            _ => Err(RenderRefusal::MalformedForFamily),
        }
    }

    /// A tool-result message as the template's user turn, per Spec section
    /// 5.1: each result between the response markers, on lines of its own.
    /// The brackets are the template's and the content between them is outside
    /// text, per Spec section 5. A message holding no result, or any other
    /// block, refuses.
    fn render_results(message: &Message) -> Result<Rendered, RenderRefusal> {
        if message.content.is_empty() {
            return Err(RenderRefusal::MalformedForFamily);
        }
        let mut body = Rendered::default();
        for block in &message.content {
            let ContentBlock::ToolResult(result) = block else {
                return Err(RenderRefusal::MalformedForFamily);
            };
            body.push_own(RESPONSE_OPEN);
            body.push_own("\n");
            body.push_outside(&result.content);
            body.push_own("\n");
            body.push_own(RESPONSE_CLOSE);
            body.push_own("\n");
        }
        Ok(render_template(TEMPLATE, "user", &body))
    }
}

/// The name of a function or parameter tag and what follows the tag, where
/// `rest` starts after the tag's `=`.
fn tag_name<'a>(rest: &'a str, tag: &str) -> Result<(&'a str, &'a str), String> {
    let end = rest
        .find('>')
        .ok_or_else(|| format!("the {tag} tag has no `>`"))?;
    let name = &rest[..end];
    if !carries_name(name) {
        return Err(format!(
            "the {tag} name is empty or holds white space or `<`"
        ));
    }
    Ok((name, &rest[end + 1..]))
}

/// Whether a tag can carry a name: it is not empty and holds no white space
/// and neither angle bracket.
fn carries_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(|c: char| c.is_whitespace() || c == '<' || c == '>')
}

/// Whether a parameter can carry a value: it holds neither parameter marker.
/// A call marker is judged over the whole rendered call, because one that
/// matches another ends nothing.
fn carries_value(text: &str) -> bool {
    [PARAMETER_OPEN, PARAMETER_CLOSE]
        .iter()
        .all(|marker| !text.contains(marker))
}

/// A text as one JSON string.
fn json_string(text: &str) -> String {
    serde_json::Value::String(text.to_owned()).to_string()
}

/// The members of one JSON object in the order its text holds them, or
/// `None` where the text is not one JSON object.
///
/// `serde_json`'s own map sorts its names, and a call rendered back in sorted
/// order is not the call the model wrote. The whole text is judged first, so
/// the walk meets well-formed JSON alone.
fn members(text: &str) -> Option<Vec<(String, serde_json::Value)>> {
    if !serde_json::from_str::<serde_json::Value>(text)
        .ok()?
        .is_object()
    {
        return None;
    }
    let mut rest = text.trim_start().strip_prefix('{')?.trim_start();
    let mut members = Vec::new();
    while !rest.starts_with('}') {
        let (name, after) = value_at(rest)?;
        let (value, after) = value_at(after.trim_start().strip_prefix(':')?)?;
        members.push((name.as_str()?.to_owned(), value));
        let after = after.trim_start();
        rest = after.strip_prefix(',').unwrap_or(after).trim_start();
    }
    Some(members)
}

/// One JSON value at the head of a text, and the text after it.
fn value_at(text: &str) -> Option<(serde_json::Value, &str)> {
    let mut stream = serde_json::Deserializer::from_str(text).into_iter::<serde_json::Value>();
    let value = stream.next()?.ok()?;
    Some((value, &text[stream.byte_offset()..]))
}

impl Family for Nemotron {
    fn render_identity(&self, messages: &[Message]) -> Result<String, RenderRefusal> {
        render_each(self, messages).map(Rendered::into_text)
    }

    /// **The turn's blocks in order, with nothing added between them**, per
    /// Spec section 5.1.
    ///
    /// A tool result is the template's user turn, by its role. In every other
    /// turn text renders as written. In the assistant's turn alone a
    /// recovered call renders in the form the parse reads and an unrecovered
    /// call renders back as written, per Spec section 5. A call in another
    /// role, a tool result outside its own role and any block this family
    /// has not learned refuse.
    ///
    /// Every assistant turn opens its body with the empty thought, in front of
    /// the turn's own blocks, unchanged and untrimmed. The condition is the
    /// role alone: text that quotes a thought marker followed the opener as
    /// well.
    ///
    /// **The assistant's turn is the model's and every other turn's text is
    /// from outside it**, per Spec section 5, but for what
    /// [`Nemotron::render_call`] writes plain.
    fn render_delta(&self, message: &Message) -> Result<Rendered, RenderRefusal> {
        if message.role == Role::ToolResult {
            return Self::render_results(message);
        }
        let assistant = message.role == Role::Assistant;
        let mut body = Rendered::default();
        if assistant {
            body.push_own(THINK_OPEN);
            body.push_own(THINK_CLOSE);
        }
        for block in &message.content {
            match block {
                ContentBlock::Text { text } if assistant => body.push_own(text),
                ContentBlock::Text { text } => body.push_outside(text),
                ContentBlock::ToolCall(call) if assistant => body.append(&Self::render_call(call)?),
                ContentBlock::UnrecoveredCall { fragment } if assistant => body.push_own(fragment),
                _ => return Err(RenderRefusal::MalformedForFamily),
            }
        }
        Ok(render_template(
            TEMPLATE,
            common_role_name(&message.role)?,
            &body,
        ))
    }

    /// **Adjacent tool results become one message**, per Spec section 5.1:
    /// the template writes a run of tool responses into one user turn, and
    /// the harness sends a round's results as one message each. The join is
    /// within one render call, as every fold is.
    fn fold_for_template(&self, messages: &[Message]) -> Result<Vec<Message>, RenderRefusal> {
        let mut folded: Vec<Message> = Vec::with_capacity(messages.len());
        for message in messages {
            match folded.last_mut() {
                Some(last) if last.role == Role::ToolResult && message.role == Role::ToolResult => {
                    last.content.extend(message.content.iter().cloned());
                }
                _ => folded.push(message.clone()),
            }
        }
        Ok(folded)
    }

    /// The call inside this family's call markers is recovered by
    /// [`Nemotron::recover`]. A call the recovery refuses, and a call whose
    /// closing marker never came, is reported unrecovered under this family's
    /// grammar and never becomes text.
    fn parse(&self, emission: &str, ended_by: Option<&str>) -> Parsed {
        scan(emission, ended_by, Self::markers(), Self::recover)
    }

    fn stop_conditions(&self) -> &'static [&'static str] {
        STOP
    }

    fn declaration(&self) -> &'static Declaration {
        lookup(&FamilyName("nemotron_h_moe".into())).expect("the registry carries nemotron_h_moe")
    }
}

#[cfg(test)]
mod tests;
