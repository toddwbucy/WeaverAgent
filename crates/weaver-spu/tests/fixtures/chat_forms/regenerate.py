"""Render each chat form over cases.json with Jinja2 3.1.6 and write goldens.json.

Usage: regenerate.py [FOLDER ...], each folder holding the texts that do not
stand here, under their sums (README.md).

A development instrument: the agent evaluates no form.
"""

import hashlib
import json
import sys
from pathlib import Path

import jinja2
from jinja2.ext import loopcontrols
from jinja2.sandbox import ImmutableSandboxedEnvironment

assert jinja2.__version__ == "3.1.6", jinja2.__version__

HERE = Path(__file__).resolve().parent
# The forms whose calls the comparison covers: Granite's one and Nemotron's three.
CALLS = {
    "f0ba43f79b3cabca5e5a7584c77aec92f49feae45cdf7779c87d9fc54cd90258",
    "ab7813c3abdd9cb655905a410728b26c7884eca45ddfab8d9f931553485a7862",
    "b3043677cd5fc67fbe753fb974b947e4c7789664e85cfccdb2b644cfd19b9c4a",
    "174391c306dcfb075b593e0d17e7410c48b92360543f70664a116c505984f129",
}
# The forms the SPU serves with thinking off: those, and Qwen 3's four.
THINKING_OFF = CALLS | {
    "57f1fd00f0013a2be96aa79b857391f27e23df5b5f847072b524c897e24d0361",
    "5da44855ab7e0641774d5ed0ff0b4f89671d01df7d316e54d06557a962211cb4",
    "87a2728cb8dc9fe424d624542f6060ec05a1d285ebbec578bb078900e33396b5",
    "a55ee1b1660128b7098723e0abcd92caa0788061051c62d51cbe87d9cf1974d8",
}


def tojson(value, ensure_ascii=False, indent=None, separators=None, sort_keys=False):
    return json.dumps(
        value,
        ensure_ascii=ensure_ascii,
        indent=indent,
        separators=separators,
        sort_keys=sort_keys,
    )


def refuse(message):
    raise jinja2.exceptions.TemplateError(message)


# Transformers utils/chat_template_utils.py uses these settings.
environment = ImmutableSandboxedEnvironment(
    trim_blocks=True, lstrip_blocks=True, extensions=[loopcontrols]
)
environment.filters["tojson"] = tojson
environment.globals["raise_exception"] = refuse

cases = json.loads((HERE / "cases.json").read_text())
calls = json.loads((HERE / "calls.json").read_text())
goldens = {}
elsewhere = [Path(folder) for folder in sys.argv[1:]]
for path in sorted(
    (path for folder in [HERE, *elsewhere] for path in folder.glob("*.jinja")),
    key=lambda path: path.name,
):
    raw = path.read_bytes()
    assert hashlib.sha256(raw).hexdigest() == path.stem, path.name
    template = environment.from_string(raw.decode())
    goldens[path.stem] = {
        name: template.render(
            messages=messages,
            tools=None,
            add_generation_prompt=True,
            bos_token="",
            eos_token="",
            **({"enable_thinking": False} if path.stem in THINKING_OFF else {}),
        )
        for name, messages in {**cases, **(calls if path.stem in CALLS else {})}.items()
    }
(HERE / "goldens.json").write_text(json.dumps(goldens, indent=1, sort_keys=True) + "\n")
