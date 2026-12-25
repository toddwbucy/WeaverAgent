"""Reproduce the pinned-template cases with Jinja2 3.1.6.

Run this development fixture generator with the pinned tokenizer directory.
No template is evaluated by the agent runtime.

The source is the tokenizer's `chat_template.jinja` sidecar at the Hugging
Face revision SOURCE_REVISION, checked by its sha256. It is not the
`chat_template` key of `tokenizer_config.json`, which can hold another text.
"""

import argparse
import hashlib
import json
from pathlib import Path

import jinja2
from jinja2.sandbox import ImmutableSandboxedEnvironment

assert jinja2.__version__ == "3.1.6", jinja2.__version__

SOURCE_REVISION = "9e668ce1c538387ef24d3644e9b0606647762636"
TEMPLATE_SHA256 = "f0ba43f79b3cabca5e5a7584c77aec92f49feae45cdf7779c87d9fc54cd90258"

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("tokenizer_directory", type=Path)
root = parser.parse_args().tokenizer_directory
raw = (root / "chat_template.jinja").read_bytes()
assert hashlib.sha256(raw).hexdigest() == TEMPLATE_SHA256

# Transformers utils/chat_template_utils.py uses these two settings.
environment = ImmutableSandboxedEnvironment(trim_blocks=True, lstrip_blocks=True)


def tojson(value, ensure_ascii=False):
    # The template's tools block calls tojson(ensure_ascii=False), a keyword
    # Jinja2's own filter does not take. This stands in for the Transformers
    # filter of that name. Only the offered tool's own line passes through it,
    # in the tools_offered case, and the test reads that line as JSON. No other
    # case reaches it: a call's string arguments render through `string`.
    return json.dumps(value, ensure_ascii=ensure_ascii)


environment.filters["tojson"] = tojson
template = environment.from_string(raw.decode())


def render(messages, generation, tools=None):
    # The R1 variables: thinking off. Transformers passes tools=None when
    # none are given. The other switches keep their template defaults, as
    # rewriter_score.py leaves them.
    return template.render(
        messages=messages, tools=tools, enable_thinking=False, add_generation_prompt=generation
    )


def m(role, content, tool_calls=None):
    message = {"role": role, "content": content}
    if tool_calls is not None:
        message["tool_calls"] = tool_calls
    return message


def call(name, **arguments):
    # The arguments are strings, named in sorted order, so the fixture reads
    # the same through a reader that sorts an object's names.
    assert list(arguments) == sorted(arguments), arguments
    assert all(isinstance(value, str) for value in arguments.values()), arguments
    return {"name": name, "arguments": arguments}


cases = []


def case(name, messages, generation, tools=None):
    entry = {"name": name, "messages": messages}
    if tools is not None:
        entry["tools"] = tools
    entry["generation"] = generation
    entry["rendered"] = render(messages, generation, tools)
    cases.append(entry)


# The R1 layout: one system turn, one user turn, the thinking-off opener.
case("system_user", [m("system", "Use STE."), m("user", "<<<TEXT\nRead the file.\nTEXT>>>")], True)
# The template inserts an empty system turn when none leads.
case("user_only", [m("user", "Read.")], True)
# The template prefixes every assistant turn with an empty thought, the
# turn before the last user turn and the turn after it alike.
case(
    "history",
    [m("system", "S"), m("user", "U"), m("assistant", "Answer."), m("user", "Next.")],
    True,
)
case("assistant_last", [m("system", "S"), m("user", "U"), m("assistant", "Answer.")], False)
# The template keeps only what follows the last </think> in a turn before
# the last user turn (truncate_history_thinking, default true).
case(
    "history_with_thought",
    [m("system", "S"), m("user", "U"), m("assistant", "<think>x</think>A1"), m("user", "Next.")],
    True,
)
# The template closes a tool response with a newline before the turn close.
case("tool_result", [m("system", "S"), m("user", "U"), m("tool", "Result.")], True)
# A call with no text: a line feed follows the empty thought, and one
# follows the call. The result is the user turn that follows.
case(
    "tool_round",
    [
        m("system", "S"),
        m("user", "U"),
        m("assistant", "", [call("sh", command="ls -la")]),
        m("tool", "Result."),
    ],
    True,
)
# Text before a call is followed by one line feed. A value keeps its lines.
case(
    "tool_round_with_text",
    [
        m("system", "S"),
        m("user", "U"),
        m(
            "assistant",
            "I will write it.",
            [call("write_file", content="line one\nline two", path="notes.txt")],
        ),
        m("tool", "Done."),
    ],
    True,
)
# Two calls in one turn, and their two results merged into one user turn.
case(
    "two_calls_two_results",
    [
        m("system", "S"),
        m("user", "U"),
        m("assistant", "", [call("sh", command="ls"), call("sh", command="pwd")]),
        m("tool", "A"),
        m("tool", "B"),
    ],
    True,
)
# A call and its result before the last user turn render the same way.
case(
    "tool_round_in_history",
    [
        m("system", "S"),
        m("user", "U"),
        m("assistant", "", [call("sh", command="ls")]),
        m("tool", "R"),
        m("assistant", "Done."),
        m("user", "Next."),
    ],
    True,
)
# Offered tools: the template writes them into its system turn, with the
# instruction that states the call form. The tool has the shape of a schema
# the harness offers: a name, a description and its parameters.
case(
    "tools_offered",
    [m("system", "S"), m("user", "U")],
    True,
    [
        {
            "name": "sh",
            "description": "Run one command line.",
            "parameters": {
                "type": "object",
                "properties": {
                    "command": {"type": "string", "description": "The command line"}
                },
                "required": ["command"],
            },
        }
    ],
)

out = {
    "source": "chat_template.jinja, the tokenizer's sidecar, at the Hugging Face revision below",
    "source_revision": SOURCE_REVISION,
    "template_sha256": TEMPLATE_SHA256,
    "oracle": (
        "Jinja2 3.1.6, Transformers whitespace settings, thinking false, tools none but in"
        " tools_offered, whose tool line passes through a json.dumps stand-in for tojson"
    ),
    "cases": cases,
}
Path(__file__).with_name("goldens.json").write_text(
    json.dumps(out, ensure_ascii=True, indent=2) + "\n"
)
print("Generated", len(cases), "pinned-template cases")
