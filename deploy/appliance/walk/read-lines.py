"""read-lines.py MODE [ARG]: what a box command printed, read into checked values.

The walk runs this under an account without privilege, so nothing that came over the
network is parsed as root. Root reads only what this prints: one record per line, each
value inside its grammar, words separated by single spaces.

Modes, and what each prints:
  pair            on standard input: admin-con pair's lines, then "exit N"
                    waiting CODE FINGERPRINT SECONDS      (printed as soon as it is read)
                    paired AGENT AGENT_ID BOX | expired | refused REASON | unreachable
                    | unknown ADMIN_FINGERPRINT | fault
  adopt PLANE     on standard input: a connector's adopt lines, then "exit N"
                    adopted AGENT AGENT_ID | refused REASON | fault
  answer FILE     the answer file pair wrote
                    answer AGENT AGENT_ID BOX | fault
  manifest ROOT MANIFEST LDD BASH RECORD
                  on standard input: the files setup calls, one path a line, then a line
                  --, then the agent's programs. Each is checked against the MANIFEST the
                  seal wrote. Then, where LDD, BASH (the ldd the walk checked, and the
                  shell it runs under) and RECORD (the stack's record of the folder that
                  holds the agent's libraries) are as made, the libraries each program as
                  made needs, as LDD lists them, are checked after. LDD is given the
                  folder RECORD names for the agent's programs alone
                    differs PATH | unlisted PATH | unreadable PATH | unfound LIBRARY
                    | unloadable PATH | escapes PATH | hidden N, one line for each file
                    not as made, then checked N
                    | nomanifest | badmanifest | fault
  unsealed ROOT LDD RECORD
                  weaver-setup --check on a build target, with neither the stamp nor the
                  MANIFEST: the same input, read and compared with nothing, then the
                  libraries each needs, as LDD lists them, with RECORD's folder for the
                  agent's programs alone
                    unreadable PATH | unfound LIBRARY | unloadable PATH | escapes PATH
                    | hidden N, then checked N | fault
  report FILE     on standard input: a report the survey wrote now. FILE is the survey
                  file written at the first run
                    same | differs WHAT... | nofile | fault
  describe AGENT  on standard input: admin-con setup describe's lines, then "exit N"
                    none | confirmed ID ARTIFACT SHA256S FILE_TYPE DEVICES CONTEXT TURN
                    ADAPTER ADAPTER_SHA256 BASE_BLAKE3 SCALE | unusable ID WHAT
                    | other | refused REASON | unreachable | fault
                  none: Confirm does not stand. SHA256S and DEVICES are comma-separated,
                  as create-agent.sh takes them, and the adapter's four are "-" where the
                  choices hold none. ID is the confirmed choices' identity, dt- and
                  sixteen hex digits. unusable: the choices hold a value create-agent.sh
                  cannot be given, WHAT naming it. other: the answer names another agent
  validate        on standard input: the one line weaver-admin validate printed, then
                  "exit N"
                    validated | refused KIND FIELD | fault
                  FIELD is "-" where the refusal names none

CODE is ten characters, FINGERPRINT sixty-four hex digits, both without their spaces.
REASON is one of the reasons WeaverWeb names for that command, else "other".

Every grammar here is WeaverWeb's at 4263a2dbd0f0c6e5cf81f029c1cb0d984fb375be, cited
beside it. A bound with no citation is this walk's own, and says so. Each was read again
at the connectors' commit 3dbd79e4a27b43bbb87581f96ed4a97685bfa772 (WeaverWeb's main of
2026-12-01), whose admin-con takes the same arguments and prints the same lines; the line
numbers cited are the earlier commit's. The walk reads no pull: the model moves at Weaver
Web's Confirm (the ruling of 2026-12-01). describe's grammar is the one exception: it was
read at WeaverWeb's main of 2026-12-12, a90b3854f7cf444df26093a9a3c5cc246f879d35, for
the walk's draft of that date. Its members and its refusals stand the same at
63354bf5e14474a581d5262a6de4cb907ace54a0, where it was read again. validate's is
WeaverAgent's own (weaver-types, the lifecycle answer and refusal).
"""
import hashlib
import json
import os
import re
import stat
import subprocess
import sys

# The exit status each outcome takes: src/link/box_line.rs:37-49.
STATUS = {"done": 0, "fault": 1, "usage": 2, "unreachable": 3, "refused": 4,
          "expired": 5, "unknown": 6}
