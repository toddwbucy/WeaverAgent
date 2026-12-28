#!/usr/bin/env python3
"""The `install-state` input of a new agent, made from a template. Standard library only.

    frame.py TEMPLATE --caller-uid UID --approved-by WHO --approved-at WHEN

TEMPLATE is a folder of templates/, such as templates/chat/1. The frame goes to standard
output and what it holds to standard error. See README.md beside this file. Exit status:
0 the frame is written; 2 a usage error, or a folder that is not the template it says.
"""
import argparse
import datetime
import hashlib
import json
import os
import re
import sys
import tomllib

# The eight vocabulary tables (state-management-spec-15 section 8), which start empty.
VOCABULARY = ("vocabulary", "gate_input", "state_output", "model_output", "supervisory",
              "risky_words", "tools", "settings")


class Stop(Exception):
    pass


def sha(data):
    return hashlib.sha256(data).hexdigest()


def read(folder, name):
    with open(os.path.join(folder, name), "rb") as f:
        return f.read()


def opened(folder):
    """The template's list, its own sha256, and each file it names, checked by digest."""
    listed = read(folder, "template.toml")
    template = tomllib.loads(listed.decode())
    files = {}
    for name, digest in template["files"].items():
        if os.path.basename(name) != name:
            raise Stop("the list names %r, which is not a file beside it" % name)
        files[name] = read(folder, name)
        if sha(files[name]) != digest:
            raise Stop("%s is not the file the list names" % name)
    return template, sha(listed), files


def state(template, files, uid, who, when):
    """The object an install carries (templates/README.md, "What an install carries")."""
    approved = {"approved_by": who, "approved_at": when}
    route = {"position": 1, "caller_kind": "uid", "caller": uid,
             "loop": template["loop"]["name"]}
    queries = tomllib.loads(files["queries.toml"].decode())["query"]
    rows = {"routes": [route | approved], "queries": [row | approved for row in queries]}
    rows |= {name: [] for name in VOCABULARY}
    schema = tomllib.loads(files["schema.toml"].decode())
    declared = [table["name"] for table in schema["table"]]
    missing = sorted(set(rows) - set(declared))
    if missing:
        raise Stop("the schema declares no table %s" % ", ".join(missing))
    entries = [{"key": name, "value": rows[name]} for name in declared if name in rows]
    return {"prompt": files["prompt.md"].decode(), "entries": entries}


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0], allow_abbrev=False)
    parser.add_argument("template")
    parser.add_argument("--caller-uid", type=int, required=True,
                        help="the uid whose lines the loop serves: the gate-con account's")
    parser.add_argument("--approved-by", required=True, help="who approved the rows")
    parser.add_argument("--approved-at", required=True,
                        help="when, as 2026-12-28T00:00:00Z")
    named = parser.parse_args()
    try:
        if not named.approved_by.strip():
            raise Stop("--approved-by is empty")
        if not re.fullmatch(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ", named.approved_at, re.ASCII):
            raise Stop("--approved-at is a time in UTC to the second")
        datetime.datetime.strptime(named.approved_at, "%Y-%m-%dT%H:%M:%SZ")
        if named.caller_uid < 0:
            raise Stop("--caller-uid is a uid")
        template, digest, files = opened(named.template)
        held = state(template, files, named.caller_uid, named.approved_by, named.approved_at)
    except (Stop, OSError, KeyError, TypeError, ValueError) as e:
        print("frame.py: %s: %s" % (type(e).__name__, e), file=sys.stderr)
        return 2
    body = json.dumps(held, ensure_ascii=False, separators=(",", ":")).encode()
    line = json.dumps({"length": len(body), "sha256": sha(body), "form": "state"},
                      separators=(",", ":"))
    sys.stdout.buffer.write(line.encode() + b"\n" + body)
    sys.stdout.buffer.flush()
    print(json.dumps({
        "template": "%s/%s" % (template["name"], template["version"]), "sha256": digest,
        "loop": template["loop"], "settings": template["settings"],
        "prompt_sha256": sha(files["prompt.md"]), "state_bytes": len(body),
        "rows": {entry["key"]: len(entry["value"]) for entry in held["entries"]},
    }), file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
