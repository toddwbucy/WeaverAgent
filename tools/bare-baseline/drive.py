#!/usr/bin/env python3
"""The bare harness baseline's driver: a benchmark's prompts through a loaded agent's
gate, one task per turn, one reply line per task.

    drive.py send <agent> --prompts FILE --config N --budget N --card K --share K/M
                  [--done FILE ...] [--context N] [--bound SECONDS] [--socket PATH]
    drive.py merge --prompts FILE --config N REPLIES ...

**send** reads the prompts file (one JSON line per configuration and task, with the
`messages` the stock server was sent and its `n_prompt`), takes the lines of one
configuration in file order, and keeps task i where i mod M is K. For each task not yet
in a `--done` file it sends the one user message's text through the gate, as
`deploy/turn.py` does, and writes one reply line to standard output when the gate
answers. The operator's shell appends it to the card's file, so the driver writes no
file, and a stopped run resumes by naming that file in `--done`. A done line must carry
this run's configuration and budget and its task's `prompt_sha256`, or nothing is sent.
`--bound` holds the whole turn, from the connect to the answer's last byte.

An answered line joins its turn in the agent's record by `gate.run` and `gate.turn`. Each
line sent also carries `sent_sha256`, the sha256 of the text sent, which checks the join
against the `request` of that turn's `turn.started`. Tasks of the configuration that send
the same text are named on standard error before the first send, and the run goes on.

The agent runs the bare loop (`docs/crates/weaver-coordinator/Loops/bare-loop.md`) with
nothing seated, and its declaration's `max-tokens-per-turn` is `--budget`. The driver
cannot see that cap; it records `--budget` on every line, and the run's record holds
the declaration.

The gate admits by the dialer's uid. For an agent `deploy/create-agent.sh` lays, that
is the gate-con account, which cannot traverse a checkout in the operator's home, so
the source goes on standard input and the prompts and done files must be readable by
that account:

    sudo -n -u weaver-gatecon python3 -I - send <agent> ... \
        < tools/bare-baseline/drive.py >> replies.c1.card0.jsonl

**merge** reads the card files, checks that together they hold every task of the
configuration exactly once, all sent with one budget, a positive integer, and each
with the prompts file's `prompt_sha256` and, where the line has one, the `sent_sha256` of
its text there, and writes them to standard output sorted by `task_id`: the
`replies.jsonl` the stock run's scorer reads.

Exit status: 0 when every task has its line; 1 when the gate cannot be reached, closes
without an answer, or answers with a line the driver cannot read (that task's line is
written, since its turn ran); 2 for a usage or input error, before anything is sent; 3
when a turn does not answer within `--bound` seconds; 4 when the agent stops or refuses
a turn, which gets no line, so a resume sends it again. Lines already written stand in
every case.
"""
import hashlib
import json
import os
import socket
import sys
import time

# The gate's line bound (weaver-gate-Spec section 4), as deploy/turn.py holds it.
LINE_BOUND = 48_894

# The configurations of the stock run whose prompts the SPU can serve: thinking off.
THINKING_OFF = {1, 3, 5}

# A gate close's kinds (weaver-gate-world-contract section 3).
KINDS = {"answered", "ended", "stopped", "refused"}

# The default bound on one turn: the prompt's read, then the budget decoded at the
# slowest speed the driver allows. No decode speed of this agent on its machine is
# measured yet, so the floor is stated, not measured: 2 tokens a second is far under
# any card that holds the model, so a turn past it is held, not slow (a trace buffer
# held full stops turns this way). At budget 1024 that is 632 seconds, at 1280 760.
# --bound overrides it.
READ_SECONDS = 120
SLOWEST_TOKENS_PER_SECOND = 2