# A name: migrations/0010_the_register_of_agents.sql:89. Its bound, 255 bytes, is this
# walk's own (the longest name of a folder), since the register sets none.
AGENT = re.compile(r"[A-Za-z0-9_-]{1,255}")
# An agent's identity: migrations/0010_the_register_of_agents.sql:17.
AGENT_ID = re.compile(r"ag-[0-9a-f]{16}")
# A box: migrations/0010_the_register_of_agents.sql:93 and src/link/verbs.rs:1104.
# Its bound is this walk's own, as for a name.
BOX = re.compile(r"[A-Za-z0-9_.-]{1,255}")
# The code: ten characters of Crockford's base32, shown as two groups of five
# (src/link/pair_code.rs:106-110; the alphabet is weaver-web-Spec section 8.2's).
CODE = re.compile(r"([0-9A-HJKMNP-TV-Z]{5}) ([0-9A-HJKMNP-TV-Z]{5})")
# A fingerprint: SHA-256 in lowercase hex, sixteen groups of four
# (src/link/authority.rs:99, src/link/pair_code.rs:122-129).
GROUPED = re.compile(r"((?:[0-9a-f]{4} ){15}[0-9a-f]{4})")
# A waiting box lives ten minutes from its dial (weaver-web-Spec section 8.2).
LIFE_SECS = 600
# The reasons, by command. pair: the nine of src/link/frames.rs:686-712 at
# 4c76a06690fea62ee56dfb58f713efc6e678bcd4, the head of WeaverWeb's survey reader, in its
# main by 3dbd79e4. adopt: src/link/key_config.rs:280-283. Any other reads as other.
REASONS = {
    # setup describe: src/link/frames.rs:938-954 at a90b3854.
    "setup": {"not_live", "roster_mismatch", "already_connected", "silence", "wrong_plane",
              "malformed", "store_unavailable", "admission_incomplete", "no_setup",
              "setup_closed", "too_large", "not_verified", "not_picked", "busy", "cache_fault",
              "wrong_door", "no_ticket"},
    "pair": {"busy", "box_and_name_live", "setup_closed", "request_refused", "frame_refused",
             "no_report", "code_missed", "report_refused", "format_refused"},
    "adopt": {"key_mismatch", "not_signed"},
}
# The MANIFEST: the seal's regular files, each "DIGEST  PATH" as sha256sum writes it, a
# backslash first where the path holds a backslash or a newline, then the links after
# their marker (make/seal, manifest). Its bound, 64 MiB, is this walk's own: a Fedora
# image lists about two hundred thousand files, near 20 MiB.
MANIFEST_MOST = 64 * 1024 * 1024
LINKS_MARK = "# links: path TAB target, C-locale order"
MANIFEST_ROW = re.compile(r"(\\?)([0-9a-f]{64})  (/.*)")
# A path or a library's name as printed. Another is counted, never printed, so no stray
# text reaches the console. The bounds are this walk's own.
PATH = re.compile(r"/[A-Za-z0-9._+@/-]{1,4095}")
LIBRARY = re.compile(r"[A-Za-z0-9._+-]{1,255}")
# The files a run checks, given and found. This walk's own bound.
FILES_MOST = 4096
# ldd's lines (glibc's ldd, as it printed on the build machine on 2026-11-26). A file that
# is no dynamic program exits 1 with this line alone on its standard error, and nothing on
# its standard output (ldd's script, its verify step). A dynamic program whose libraries
# the loader refuses exits 1 too, but otherwise: measured on the build machine, glibc
# 2.44, a library of 200 bytes that are no ELF file printed "PROGRAM: error while loading
# shared libraries: LIBRARY: invalid ELF header" on standard output, and a library cut
# short printed nothing on either.
LDD_STATIC = "\tnot a dynamic executable"
# The rows it prints of a program it lists, measured with glibc 2.44's ldd on 2027-01-01:
# a library by its path, which may hold a space, one not found, the loader by its path, the
# kernel's vdso, and a static-pie program's one line. Any other row is not read, so the
# list is not taken as whole.
LDD_FOUND = re.compile(r"\t(.+?) => (/.+) \(0x[0-9a-f]+\)")
LDD_MISSING = re.compile(r"\t(.+) => not found")
LDD_LOADER = re.compile(r"\t(/.+) \(0x[0-9a-f]+\)")
LDD_NO_FILE = re.compile(r"\tlinux-vdso\.so\.1 \(0x[0-9a-f]+\)|\tstatically linked")
# A report is one JSON object within 64 KiB (WeaverTools docs/profiles/weaver-survey-format.md,
# section 2, and WeaverWeb's src/link/box_commands.rs:255-282 at its survey reader's head).
REPORT_MOST = 64 * 1024
# What the second run names, in the order it names it: version 2's members (the format,
# section 1), the drives by role and member, and the network by plane.
MEMBERS = ("image", "kernel", "machine", "cpu", "memory", "driver", "cuda_runtime", "cards")
# Each is a member a real run can change. Left out: a drive's mount_point, and the
# network's two planes and its planes, which the survey takes from the walk's record and
# prints back, so they never differ (the walk reads the cards itself for the planes), and
# a drive's free_bytes, which changes on any machine in use (the word of
# 2026-11-26).
DRIVE_MEMBERS = ("mounted", "label", "filesystem", "bytes", "project_quota")
# The confirmed choices, as setup describe answers them once Confirm stands, in the
# answer's member CHOICES: src/link/frames.rs:673-700 at a90b3854. Their identity:
# src/store/identity.rs:137-140.
CHOICES = "laying"  # the wire's member name
CONFIRMED = re.compile(r"dt-[0-9a-f]{16}")
# The member that carries the identity: a name on the wire, which nothing the walk prints
# shows (the walk's words, rule 2). This one line is the words check's one exemption
# (tests/test-walk.sh, the words).
ID_MEMBER = "tuple"  # the wire's member name
SHA256 = re.compile(r"[0-9a-f]{64}")
# An artifact is a file's place in its snapshot under the models disk,
# models--OWNER--NAME/snapshots/COMMIT/PATH (src/hugging_face/cache.rs:56-67). WeaverWeb
# admits a PATH of any byte but a control byte or a backslash (src/hugging_face/mod.rs:219);
# the walk passes a narrower spelling, its own bound, so the path reaches create-agent.sh as
# one word with no character a shell or TOML would read.
ARTIFACT = re.compile(r"models--[A-Za-z0-9._-]{1,96}--[A-Za-z0-9._-]{1,96}/snapshots/[0-9a-f]{40}"
                      r"/[A-Za-z0-9._+@-]{1,255}(/[A-Za-z0-9._+@-]{1,255}){0,15}")
