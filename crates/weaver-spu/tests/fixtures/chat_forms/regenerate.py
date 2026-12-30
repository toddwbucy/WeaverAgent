"""Render each chat form over cases.json with Jinja2 3.1.6 and write goldens.json.

A development instrument: the agent evaluates no form.
"""

import hashlib
import json
from pathlib import Path

import jinja2
from jinja2.ext import loopcontrols
from jinja2.sandbox import ImmutableSandboxedEnvironment

assert jinja2.__version__ == "3.1.6", jinja2.__version__

HERE = Path(__file__).resolve().parent
# Granite's own switch: the SPU serves it with thinking off.
SWITCHES = {
    "f0ba43f79b3cabca5e5a7584c77aec92f49feae45cdf7779c87d9fc54cd90258": {
        "enable_thinking": False
    }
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
goldens = {}
for path in sorted(HERE.glob("*.jinja")):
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
            **SWITCHES.get(path.stem, {}),
        )
        for name, messages in cases.items()
    }
(HERE / "goldens.json").write_text(json.dumps(goldens, indent=1, sort_keys=True) + "\n")