def default_bound(budget):
    return READ_SECONDS + -(-budget // SLOWEST_TOKENS_PER_SECOND)


class Usage(Exception):
    """A usage or input error: nothing was sent."""


def fail(message, status):
    print(message, file=sys.stderr)
    return status


def options(args, multiple=()):
    """--name value pairs, and the arguments that are not options. A name in multiple
    may repeat and gives a list."""
    named, rest = {}, []
    index = 0
    while index < len(args):
        arg = args[index]
        if arg.startswith("--"):
            if index + 1 >= len(args):
                raise Usage("%s needs a value" % arg)
            name, value = arg[2:], args[index + 1]
            if name in multiple:
                named.setdefault(name, []).append(value)
            elif name in named:
                raise Usage("%s is given twice" % arg)
            else:
                named[name] = value
            index += 2
        else:
            rest.append(arg)
            index += 1
    return named, rest


def integer(named, name, default=None, least=0):
    if name not in named:
        if default is None:
            raise Usage("--%s is required" % name)
        return default
    value = named[name]
    if not value.isascii() or not value.isdigit() or int(value) < least:
        raise Usage("--%s must be an integer of at least %d, not %r" % (name, least, value))
    return int(value)


def read_lines(path, absent_is_empty=False):
    """The JSON lines of a file, each an object. Where absent_is_empty, a file that does
    not exist is no line; any other error opening it is still refused."""
    try:
        with open(path, encoding="utf-8") as f:
            text = f.read()
    except FileNotFoundError:
        if absent_is_empty:
            return []
        raise Usage("cannot read %s: it does not exist" % path)
    except UnicodeDecodeError as e:
        raise Usage("cannot read %s: it is not UTF-8 (byte %d)" % (path, e.start))
    except OSError as e:
        raise Usage("cannot read %s: %s" % (path, e.strerror or e))
    lines = []
    for number, line in enumerate(text.splitlines(), 1):
        if not line.strip():
            continue
        try:
            value = json.loads(line)
        except ValueError:
            raise Usage("%s line %d is not JSON" % (path, number))
        if not isinstance(value, dict):
            raise Usage("%s line %d is not an object" % (path, number))
        lines.append(value)
    return lines


def tasks_of(prompts, config):
    """The configuration's lines in file order, each checked to carry one user message."""
    chosen = [line for line in prompts if line.get("config") == config]
    if not chosen:
        raise Usage("the prompts file holds no line of configuration %d" % config)
    seen = set()
    for line in chosen:
        task = line.get("task_id")
        if not isinstance(task, str) or task in seen:
            raise Usage("configuration %d names task %r twice or not at all" % (config, task))
        seen.add(task)
        messages = line.get("messages")
        if (not isinstance(messages, list) or len(messages) != 1
                or not isinstance(messages[0], dict) or messages[0].get("role") != "user"
                or not isinstance(messages[0].get("content"), str)):
            raise Usage("%s: the line does not carry exactly one user message" % task)
    return chosen


def text_of(task):
    """The text a task's turn sends, which the harness records whole as the `request` of
    its `turn.started` (weaver-trace-Spec section 3)."""
    return task["messages"][0]["content"]


def sent_digest(task):
    """The sha256 of a task's text over its UTF-8 bytes, in lowercase hex: what a reader
    of the trace gets by hashing `request`."""
    try:
        octets = text_of(task).encode("utf-8")
    except UnicodeEncodeError as e:
        raise Usage("%s: its text has no UTF-8 form: a lone surrogate at character %d"
                    % (task["task_id"], e.start))
    return hashlib.sha256(octets).hexdigest()


def too_long(task, budget, context):
    """Whether a task is written unsent, its prompt and the budget passing the context."""
    n_prompt = task.get("n_prompt")
    return isinstance(n_prompt, int) and n_prompt + budget > context


def same_texts(tasks):
    """The task ids of each group of two tasks or more that send one text, in file order.
    Every text is hashed here, so one with no UTF-8 form refuses before the first send."""
    named = {}
    for task in tasks:
        named.setdefault(sent_digest(task), []).append(task["task_id"])
    return [ids for ids in named.values() if len(ids) > 1]


def check_sent(path, task, line):
    """Checks a reply line's `sent_sha256` against its task's text in the prompts file,
    null on a line written unsent. Returns False for a line without the member, which was
    written before the driver recorded it and stands as it is."""
    if "sent_sha256" not in line:
        return False
    expected = None if line.get("reason") == "too_long" else sent_digest(task)
    if line["sent_sha256"] != expected:
        raise Usage("%s: %s carries sent_sha256 %r, and the prompts file's text gives %r"
                    % (path, task["task_id"], line["sent_sha256"], expected))
    return True


def say_same_texts(groups):
    for ids in groups:
        print("send: warning: %s send the same text: an answered line still joins its turn by "
              "gate.run and gate.turn, but a turn of theirs that no line names by these cannot "
              "be told apart by its text" % " and ".join(ids), file=sys.stderr)


def say_undigested(command, count):
    if count:
        print("%s: %d lines carry no sent_sha256, written before the driver recorded it; "
              "they stand as they are" % (command, count), file=sys.stderr)


def turn_named(close):
    """The `run` and `turn` a close names as text, which join a line to its turn. One of
    them alone joins nothing, and is kept as what was said."""
    if not isinstance(close, dict):
        return {}
    return {key: close[key] for key in ("run", "turn") if isinstance(close.get(key), str)}


def gate_path(agent):
    """The gate's socket under the agent's coordination root, read as deploy/turn.py
    reads it."""
    base = os.environ.get("WEAVER_ADMIN_CONFIG") or "/etc/weaver/admin"
    path = os.path.join(base, agent, "coordination-root")
    try:
        with open(path, encoding="utf-8") as f:
            root = f.read().strip()
    except OSError as e:
        raise Usage("cannot read %s: %s" % (path, e.strerror or e))
    if not root:
        raise Usage("%s names no directory" % path)
    return os.path.join(root, "weaver.run", agent, "gate", "gate.sock")


class Unanswered(Exception):
    """The gate could not be reached or closed without an answer."""


class Overdue(Exception):
    """No answer within the bound."""


class Stopped(Exception):
    """The agent stopped or refused a turn."""


class Unreadable(Exception):
    """The gate answered a turn that ran with a line the driver cannot read; the line
    for it is the exception's."""

    def __init__(self, message, line):
        super().__init__(message)
        self.line = line


def ask(path, line, bound, task_id):
    """One request line to the gate, its answer line back, and the seconds taken. Every
    failure names the task, which has no line. The bound holds the whole turn: each
    connect, send and read waits only for what is left of it, so an answer that trickles
    in cannot outlast it."""
    started = time.monotonic()
    deadline = started + bound

    def left():
        seconds = deadline - time.monotonic()
        if seconds <= 0:
            raise socket.timeout("the bound has passed")
        return seconds

    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        try:
            s.settimeout(left())
            s.connect(path)
        except (FileNotFoundError, ConnectionRefusedError):
            raise Unanswered("%s: no gate at %s: is the agent loaded?" % (task_id, path))
        except PermissionError:
            raise Unanswered("%s: refused at %s: this uid does not hold the gate's group"
                             % (task_id, path))
        except socket.timeout:
            raise Unanswered("%s: the gate at %s did not accept within %d seconds"
                             % (task_id, path, bound))
        except OSError as e:
            raise Unanswered("%s: cannot reach the gate at %s: %s" % (task_id, path, e))
        try:
            s.settimeout(left())
            s.sendall(line + b"\n")
            received = bytearray()
            while True:
                s.settimeout(left())
                chunk = s.recv(65536)
                if not chunk:
                    answer = bytes(received)
                    break
                end = chunk.find(b"\n")
                if end >= 0:
                    answer = bytes(received + chunk[:end + 1])
                    break
                received += chunk
        except socket.timeout:
            raise Overdue("%s: no answer within %d seconds; the turn may still be running"
                          % (task_id, bound))
        except (BrokenPipeError, ConnectionResetError):
            answer = b""
        except OSError as e:
            raise Unanswered("%s: the gate's connection failed: %s" % (task_id, e))
    if not answer.endswith(b"\n"):
        raise Unanswered("%s: the gate closed without an answer: this uid may not be in "
                         "the declaration's allowed-uids" % task_id)
    return answer, time.monotonic() - started


def reply_line(task, answer, seconds, card, budget, config):
    """The reply line for one task from the gate's answer, in the stock run's field names.
    A cut answer is still scored from what it holds, and an `ended` close, the loop
    answering nothing, gives an empty answer, which the scorer reads as no reply. A
    `stopped` or `refused` close raises Stopped and gets no line. An answer the driver
    cannot read raises Unreadable with a failed line that keeps the answer's bytes."""
    try:
        close = json.loads(answer)
    except ValueError:
        close = None
    unreadable = None
    if (not isinstance(close, dict) or not isinstance(close.get("kind"), str)
            or close["kind"] not in KINDS):
        unreadable = "the gate's answer is not a close"
    elif close["kind"] in ("stopped", "refused"):
        raise Stopped("the agent %s %s: %s" % (close["kind"], task["task_id"], answer.decode(
            "utf-8", "replace").strip()[:400]))
    elif close["kind"] == "answered" and not isinstance(close.get("text"), str):
        unreadable = "an answered close carries no text"
    elif close["kind"] == "answered" and close.get("finish") not in (None, "length", "capacity"):
        unreadable = "an answered close names an unknown finish"
    if unreadable:
        line = unsent(task, "gate_unreadable", card, budget, config)
        line["gate"] = dict(turn_named(close), raw=answer.decode("utf-8", "replace")[:4096])
        line["sent_sha256"] = sent_digest(task)
        line["wall_seconds"] = round(seconds, 3)
        raise Unreadable("%s: %s: %r" % (task["task_id"], unreadable, answer[:200]), line)
    kind = close["kind"]
    text = close.get("text") if kind == "answered" else None
    finish = close.get("finish")
    if kind != "answered":
        reason, stop_type = "gate_" + kind, None
    elif finish == "length":
        reason, stop_type = "stop_limit", "limit"
    elif finish == "capacity":
        reason, stop_type = "stop_capacity", "capacity"
    else:
        reason, stop_type = (None if text.strip() else "empty"), "eos"
    if reason in ("stop_limit", "stop_capacity") and not text.strip():
        reason = "empty"
    return {
        "answer": text or "",
        "budget": budget,
        "card": card,
        "config": config,
        "content": text or "",
        "failed": kind != "answered" or reason == "empty",
        "gate": {key: close[key] for key in sorted(close) if key != "text"},
        "prompt_sha256": task.get("prompt_sha256"),
        "reason": reason,
        "sent_sha256": sent_digest(task),
        "stop_type": stop_type,
        "task_id": task["task_id"],
        "thinking_chars": 0,
        "truncated": finish is not None,
        "wall_seconds": round(seconds, 3),
    }


def unsent(task, reason, card, budget, config):
    """The line for a task the driver does not send. `sent_sha256` is null, as `gate` is:
    every line has every member, and an absent one marks a line from before the member."""
    return {
        "answer": "", "budget": budget, "card": card, "config": config, "content": "",
        "failed": True, "gate": None, "prompt_sha256": task.get("prompt_sha256"),
        "reason": reason, "sent_sha256": None, "stop_type": None,
        "task_id": task["task_id"], "thinking_chars": 0, "truncated": False,
        "wall_seconds": 0.0,
    }


def emit(line):
    sys.stdout.write(json.dumps(line, sort_keys=True) + "\n")
    sys.stdout.flush()


def task_id_of(path, line):
    """A reply line's task id, which must be a string."""
    task = line.get("task_id")
    if not isinstance(task, str):
        raise Usage("%s holds a line whose task_id %r is not a string" % (path, task))
    return task


def is_budget(value):
    """A budget as a reply line records it: a positive integer, and not a boolean."""
    return isinstance(value, int) and not isinstance(value, bool) and value >= 1


def same_budget(value, budget):
    return is_budget(value) and value == budget


def send(args):
    named, rest = options(args, multiple=("done",))
    if len(rest) != 1:
        raise Usage("send takes one agent name")
    agent = rest[0]
    if not agent or not all(c.isascii() and (c.isalnum() or c in "-_") for c in agent):
        raise Usage("%r is not an agent name: ASCII letters, digits, - and _" % agent)
    config = integer(named, "config", least=1)
    if config not in THINKING_OFF:
        raise Usage("configuration %d is rendered with thinking on, which the SPU does not "
                    "serve; only %s run" % (config, sorted(THINKING_OFF)))
    budget = integer(named, "budget", least=1)
    card = integer(named, "card")
    context = integer(named, "context", default=8192, least=1)
    bound = integer(named, "bound", default=default_bound(budget), least=1)
    share = named.get("share", "0/1")
    parts = share.split("/")
    if (len(parts) != 2 or not all(p.isascii() and p.isdigit() for p in parts)
            or int(parts[1]) < 1 or int(parts[0]) >= int(parts[1])):
        raise Usage("--share must be K/M with 0 <= K < M, not %r" % share)
    first, every = int(parts[0]), int(parts[1])
    for name in named:
        if name not in ("prompts", "config", "budget", "card", "context", "bound", "share",
                        "done", "socket"):
            raise Usage("--%s is not an option of send" % name)
    if "prompts" not in named:
        raise Usage("--prompts is required")
    tasks = tasks_of(read_lines(named["prompts"]), config)
    mine = [task for index, task in enumerate(tasks) if index % every == first]
    named_tasks = {task["task_id"]: task for task in tasks}
    # Each done task, and whether any of its lines says its text was sent.
    done = {}
    undigested = 0
    for path in named.get("done", []):
        for line in read_lines(path, absent_is_empty=True):
            if line.get("config") != config:
                raise Usage("%s holds a line of configuration %r, not %d: name this "
                            "configuration's files alone" % (path, line.get("config"), config))
            task = task_id_of(path, line)
            if task not in named_tasks:
                raise Usage("a done file names a task of no line of configuration %d: %s"
                            % (config, task))
            if not same_budget(line.get("budget"), budget):
                raise Usage("%s: %s was sent with budget %r, and this run's is %d: a resume "
                            "keeps the budget" % (path, task, line.get("budget"), budget))
            expected = named_tasks[task].get("prompt_sha256")
            if line.get("prompt_sha256") != expected:
                raise Usage("%s: %s carries prompt_sha256 %r, and the prompts file %r"
                            % (path, task, line.get("prompt_sha256"), expected))
            undigested += not check_sent(path, named_tasks[task], line)
            if task in done:
                print("send: warning: %s names %s, which a done line named before: merge "
                      "refuses a task named twice" % (path, task), file=sys.stderr)
            done[task] = done.get(task, False) or line.get("reason") != "too_long"
    # Over every share's tasks, the done ones among them, so a resume names a group that an
    # earlier send began.
    alike = same_texts([task for task in tasks
                        if done.get(task["task_id"], not too_long(task, budget, context))])
    requests = []
    for task in mine:
        if task["task_id"] in done:
            continue
        if too_long(task, budget, context):
            requests.append((task, None))
            continue
        line = json.dumps({"text": text_of(task)}).encode()
        if len(line) > LINE_BOUND:
            raise Usage("%s: the request line is %d octets, past the gate's bound of %d"
                        % (task["task_id"], len(line), LINE_BOUND))
        requests.append((task, line))
    path = named["socket"] if "socket" in named else gate_path(agent)
    print("send: configuration %d, share %s: %d tasks, %d done, %d to send; %d seconds a turn"
          % (config, share, len(mine), len(mine) - len(requests), len(requests), bound),
          file=sys.stderr)
    say_undigested("send", undigested)
    say_same_texts(alike)
    unjoined = 0
    try:
        for task, line in requests:
            if line is None:
                emit(unsent(task, "too_long", card, budget, config))
                continue
            answer, seconds = ask(path, line, bound, task["task_id"])
            try:
                reply = reply_line(task, answer, seconds, card, budget, config)
            except Unreadable as e:
                emit(e.line)
                raise
            emit(reply)
            if len(turn_named(reply["gate"])) < 2:
                unjoined += 1
                print("send: warning: %s: the gate's close names no run and turn as text: its "
                      "line joins its turn by its text alone" % task["task_id"], file=sys.stderr)
    finally:
        # However the run ends: the lines written before it stand.
        if unjoined:
            print("send: warning: %d lines of this run carry no gate.run and gate.turn"
                  % unjoined, file=sys.stderr)
    return 0


def merge(args):
    named, rest = options(args)
    for name in named:
        if name not in ("prompts", "config"):
            raise Usage("--%s is not an option of merge" % name)
    if "prompts" not in named or not rest:
        raise Usage("merge takes --prompts, --config and at least one replies file")
    config = integer(named, "config", least=1)
    named_tasks = {task["task_id"]: task
                   for task in tasks_of(read_lines(named["prompts"]), config)}
    merged = {}
    budget = None
    undigested = 0
    for path in rest:
        for line in read_lines(path):
            task = task_id_of(path, line)
            if task in merged:
                raise Usage("%s names %r a second time" % (path, task))
            if task not in named_tasks:
                raise Usage("%s names %r, no task of configuration %d" % (path, task, config))
            if line.get("config") != config:
                raise Usage("%s: %r is a line of configuration %r" % (path, task, line.get("config")))
            expected = named_tasks[task].get("prompt_sha256")
            if line.get("prompt_sha256") != expected:
                raise Usage("%s: %r carries prompt_sha256 %r, and the prompts file %r"
                            % (path, task, line.get("prompt_sha256"), expected))
            undigested += not check_sent(path, named_tasks[task], line)
            if not is_budget(line.get("budget")):
                raise Usage("%s: %r carries budget %r: a budget is a positive integer"
                            % (path, task, line.get("budget")))
            if not merged:
                budget = line["budget"]
            elif not same_budget(line["budget"], budget):
                raise Usage("%s: %r was sent with budget %r, and an earlier line with %r"
                            % (path, task, line["budget"], budget))
            merged[task] = line
    missing = set(named_tasks) - set(merged)
    if missing:
        raise Usage("%d tasks have no line, among them %s" % (len(missing), sorted(missing)[0]))
    say_undigested("merge", undigested)
    for task in sorted(merged):
        emit(merged[task])
    return 0


def main(argv):
    if len(argv) < 1 or argv[0] not in ("send", "merge"):
        return fail(__doc__, 2)
    try:
        return (send if argv[0] == "send" else merge)(argv[1:])
    except Usage as e:
        return fail(str(e), 2)
    except (Unanswered, Unreadable) as e:
        return fail(str(e), 1)
    except Overdue as e:
        return fail(str(e), 3)
    except Stopped as e:
        return fail(str(e), 4)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