# What create-agent.sh's --file-type and --turn-context take (WeaverAgent's
# deploy/create-agent.sh).
FILE_TYPES = ("bf16", "f16", "q8_0")
TURN_CONTEXTS = ("continuous", "independent")
# What it judges of the numbers: a scale from 0 to f32's largest finite, a device's ordinal
# and the context's capacity within 32 bits, and no capacity below the turn's own bound,
# which it writes beside it (its MAX_TOKENS_PER_TURN). tests/test-walk.sh runs its judgment
# beside this reader's over the same values.
SCALE_MOST = 3.4028234663852886e38
U32_MOST = 2 ** 32 - 1
CAPACITY_LEAST = 4096
# weaver-admin's answer and refusal hold the floor's tag in kind, in snake case, and a
# refusal that names a field of the declaration carries it in field (weaver-types, the
# wire's lifecycle refusal). Their bounds are this walk's own.
KIND = re.compile(r"[a-z][a-z0-9_]{0,63}")
FIELD = re.compile(r"[A-Za-z0-9][A-Za-z0-9_.-]{0,63}")
# A frame is one line within 4 MiB (weaver-web-Spec section 8.2, LINE_BOUND), so no
# command's output runs past 8 MiB: this walk's own bound.
INPUT_MOST = 8 * 1024 * 1024


class Bad(Exception):
    """A line or a value outside its grammar."""


def no_constant(name):
    """NaN, Infinity and -Infinity are no JSON numbers, so a text holding one is refused."""
    raise Bad()


def whole(rx, value):
    if not isinstance(value, str) or not rx.fullmatch(value):
        raise Bad()
    return value


def no_twice(pairs):
    """An object whose member is named twice is no object."""
    out = {}
    for k, v in pairs:
        if k in out:
            raise Bad()
        out[k] = v
    return out


def one_object(line):
    try:
        value = json.loads(line, object_pairs_hook=no_twice, parse_constant=no_constant)
    except ValueError:
        raise Bad()
    if not isinstance(value, dict) or not isinstance(value.get("event"), str):
        raise Bad()
    return value


def reason_word(command, value):
    return value if isinstance(value, str) and value in REASONS[command] else "other"


def read_lines():
    """Every line before "exit N", and N. A missing exit line, or more input than the
    bound, is a fault."""
    lines, total = [], 0
    while True:
        line = sys.stdin.readline()
        if not line:
            raise Bad()
        total += len(line)
        if total > INPUT_MOST:
            raise Bad()
        m = re.fullmatch(r"exit (\d{1,3})\n?", line)
        if m:
            return lines, int(m.group(1))
        lines.append(line)


def outcome(lines, status):
    """The last line, which must be the outcome its status names."""
    if not lines:
        raise Bad()
    last = one_object(lines[-1])
    return last


def emit(*words):
    print(" ".join(words), flush=True)


def pair():
    waited = False
    total = 0
    while True:
        line = sys.stdin.readline()
        if not line:
            raise Bad()
        total += len(line)
        if total > INPUT_MOST:
            raise Bad()
        m = re.fullmatch(r"exit (\d{1,3})\n?", line)
        if m:
            raise Bad()  # an exit with no outcome line before it
        obj = one_object(line)
        event = obj["event"]
        if event == "waiting":
            if waited:
                raise Bad()
            code = CODE.fullmatch(obj.get("code", "") if isinstance(obj.get("code"), str) else "")
            if not code:
                raise Bad()
            fp = whole(GROUPED, obj.get("fingerprint"))
            secs = obj.get("expires_in_secs")
            if type(secs) is not int or not 0 <= secs <= LIFE_SECS:
                raise Bad()
            emit("waiting", code.group(1) + code.group(2), fp.replace(" ", ""), str(secs))
            waited = True
            continue
        rest, status = read_lines()
        if rest:
            raise Bad()  # nothing follows the outcome but the exit
        break
    # The outcome and its status: src/link/box_commands.rs:308-343 and :434-451.
    if event == "paired" and status == STATUS["done"] and waited:
        emit("paired", whole(AGENT, obj.get("agent")), whole(AGENT_ID, obj.get("agent_id")),
             box(obj.get("box")))
    elif event == "expired" and status == STATUS["expired"]:
        emit("expired")
    elif event == "refused" and status == STATUS["refused"]:
        emit("refused", reason_word("pair", obj.get("reason")))
    elif event == "unreachable" and status == STATUS["unreachable"]:
        emit("unreachable")
    elif event == "unknown" and status == STATUS["unknown"] and waited:
        # Pairing is admin-con's alone, so its fingerprint alone is compared.
        emit("unknown", whole(GROUPED, obj.get("admin")).replace(" ", ""))
    else:
        raise Bad()


def box(value):
    whole(BOX, value)
    if value in (".", ".."):
        raise Bad()
    return value


def adopt(plane):
    if plane not in ("gate", "admin"):
        raise Bad()
    lines, status = read_lines()
    if len(lines) != 1:
        raise Bad()
    obj = outcome(lines, status)
    # src/link/box_commands.rs:221-245.
    if obj["event"] == "adopted" and status == STATUS["done"] and obj.get("plane") == plane:
        emit("adopted", whole(AGENT, obj.get("agent")), whole(AGENT_ID, obj.get("agent_id")))
    elif obj["event"] == "refused" and status == STATUS["refused"]:
        emit("refused", reason_word("adopt", obj.get("reason")))
    else:
        raise Bad()


def answer(path):
    # The answer file, JSON within 64 KiB: src/link/key_config.rs:168-238.
    with open(path, "rb") as f:
        text = f.read(64 * 1024 + 1)
    if len(text) > 64 * 1024:
        raise Bad()
    try:
        obj = json.loads(text.decode("utf-8"), object_pairs_hook=no_twice, parse_constant=no_constant)
    except ValueError:
        raise Bad()
    if not isinstance(obj, dict):
        raise Bad()
    emit("answer", whole(AGENT, obj.get("agent")), whole(AGENT_ID, obj.get("agent_id")),
         box(obj.get("box")))


class Unusable(Exception):
    """A confirmed value create-agent.sh cannot be given."""


def artifact(value):
    if not isinstance(value, str) or not ARTIFACT.fullmatch(value):
        raise Unusable()
    if any(c in (".", "..") for c in value.split("/")):
        raise Unusable()
    return value


def scale(value):
    """A JSON number as a plain decimal with a point, as create-agent.sh's --adapter-scale
    takes it: from 0 to f32's largest finite, no exponent, and no sign but -0.0's."""
    import decimal
    import math
    if type(value) is bool or not isinstance(value, (int, float)):
        raise Unusable()
    if isinstance(value, float) and not math.isfinite(value):
        raise Unusable()
    if not 0 <= value <= SCALE_MOST:
        raise Unusable()
    text = format(decimal.Decimal(repr(value)), "f")
    return text if "." in text else text + ".0"


def choice_words(lay):
    """The confirmed choices as create-agent.sh's options take them, or the first one it
    cannot be given, by its member's name."""
    confirmed = whole(CONFIRMED, lay.get(ID_MEMBER))
    what = None
    try:
        what = "artifact"
        art = artifact(lay.get("artifact"))
        what = "sha256"
        digests = lay.get("sha256")
        if isinstance(digests, str):
            digests = [digests]
        if not isinstance(digests, list) or not digests or len(digests) > 64:
            raise Unusable()
        for d in digests:
            if not isinstance(d, str) or not SHA256.fullmatch(d):
                raise Unusable()
        what = "file_type"
        if lay.get("file_type") not in FILE_TYPES:
            raise Unusable()
        what = "devices"
        devices = lay.get("devices")
        if not isinstance(devices, list) or not devices or len(devices) > 64:
            raise Unusable()
        for d in devices:
            if type(d) is not int or not 0 <= d <= U32_MOST:
                raise Unusable()
        if len(set(devices)) != len(devices):
            raise Unusable()
        what = "context_capacity"
        ctx = lay.get("context_capacity")
        if type(ctx) is not int or not CAPACITY_LEAST <= ctx <= U32_MOST:
            raise Unusable()
        what = "turn_context"
        if lay.get("turn_context") not in TURN_CONTEXTS:
            raise Unusable()
        what = "adapter"
        ad = lay.get("adapter")
        if ad is None:
            adapter = ["-", "-", "-", "-"]
        elif isinstance(ad, dict):
            adapter = [artifact(ad.get("artifact"))]
            for k in ("sha256", "base_blake3"):
                if not isinstance(ad.get(k), str) or not SHA256.fullmatch(ad[k]):
                    raise Unusable()
                adapter.append(ad[k])
            adapter.append(scale(ad.get("scale")))
        else:
            raise Unusable()
    except Unusable:
        return ["unusable", confirmed, what]
    return (["confirmed", confirmed, art, ",".join(digests), lay["file_type"],
             ",".join(str(d) for d in devices), str(ctx), lay["turn_context"]] + adapter)


def describe(agent):
    whole(AGENT, agent)
    lines, status = read_lines()
    if len(lines) != 1:
        raise Bad()
    obj = outcome(lines, status)
    # src/link/box_commands.rs:534-595 at a90b3854.
    if obj["event"] == "described" and status == STATUS["done"]:
        if obj.get("agent") != agent:
            emit("other")
            return
        lay = obj.get(CHOICES)
        if lay is None:
            emit("none")
        elif isinstance(lay, dict):
            emit(*choice_words(lay))
        else:
            raise Bad()
    elif obj["event"] == "refused" and status == STATUS["refused"]:
        emit("refused", reason_word("setup", obj.get("reason")))
    elif obj["event"] == "unreachable" and status == STATUS["unreachable"]:
        emit("unreachable")
    else:
        raise Bad()


def validate():
    """weaver-admin validate's one line and its status, which agree (weaver-admin's
    surface): an answer exits 0, a refusal 1."""
    lines, status = read_lines()
    if len(lines) != 1:
        raise Bad()
    try:
        obj = json.loads(lines[0], object_pairs_hook=no_twice, parse_constant=no_constant)
    except ValueError:
        raise Bad()
    if not isinstance(obj, dict):
        raise Bad()
    kind = whole(KIND, obj.get("kind"))
    if kind == "validated":
        if status != 0:
            raise Bad()
        emit("validated")
    elif status == 1:
        field = obj.get("field")
        emit("refused", kind, "-" if field is None else whole(FIELD, field))
    else:
        raise Bad()


class Damaged(Exception):
    """A MANIFEST that stands and cannot be read whole."""


def manifest_rows(path):
    """The MANIFEST's regular files, path to digest, or None where there is none. One that
    stands and cannot be read whole raises Damaged: past its bound, not UTF-8, a row
    outside its form, a path named in two rows, or no links' marker."""
    try:
        with open(path, "rb") as f:
            data = f.read(MANIFEST_MOST + 1)
    except FileNotFoundError:
        return None
    except OSError:
        raise Damaged()
    if len(data) > MANIFEST_MOST:
        raise Damaged()
    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError:
        raise Damaged()
    rows = {}
    for line in text.split("\n"):
        if line == LINKS_MARK:
            return rows
        m = MANIFEST_ROW.fullmatch(line)
        if not m:
            raise Damaged()
        name = m.group(3)
        if m.group(1):
            name = re.sub(r"\\(.)", lambda e: "\n" if e.group(1) == "n" else e.group(1), name)
        if name in rows:
            raise Damaged()
        rows[name] = m.group(2)
    raise Damaged()  # no marker: the MANIFEST was not written whole


def digest(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while True:
            chunk = f.read(1 << 20)
            if not chunk:
                return h.hexdigest()
            h.update(chunk)


def libraries(ldd, path, folder=None):
    """What LDD lists for a program: the paths found, and the names not found. A file
    that is not a dynamic program lists nothing. None where LDD fails otherwise, so a
    dynamic program whose libraries the loader refuses is never taken for a script, and
    None where it prints a row of no known shape.
    LDD is the path the walk checked, never one found on this account's PATH. It is
    given nothing of this account's environment: LC_ALL, and FOLDER as the loader's
    path where it is given (glibc's ldd needs no PATH, measured on 2026-11-27)."""
    env = {"LC_ALL": "C"}
    if folder is not None:
        env["LD_LIBRARY_PATH"] = folder
    p = subprocess.run([ldd, path], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                       stderr=subprocess.PIPE, timeout=60, env=env)
    found, missing = [], []
    if p.returncode != 0:
        err = p.stderr.decode("utf-8", "replace").rstrip("\n").split("\n")
        if not p.stdout and err[-1] == LDD_STATIC:
            return found, missing
        # For the log: what ldd printed, cut short. The console shows none of it.
        said = (p.stdout + p.stderr).decode("ascii", "replace").strip()
        sys.stderr.write("read-lines: ldd exited %d on %s: %s\n" % (p.returncode, path, said[:400]))
        return None
    for line in p.stdout.decode("utf-8", "replace").split("\n"):
        m = LDD_FOUND.fullmatch(line) or LDD_LOADER.fullmatch(line)
        if m:
            found.append(m.group(m.lastindex))
        elif LDD_MISSING.fullmatch(line):
            missing.append(LDD_MISSING.fullmatch(line).group(1))
        elif line and not LDD_NO_FILE.fullmatch(line):
            sys.stderr.write("read-lines: ldd printed a row of no known shape for %s: %s\n" % (path, ascii(line[:400])))
            return None
    return found, missing


def folder_of(real):
    """The one full path the stack's record names, from its first line, else Bad."""
    with open(real, "rb") as f:
        lines = f.read(8192).decode("ascii").split("\n")
    if len(lines) > 2 or (len(lines) == 2 and lines[1]) or not PATH.fullmatch(lines[0]):
        raise Bad()
    return lines[0]


def list_libraries(root, ldd, folder, programs, record_real, say):
    """LDD on each of PROGRAMS (real path, name, kind) but the record: the agent's
    programs ("stack") given FOLDER, the others none. Each program LDD cannot list, each
    library not found (once, however many lack it) and each link in FOLDER to a file
    outside it is said. The libraries found, links in FOLDER among them, are returned."""
    unfound, found_all = set(), []
    for real, name, kind in programs:
        if real == record_real:
            continue
        listed = libraries(ldd, real, folder if kind == "stack" else None)
        if listed is None:
            say("unloadable", name)
            continue
        found, missing = listed
        if kind == "stack":
            # Each name a program asks for in the stack's folder is a link to a
            # versioned file beside it (measured on the build target, 2026-11-27).
            # It is followed to its file, and a link whose file is outside the folder
            # is refused, never taken where it lands.
            # The folder is normalized first, so a record spelled with a slash at its end
            # names the same folder.
            base = os.path.normpath(folder)
            inside = os.path.realpath(base) + "/"
            kept = []
            for f in found:
                if os.path.abspath(f).startswith(base + "/") and not os.path.realpath(f).startswith(inside):
                    say("escapes", f[len(root):] if root and f.startswith(root + "/") else f)
                else:
                    kept.append(f)
            found = kept
        for lib in missing:
            if lib not in unfound:
                unfound.add(lib)
                say("unfound", lib, LIBRARY)
        found_all.extend(found)
    return found_all


def said(out, hidden, checked):
    """What manifest and unsealed found: each line, the count of lines too long to show,
    then the count of files read."""
    for line in out:
        emit(line)
    if hidden:
        emit("hidden", str(hidden))
    emit("checked", str(checked))


def unsealed(root, ldd, record):
    """--check on a build target, which holds neither the stamp nor the MANIFEST: the
    files named on standard input, in manifest's form, are read but compared with
    nothing, and LDD lists each one's libraries as manifest's does, the agent's programs
    given the folder the stack's record names. A file missing or not readable is said,
    and so are the libraries LDD cannot find or load. It runs as nobody."""
    given = [p for p in sys.stdin.read(FILES_MOST * 4096).split("\n") if p]
    if given.count("--") != 1:
        raise Bad()
    cut = given.index("--")
    queue = [(p, "program") for p in given[:cut]] + [(p, "stack") for p in given[cut + 1:]]
    if len(queue) > FILES_MOST or any(not p.startswith("/") for p, _ in queue + [(ldd, 0), (record, 0)]):
        raise Bad()
    out, hidden, checked, seen, programs = [], 0, 0, set(), []

    def say(word, name, rx=PATH):
        nonlocal hidden
        if rx.fullmatch(name):
            out.append(word + " " + name)
        else:
            hidden += 1

    for p, kind in queue:
        real = os.path.realpath(p)
        if real in seen:
            continue
        seen.add(real)
        name = real[len(root):] if root and real.startswith(root + "/") else real
        if not os.path.isfile(real) or not os.access(real, os.R_OK):
            say("unreadable", name)
            continue
        checked += 1
        programs.append((real, name, kind))
    ldd_real, record_real = os.path.realpath(ldd), os.path.realpath(record)
    if ldd_real not in seen or record_real not in seen:
        raise Bad()  # ldd and the record are always among the files named
    if any(r == ldd_real for r, _, _ in programs) and any(r == record_real for r, _, _ in programs):
        list_libraries(root, ldd, root + folder_of(record_real), programs, record_real, say)
    said(out, hidden, checked)


def manifest(root, path, ldd, bash, record):
    """Each file named on standard input against the MANIFEST, then the libraries of each
    that is as made. A path is read where the machine resolves it, and looked up as the
    MANIFEST names it: under ROOT, which the tests alone set, ROOT is taken off. It runs
    as nobody: every file it reads is readable by all on a made appliance.

    Every named file is compared before any is run. LDD runs only where LDD itself and
    BASH, the shell its script runs under, are as made, and only on a program as made.
    What it runs is the loader, known to this check only as LDD lists it: the loader
    maps a matched program's libraries before their rows are compared."""
    try:
        rows = manifest_rows(path)
    except Damaged:
        emit("badmanifest")
        return
    if rows is None:
        emit("nomanifest")
        return
    given = [p for p in sys.stdin.read(FILES_MOST * 4096).split("\n") if p]
    if given.count("--") != 1:
        raise Bad()
    cut = given.index("--")
    # Each file with its kind: "program" for a file setup calls, "stack" for the agent's
    # programs, None for a library found after.
    queue = [(p, "program") for p in given[:cut]] + [(p, "stack") for p in given[cut + 1:]]
    if len(queue) > FILES_MOST or any(not p.startswith("/") for p, _ in queue + [(ldd, 0), (bash, 0), (record, 0)]):
        raise Bad()
    seen, out, hidden, checked = set(), [], 0, 0
    matched = []  # the programs as made, in the order given, each with its kind
    ldd_real, bash_real, record_real = os.path.realpath(ldd), os.path.realpath(bash), os.path.realpath(record)

    def say(word, name, rx=PATH):
        nonlocal hidden
        if rx.fullmatch(name):
            out.append(word + " " + name)
        else:
            hidden += 1

    def compare(queue):
        nonlocal checked
        while queue:
            p, program = queue.pop(0)
            real = os.path.realpath(p)
            if real in seen:
                continue
            seen.add(real)
            if len(seen) > FILES_MOST:
                raise Bad()
            name = real[len(root):] if root and real.startswith(root + "/") else real
            try:
                if not os.path.isfile(real):
                    raise OSError()
                got = digest(real)
            except OSError:
                say("unreadable", name)
                continue
            checked += 1
            want = rows.get(name)
            if want is None:
                say("unlisted", name)
                continue
            if want != got:
                say("differs", name)
                continue
            if program:
                matched.append((real, name, program))

    compare(queue)
    if ldd_real not in seen or bash_real not in seen or record_real not in seen:
        raise Bad()  # ldd, bash and the record are always among the files named
    # Each was compared above. Only where all three are as made does anything named run,
    # and the folder is read from the record as made.
    as_made = [r for r, _, _ in matched]
    if ldd_real in as_made and bash_real in as_made and record_real in as_made:
        folder = root + folder_of(record_real)
        compare([(f, None) for f in list_libraries(root, ldd, folder, matched, record_real, say)])
    said(out, hidden, checked)


def report_of(text):
    """A report, its fractional numbers kept as written. A float holds about seventeen
    digits, so two numbers that differ past them would read as one."""
    import decimal
    if len(text) > REPORT_MOST:
        raise Bad()
    try:
        obj = json.loads(text.decode("utf-8"), object_pairs_hook=no_twice, parse_constant=no_constant,
                         parse_float=decimal.Decimal)
    except ValueError:
        raise Bad()
    if not isinstance(obj, dict):
        raise Bad()
    return obj


def drives_by_role(report):
    out = {}
    for d in report.get("drives") or []:
        if isinstance(d, dict) and d.get("role") in ("state", "models"):
            out[d["role"]] = d
    return out


def report(path):
    """The survey file against the report on standard input: what differs, named by
    member. taken differs on every run, so it is never compared, and the members
    DRIVE_MEMBERS leaves out are not either."""
    try:
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    except FileNotFoundError:
        emit("nofile")
        return
    with os.fdopen(fd, "rb") as f:
        if not stat.S_ISREG(os.fstat(f.fileno()).st_mode):
            raise Bad()
        old = report_of(f.read(REPORT_MOST + 1))
    new = report_of(sys.stdin.buffer.read(REPORT_MOST + 1))
    # Values are compared by kind and then by value, at every depth, so true and 1, or 1
    # and 1.0, differ.
    def differ(a, b):
        if type(a) is not type(b):
            return True
        if isinstance(a, dict):
            return a.keys() != b.keys() or any(differ(a[k], b[k]) for k in a)
        if isinstance(a, list):
            return len(a) != len(b) or any(map(differ, a, b))
        return a != b

    what = []
    if differ(old.get("format"), new.get("format")) or differ(old.get("stage"), new.get("stage")):
        what.append("format")
    what += [k for k in MEMBERS if differ(old.get(k), new.get(k))]
    od, nd = drives_by_role(old), drives_by_role(new)
    for role in ("state", "models"):
        a, b = od.get(role) or {}, nd.get(role) or {}
        # A drive mounted on one side alone lacks its other members there, so its mount
        # alone is named.
        keys = ("mounted",) if differ(a.get("mounted"), b.get("mounted")) else DRIVE_MEMBERS
        what += ["%s_drive.%s" % (role, k) for k in keys if differ(a.get(k), b.get(k))]
    known = set(MEMBERS) | {"format", "stage", "taken", "drives", "network"}
    # A member no version here knows is named where it differs, or stands on one side alone.
    if any((k in old) != (k in new) or differ(old.get(k), new.get(k)) for k in (set(old) | set(new)) - known):
        what.append("other")
    emit(*(["differs"] + what if what else ["same"]))


def main():
    mode = sys.argv[1] if len(sys.argv) > 1 else ""
    try:
        if mode == "pair":
            pair()
        elif mode == "adopt" and len(sys.argv) == 3:
            adopt(sys.argv[2])
        elif mode == "answer" and len(sys.argv) == 3:
            answer(sys.argv[2])
        elif mode == "manifest" and len(sys.argv) == 7:
            manifest(*sys.argv[2:7])
        elif mode == "unsealed" and len(sys.argv) == 5:
            unsealed(*sys.argv[2:5])
        elif mode == "report" and len(sys.argv) == 3:
            report(sys.argv[2])
        elif mode == "describe" and len(sys.argv) == 3:
            describe(sys.argv[2])
        elif mode == "validate" and len(sys.argv) == 2:
            validate()
        else:
            raise Bad()
    except Exception as e:  # any error is a fault, never a traceback on the console
        sys.stderr.write("read-lines: fault in %s: %s\n" % (mode or "no mode", type(e).__name__))
        emit("fault")


if __name__ == "__main__":
    main()
