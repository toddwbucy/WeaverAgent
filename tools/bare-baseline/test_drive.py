#!/usr/bin/env python3
"""The driver against a stub gate: a Unix socket in a private folder that reads one
request line per connection and answers from a script. Every test runs drive.py as it
is invoked, as a child process, and reads its standard output, standard error and exit
status. Standard library alone; nothing outside the test's own temporary folder is
touched.

    python3 -I -B tools/bare-baseline/test_drive.py
"""
import hashlib
import json
import os
import socket
import subprocess
import sys
import tempfile
import threading
import time
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
DRIVE = os.path.join(HERE, "drive.py")

# The stock run's reply-line fields the scorer and the comparison read, and the
# driver's own (config, gate).
FIELDS = {"answer", "budget", "card", "config", "content", "failed", "gate", "prompt_sha256",
          "reason", "sent_sha256", "stop_type", "task_id", "thinking_chars", "truncated", "wall_seconds"}


def task(config, index, content=None, n_prompt=100):
    return {"config": config, "task_id": "T/%d" % index, "thinking": config not in (1, 3, 5),
            "messages": [{"role": "user", "content": content or "request %d\n```\nx\n```\n" % index}],
            "prompt": "(rendered)", "prompt_sha256": "%064x" % index, "n_prompt": n_prompt}


def card_line(index, **over):
    """A card file's line for task T/<index> of configuration 1, as send writes it."""
    line = {"task_id": "T/%d" % index, "config": 1, "budget": 1024,
            "prompt_sha256": "%064x" % index}
    line.update(over)
    return line


def digest(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def without(line, key):
    line = dict(line)
    del line[key]
    return line


class Gate:
    """A stub gate. answer(text) gives the close as a dict, or a callable's bytes, or a
    list of (seconds, bytes) pieces sent one after another, each after its wait, or None
    to close unanswered; delay(text) gives seconds to wait first."""

    def __init__(self, folder, answer, delay=lambda text: 0):
        self.path = os.path.join(folder, "gate.sock")
        self.answer, self.delay = answer, delay
        self.seen = []
        self.server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.server.bind(self.path)
        self.server.listen(8)
        self.stopping = False
        self.thread = threading.Thread(target=self.serve, daemon=True)
        self.thread.start()

    def serve(self):
        while not self.stopping:
            try:
                connection, _ = self.server.accept()
            except OSError:
                return
            with connection:
                line = connection.makefile("rb").readline()
                text = json.loads(line)["text"]
                self.seen.append(text)
                time.sleep(self.delay(text))
                answer = self.answer(text)
                if answer is None:
                    continue
                if isinstance(answer, list):
                    try:
                        for seconds, piece in answer:
                            time.sleep(seconds)
                            connection.sendall(piece)
                    except OSError:
                        pass
                    continue
                payload = answer if isinstance(answer, bytes) else json.dumps(answer).encode() + b"\n"
                try:
                    connection.sendall(payload)
                except OSError:
                    pass

    def close(self):
        self.stopping = True
        # A shutdown wakes the thread blocked in accept; a close alone does not.
        try:
            self.server.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass
        self.server.close()
        self.thread.join(5)


def answered(request, **extra):
    close = {"kind": "answered", "text": "reply to " + request.split("\n")[0], "run": "r-1", "turn": "t-1"}
    close.update(extra)
    return close


class Driver(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.dir = self.folder.name
        self.gate = None

    def tearDown(self):
        if self.gate:
            self.gate.close()

    def prompts(self, lines):
        path = os.path.join(self.dir, "prompts.jsonl")
        with open(path, "w", encoding="utf-8") as f:
            for line in lines:
                f.write(json.dumps(line) + "\n")
        return path

    def stub(self, answer=answered, delay=lambda text: 0):
        self.gate = Gate(self.dir, answer, delay)
        return self.gate.path

    def run_drive(self, *args, timeout=30):
        result = subprocess.run([sys.executable, "-I", "-B", DRIVE, *args], capture_output=True,
                                text=True, timeout=timeout)
        lines = [json.loads(line) for line in result.stdout.splitlines()]
        return result.returncode, lines, result.stderr

    def send(self, prompts, *more, config="1", budget="1024", card="0"):
        return self.run_drive("send", "an-agent", "--prompts", prompts, "--config", config,
                              "--budget", budget, "--card", card, "--socket", self.gate.path, *more)

    def test_each_task_is_sent_once_as_its_user_text_and_answered_in_the_stock_names(self):
        tasks = [task(1, i) for i in range(4)] + [task(2, 9)]
        tasks[2]["messages"][0]["content"] = "  na\u00efve \u2603\n```\n\tcode\n```\n"
        prompts = self.prompts(tasks)
        self.stub()
        status, lines, said = self.send(prompts)
        self.assertEqual(status, 0, said)
        self.assertEqual(self.gate.seen, [t["messages"][0]["content"] for t in tasks[:4]])
        self.assertEqual([line["task_id"] for line in lines], ["T/0", "T/1", "T/2", "T/3"])
        for line, sent in zip(lines, tasks):
            self.assertEqual(set(line), FIELDS)
            self.assertEqual(line["content"], "reply to " + sent["messages"][0]["content"].split("\n")[0])
            self.assertEqual(line["answer"], line["content"])
            self.assertEqual((line["reason"], line["stop_type"], line["truncated"], line["failed"]),
                             (None, "eos", False, False))
            self.assertEqual((line["card"], line["budget"], line["config"], line["thinking_chars"]),
                             (0, 1024, 1, 0))
            self.assertEqual(line["prompt_sha256"], sent["prompt_sha256"])
            self.assertEqual(line["gate"], {"kind": "answered", "run": "r-1", "turn": "t-1"})
        self.assertIn("4 tasks, 0 done, 4 to send; 632 seconds a turn", said)

    def test_the_answer_is_the_gate_s_text_to_the_byte(self):
        # White space at both ends, inner newlines and tabs, a carriage return and
        # non-ASCII text, all kept: the scorer reads answer as the model wrote it.
        text = " \n\t```python\r\ndef f():\n    return '\u00e9'\n```\n\n  \t"
        prompts = self.prompts([task(1, 0)])
        self.stub(lambda request: answered(request, text=text))
        status, lines, said = self.send(prompts)
        self.assertEqual(status, 0, said)
        self.assertEqual(lines[0]["answer"].encode(), text.encode())
        self.assertEqual(lines[0]["content"].encode(), text.encode())
        self.assertEqual(lines[0]["reason"], None)

    def test_the_bound_s_default_follows_the_budget(self):
        prompts = self.prompts([task(3, 0)])
        self.stub()
        status, lines, said = self.send(prompts, config="3", budget="1280")
        self.assertEqual(status, 0, said)
        self.assertIn("760 seconds a turn", said)
        status, lines, said = self.send(prompts, "--bound", "45", config="3", budget="1280")
        self.assertIn("45 seconds a turn", said)

    def test_a_share_takes_every_mth_task_in_file_order(self):
        prompts = self.prompts([task(3, i) for i in range(5)])
        self.stub()
        status, lines, said = self.send(prompts, "--share", "1/2", config="3", card="1")
        self.assertEqual(status, 0, said)
        self.assertEqual([line["task_id"] for line in lines], ["T/1", "T/3"])
        self.assertTrue(all(line["card"] == 1 for line in lines))

    def test_a_cut_answer_is_scored_from_what_it_holds_and_a_blank_one_is_empty(self):
        prompts = self.prompts([task(1, i) for i in range(4)])
        finishes = {"request 0": {"finish": "length"}, "request 1": {"finish": "capacity"},
                    "request 2": {"text": "  \n"}, "request 3": {"text": "", "finish": "length"}}
        self.stub(lambda text: answered(text, **finishes[text.split("\n")[0]]))
        status, lines, said = self.send(prompts)
        self.assertEqual(status, 0, said)
        got = [(l["reason"], l["stop_type"], l["truncated"], l["failed"]) for l in lines]
        self.assertEqual(got, [("stop_limit", "limit", True, False),
                               ("stop_capacity", "capacity", True, False),
                               ("empty", "eos", False, True),
                               ("empty", "limit", True, True)])
        self.assertEqual(lines[0]["answer"], "reply to request 0")

    def test_an_ended_close_is_a_failed_line_with_an_empty_answer(self):
        prompts = self.prompts([task(1, 0)])
        self.stub(lambda text: {"kind": "ended", "run": "r", "turn": "t"})
        status, lines, said = self.send(prompts)
        self.assertEqual(status, 0, said)
        self.assertEqual([(l["reason"], l["answer"], l["failed"], l["gate"]) for l in lines],
                         [("gate_ended", "", True, {"kind": "ended", "run": "r", "turn": "t"})])

    def test_a_stopped_or_refused_turn_stops_the_run_with_status_4_and_a_resume_sends_it_again(self):
        for close in ({"kind": "stopped", "reason": "refused by the loop", "run": "r", "turn": "t"},
                      {"kind": "refused", "reason": "not loaded"}):
            prompts = self.prompts([task(1, i) for i in range(3)])
            self.stub(lambda text, close=close: close if text.startswith("request 1") else answered(text))
            status, lines, said = self.send(prompts)
            self.assertEqual(status, 4, said)
            self.assertEqual([line["task_id"] for line in lines], ["T/0"])
            self.assertIn("the agent %s T/1" % close["kind"], said)
            self.gate.close()
            os.unlink(self.gate.path)
            done = os.path.join(self.dir, "replies.c1.card0.jsonl")
            with open(done, "w", encoding="utf-8") as f:
                f.write("".join(json.dumps(line) + "\n" for line in lines))
            self.stub()
            status, lines, said = self.send(prompts, "--done", done)
            self.assertEqual(status, 0, said)
            self.assertEqual([line["task_id"] for line in lines], ["T/1", "T/2"])
            self.gate.close()
            os.unlink(self.gate.path)
            self.gate = None

    def test_tasks_in_a_done_file_are_not_sent_again(self):
        prompts = self.prompts([task(1, i) for i in range(4)])
        done = os.path.join(self.dir, "replies.card0.jsonl")
        with open(done, "w", encoding="utf-8") as f:
            f.write(json.dumps(card_line(0)) + "\n" + json.dumps(card_line(2)) + "\n")
        absent = os.path.join(self.dir, "not-yet.jsonl")
        self.stub()
        status, lines, said = self.send(prompts, "--done", done, "--done", absent)
        self.assertEqual(status, 0, said)
        self.assertEqual([line["task_id"] for line in lines], ["T/1", "T/3"])
        self.assertEqual(len(self.gate.seen), 2)
        self.assertIn("4 tasks, 2 done, 2 to send", said)

    def test_a_done_file_naming_another_configuration_s_task_refuses_before_any_send(self):
        prompts = self.prompts([task(1, i) for i in range(2)])
        done = os.path.join(self.dir, "replies.card0.jsonl")
        with open(done, "w", encoding="utf-8") as f:
            f.write(json.dumps({"task_id": "T/7", "config": 1}) + "\n")
        self.stub()
        status, lines, said = self.send(prompts, "--done", done)
        self.assertEqual((status, lines, self.gate.seen), (2, [], []))
        self.assertIn("T/7", said)

    def test_a_done_file_of_another_configuration_refuses_before_any_send(self):
        # Task ids repeat across configurations, so a card file of configuration 1
        # would otherwise mark every task of configuration 3 done.
        prompts = self.prompts([task(1, i) for i in range(2)] + [task(3, i) for i in range(2)])
        done = os.path.join(self.dir, "replies.c1.card0.jsonl")
        with open(done, "w", encoding="utf-8") as f:
            f.write(json.dumps({"task_id": "T/0", "config": 1}) + "\n")
        self.stub()
        status, lines, said = self.send(prompts, "--done", done, config="3", budget="1280")
        self.assertEqual((status, lines, self.gate.seen), (2, [], []))
        self.assertIn("a line of configuration 1, not 3", said)

    def test_a_done_line_of_another_budget_or_prompt_or_none_refuses_before_any_send(self):
        # A resume at another budget, or after the prompts file changed, would otherwise
        # run the rest of the share and leave merge to refuse the mixed set at the end.
        prompts = self.prompts([task(1, i) for i in range(2)])
        done = os.path.join(self.dir, "replies.c1.card0.jsonl")
        cases = {"was sent with budget 1280": card_line(0, budget=1280),
                 "was sent with budget None": without(card_line(0), "budget"),
                 "was sent with budget True": card_line(0, budget=True),
                 "carries prompt_sha256": card_line(0, prompt_sha256="%064x" % 7),
                 "is not a string": card_line(0, task_id=["T/0"])}
        self.stub()
        for said_part, line in cases.items():
            with open(done, "w", encoding="utf-8") as f:
                f.write(json.dumps(line) + "\n")
            status, lines, said = self.send(prompts, "--done", done)
            self.assertEqual((status, lines), (2, []), said_part)
            self.assertIn(said_part, said)
            self.assertNotIn("Traceback", said)
        self.assertEqual(self.gate.seen, [])

    def test_each_line_carries_the_sha256_of_the_text_the_gate_received(self):
        # Non-ASCII text, an escaped pair of surrogates, a control character and a
        # carriage return: the hash is of the text as decoded, never of its JSON.
        tasks = [task(1, 0, content="na\u00efve \u2603 \U0001f600\u0001 \"q\" \\ \r\n\t"),
                 task(1, 1), task(1, 2)]
        self.assertIn("\\ud83d\\ude00", json.dumps(tasks[0]))
        prompts = self.prompts(tasks)
        self.stub(lambda text: b"no close\n" if text.startswith("request 2") else answered(text))
        status, lines, said = self.send(prompts)
        self.assertEqual(status, 1, said)
        self.assertEqual(self.gate.seen, [t["messages"][0]["content"] for t in tasks])
        self.assertEqual([line["reason"] for line in lines], [None, None, "gate_unreadable"])
        self.assertEqual([line["sent_sha256"] for line in lines],
                         [digest(text) for text in self.gate.seen])

    def same_text_warnings(self, said):
        return [line.split(" send the same text")[0] for line in said.splitlines()
                if " send the same text" in line]

    def test_tasks_of_one_text_are_named_and_every_task_is_sent_and_answered(self):
        texts = ["one", "same", "two", "same", "same", "pair", "pair"]
        prompts = self.prompts([task(1, i, content=text) for i, text in enumerate(texts)]
                               + [task(3, 9, content="one")])
        self.stub(lambda text: answered(text, turn="t-%d" % len(self.gate.seen)))
        status, lines, said = self.send(prompts)
        self.assertEqual(status, 0, said)
        self.assertEqual(self.gate.seen, texts)
        self.assertEqual([line["task_id"] for line in lines], ["T/%d" % i for i in range(7)])
        self.assertEqual([line["sent_sha256"] for line in lines], [digest(text) for text in texts])
        self.assertEqual([(line["gate"]["run"], line["gate"]["turn"]) for line in lines],
                         [("r-1", "t-%d" % n) for n in range(1, 8)])
        # One line for each group, naming every task of it, and T/0 and T/2 in none.
        self.assertEqual(self.same_text_warnings(said), ["send: warning: T/1 and T/3 and T/4",
                                                         "send: warning: T/5 and T/6"])

    def test_the_same_text_warning_comes_before_the_first_send(self):
        prompts = self.prompts([task(1, 0, content="same"), task(1, 1, content="same")])
        self.stub(lambda text: None)
        status, lines, said = self.send(prompts)
        self.assertEqual((status, lines, self.gate.seen), (1, [], ["same"]), said)
        self.assertEqual(self.same_text_warnings(said), ["send: warning: T/0 and T/1"])

    def test_the_same_text_warning_covers_every_share_and_the_done_tasks(self):
        prompts = self.prompts([task(1, 0), task(1, 1, content="same"), task(1, 2),
                                task(1, 3, content="same")])
        done = os.path.join(self.dir, "replies.c1.card0.jsonl")
        with open(done, "w", encoding="utf-8") as f:
            f.write(json.dumps(card_line(1)) + "\n")
        self.stub()
        for more, sent in ((("--share", "0/2"), ["T/0", "T/2"]), (("--share", "3/4"), ["T/3"]),
                           (("--done", done), ["T/0", "T/2", "T/3"])):
            status, lines, said = self.send(prompts, *more)
            self.assertEqual((status, [line["task_id"] for line in lines]), (0, sent), said)
            self.assertEqual(self.same_text_warnings(said), ["send: warning: T/1 and T/3"], more)

    def test_distinct_texts_warn_nothing(self):
        # Another configuration's task of the same text is another run's.
        prompts = self.prompts([task(1, 0), task(1, 1), task(3, 0)])
        self.stub()
        status, lines, said = self.send(prompts)
        self.assertEqual((status, len(lines)), (0, 2), said)
        self.assertNotIn("warning", said)

    def test_a_task_written_unsent_has_a_null_digest_and_is_in_no_same_text_warning(self):
        prompts = self.prompts([task(1, 0, content="same"), task(1, 1, content="same", n_prompt=9000)])
        self.stub()
        status, lines, said = self.send(prompts)
        self.assertEqual(status, 0, said)
        self.assertEqual([(l["reason"], l["sent_sha256"]) for l in lines],
                         [(None, digest("same")), ("too_long", None)])
        self.assertIsNone(lines[1]["gate"])
        self.assertEqual(self.gate.seen, ["same"])
        self.assertNotIn("warning", said)
        # What the done lines say was sent holds, whatever this run's --context says.
        done = os.path.join(self.dir, "replies.c1.card0.jsonl")
        with open(done, "w", encoding="utf-8") as f:
            f.write("".join(json.dumps(line) + "\n" for line in lines))
        status, lines, said = self.send(prompts, "--done", done, "--context", "20000")
        self.assertEqual((status, lines), (0, []), said)
        self.assertNotIn("warning", said)
        with open(done, "w", encoding="utf-8") as f:
            f.write(json.dumps(card_line(1, reason=None)) + "\n")
        status, lines, said = self.send(prompts, "--done", done)
        self.assertEqual((status, len(lines)), (0, 1), said)
        self.assertEqual(self.same_text_warnings(said), ["send: warning: T/0 and T/1"])

    def test_a_task_that_any_done_line_says_was_sent_is_in_the_same_text_warning(self):
        # One line says T/1 was sent and one that it was not, in either order of the files.
        prompts = self.prompts([task(1, 0, content="same"), task(1, 1, content="same", n_prompt=9000)])
        files = []
        for name, line in (("sent", card_line(1)), ("unsent", card_line(1, reason="too_long"))):
            files.append(os.path.join(self.dir, "done.%s.jsonl" % name))
            with open(files[-1], "w", encoding="utf-8") as f:
                f.write(json.dumps(line) + "\n")
        self.stub()
        for order in (files, files[::-1], files[1:] * 2):
            status, lines, said = self.send(prompts, "--done", order[0], "--done", order[1])
            self.assertEqual((status, [line["task_id"] for line in lines]), (0, ["T/0"]), said)
            self.assertEqual(self.same_text_warnings(said),
                             ["send: warning: T/0 and T/1"] if files[0] in order else [], order)

    def test_a_too_long_task_with_no_utf8_form_refuses_nothing(self):
        prompts = self.prompts([task(1, 0), task(1, 1, content="ab\ud83d", n_prompt=9000)])
        self.stub()
        status, lines, said = self.send(prompts)
        self.assertEqual((status, [(l["task_id"], l["reason"]) for l in lines]),
                         (0, [("T/0", None), ("T/1", "too_long")]), said)

    def test_a_text_with_no_utf8_form_refuses_before_any_send(self):
        prompts = self.prompts([task(1, 0), task(1, 1, content="ab\ud83d")])
        self.stub()
        status, lines, said = self.send(prompts)
        self.assertEqual((status, lines, self.gate.seen), (2, [], []))
        self.assertIn("T/1: its text has no UTF-8 form: a lone surrogate at character 2", said)
        self.assertNotIn("Traceback", said)

    def test_a_resume_keeps_lines_from_before_the_digest_and_says_so(self):
        prompts = self.prompts([task(1, i) for i in range(3)])
        done = os.path.join(self.dir, "replies.c1.card0.jsonl")
        text = "request 1\n```\nx\n```\n"
        with open(done, "w", encoding="utf-8") as f:
            f.write(json.dumps(card_line(0)) + "\n"
                    + json.dumps(card_line(1, sent_sha256=digest(text))) + "\n")
        self.stub()
        status, lines, said = self.send(prompts, "--done", done)
        self.assertEqual(status, 0, said)
        self.assertEqual([line["task_id"] for line in lines], ["T/2"])
        self.assertIn("send: 1 lines carry no sent_sha256", said)
        with open(done, "w", encoding="utf-8") as f:
            f.write(json.dumps(card_line(1, sent_sha256=digest(text))) + "\n")
        status, lines, said = self.send(prompts, "--done", done)
        self.assertEqual(status, 0, said)
        self.assertNotIn("carry no sent_sha256", said)

    def test_a_done_line_whose_digest_is_not_its_text_s_refuses_before_any_send(self):
        prompts = self.prompts([task(1, i) for i in range(2)])
        done = os.path.join(self.dir, "replies.c1.card0.jsonl")
        right = digest("request 0\n```\nx\n```\n")
        self.stub()
        for line in (card_line(0, sent_sha256=digest("another")), card_line(0, sent_sha256=None),
                     card_line(0, sent_sha256=right.upper()),
                     card_line(0, sent_sha256=right, reason="too_long")):
            with open(done, "w", encoding="utf-8") as f:
                f.write(json.dumps(line) + "\n")
            status, lines, said = self.send(prompts, "--done", done)
            self.assertEqual((status, lines, self.gate.seen), (2, [], []), line)
            self.assertIn("T/0 carries sent_sha256", said)

    def test_a_file_that_is_not_utf8_refuses_with_status_2(self):
        good = self.prompts([task(1, 0)])
        bad = os.path.join(self.dir, "bad.jsonl")
        with open(bad, "wb") as f:
            f.write(b'{"task_id": "T/0", "config": 1, "x": "\xff"}\n')
        self.stub()
        for args in (("send", "an-agent", "--prompts", bad, "--config", "1", "--budget", "1024",
                      "--card", "0", "--socket", self.gate.path),
                     ("send", "an-agent", "--prompts", good, "--config", "1", "--budget", "1024",
                      "--card", "0", "--socket", self.gate.path, "--done", bad),
                     ("merge", "--prompts", good, "--config", "1", bad)):
            status, lines, said = self.run_drive(*args)
            self.assertEqual((status, lines), (2, []), args[0])
            self.assertIn("is not UTF-8", said)
            self.assertNotIn("Traceback", said)
        self.assertEqual(self.gate.seen, [])

    def test_a_done_file_that_cannot_be_read_refuses_rather_than_reading_as_absent(self):
        prompts = self.prompts([task(1, 0)])
        done = os.path.join(self.dir, "replies.c1.card0.jsonl")
        with open(done, "w", encoding="utf-8") as f:
            f.write(json.dumps({"task_id": "T/0", "config": 1}) + "\n")
        os.chmod(done, 0)
        self.addCleanup(os.chmod, done, 0o600)
        if os.access(done, os.R_OK):
            self.skipTest("this uid reads a file of mode 0")
        self.stub()
        status, lines, said = self.send(prompts, "--done", done)
        self.assertEqual((status, lines, self.gate.seen), (2, [], []))
        self.assertIn("cannot read", said)

    def test_a_turn_past_the_bound_stops_the_run_with_status_3_and_earlier_lines_stand(self):
        prompts = self.prompts([task(1, i) for i in range(3)])
        self.stub(delay=lambda text: 3 if text.startswith("request 1") else 0)
        status, lines, said = self.send(prompts, "--bound", "1")
        self.assertEqual(status, 3, said)
        self.assertEqual([line["task_id"] for line in lines], ["T/0"])
        self.assertIn("T/1: no answer within 1 seconds", said)

    def test_an_answer_in_pieces_is_read_whole(self):
        close = json.dumps({"kind": "answered", "text": "one\ntwo", "run": "r", "turn": "t"})
        pieces = [(0.05, close[i:i + 7].encode()) for i in range(0, len(close), 7)]
        pieces.append((0.05, b"\n"))
        prompts = self.prompts([task(1, 0)])
        self.stub(lambda text: pieces)
        status, lines, said = self.send(prompts, "--bound", "20")
        self.assertEqual(status, 0, said)
        self.assertEqual([l["answer"] for l in lines], ["one\ntwo"])

    def test_the_bound_holds_the_whole_turn_not_each_read(self):
        # Each piece comes well inside the bound, and the whole answer well past it: a
        # bound on each read would wait for all of it, and a hung turn could trickle on.
        close = json.dumps({"kind": "answered", "text": "late", "run": "r", "turn": "t"}) + "\n"
        pieces = [(0.5, close[i:i + 6].encode()) for i in range(0, len(close), 6)]
        self.assertGreater(0.5 * len(pieces), 4)
        prompts = self.prompts([task(1, 0), task(1, 1)])
        self.stub(lambda text: pieces if text.startswith("request 1") else answered(text))
        started = time.monotonic()
        status, lines, said = self.send(prompts, "--bound", "2")
        self.assertEqual(status, 3, said)
        self.assertLess(time.monotonic() - started, 4)
        self.assertEqual([line["task_id"] for line in lines], ["T/0"])
        self.assertIn("T/1: no answer within 2 seconds", said)

    def test_a_gate_that_closes_unanswered_exits_1_and_earlier_lines_stand(self):
        prompts = self.prompts([task(1, i) for i in range(3)])
        self.stub(lambda text: None if text.startswith("request 1") else answered(text))
        status, lines, said = self.send(prompts)
        self.assertEqual(status, 1, said)
        self.assertEqual([line["task_id"] for line in lines], ["T/0"])
        self.assertIn("T/1: the gate closed without an answer", said)

    def test_an_answer_the_driver_cannot_read_writes_its_line_and_exits_1(self):
        # The turn ran, so it gets a line and a resume does not run it again.
        for raw, said_part in ((b'{"kind": "spoken"}\n', "not a close"),
                               (b'{"kind": "answered", "text": "x", "finish": "stop"}\n', "unknown finish"),
                               (b'{"kind": "answered"}\n', "carries no text"),
                               (b'{"kind": ["answered"]}\n', "not a close"),
                               (b'{"kind": {"answered": 1}}\n', "not a close")):
            prompts = self.prompts([task(1, 0), task(1, 1)])
            self.stub(lambda text, raw=raw: raw)
            status, lines, said = self.send(prompts)
            self.assertEqual(status, 1, said)
            self.assertEqual([(l["task_id"], l["reason"], l["failed"], l["gate"]) for l in lines],
                             [("T/0", "gate_unreadable", True, {"raw": raw.decode()})])
            self.assertIn(said_part, said)
            self.assertEqual(len(self.gate.seen), 1)
            self.gate.close()
            os.unlink(self.gate.path)
            self.gate = None

    def test_an_unreadable_answer_keeps_the_run_and_turn_it_names(self):
        for close, kept in (
                ({"kind": "answered", "run": "r", "turn": "t-4"}, {"run": "r", "turn": "t-4"}),
                ({"kind": "answered", "text": "x", "finish": "stop", "run": "r", "turn": "t"},
                 {"run": "r", "turn": "t"}),
                ({"kind": "spoken", "run": "r", "turn": 4}, {"run": "r"}),
                ({"run": None, "turn": ["t"]}, {}),
                (["run", "turn"], {})):
            prompts = self.prompts([task(1, 0)])
            raw = json.dumps(close) + "\n"
            self.stub(lambda text, raw=raw: raw.encode())
            status, lines, said = self.send(prompts)
            self.assertEqual(status, 1, said)
            self.assertEqual([(l["reason"], l["gate"]) for l in lines],
                             [("gate_unreadable", dict(kept, raw=raw))])
            self.assertNotIn("Traceback", said)
            self.gate.close()
            os.unlink(self.gate.path)
            self.gate = None

    def unjoined(self, said):
        return [line for line in said.splitlines() if "names no run and turn" in line
                or "carry no gate.run and gate.turn" in line]

    def test_a_close_without_its_run_and_turn_is_warned_of_and_counted(self):
        closes = [{"run": "r", "turn": "t-1"}, {}, {"run": "r"}, {"turn": "t-4"},
                  {"run": 7, "turn": "t-5"}, {"run": "r", "turn": None}]
        prompts = self.prompts([task(1, i) for i in range(len(closes) + 1)])

        def answer(text):
            index = int(text.split()[1])
            if index == len(closes):
                return {"kind": "ended"}
            return dict({"kind": "answered", "text": "x"}, **closes[index])

        self.stub(answer)
        status, lines, said = self.send(prompts)
        self.assertEqual(status, 0, said)
        # Every line stands, its answer kept and the close as the gate wrote it.
        self.assertEqual([line["gate"] for line in lines],
                         [dict(close, kind="answered") for close in closes] + [{"kind": "ended"}])
        self.assertEqual([line["reason"] for line in lines], [None] * 6 + ["gate_ended"])
        warned = self.unjoined(said)
        self.assertEqual([line.split(":")[2].strip() for line in warned[:-1]],
                         ["T/%d" % i for i in range(1, 7)], said)
        self.assertEqual(warned[-1], "send: warning: 6 lines of this run carry no gate.run and gate.turn")

    def test_the_count_of_unjoined_lines_is_said_when_the_run_stops_early(self):
        prompts = self.prompts([task(1, i) for i in range(3)])
        self.stub(lambda text: {"kind": "stopped", "reason": "x"} if text.startswith("request 1")
                  else {"kind": "answered", "text": "x"})
        status, lines, said = self.send(prompts)
        self.assertEqual((status, len(lines)), (4, 1), said)
        self.assertEqual(self.unjoined(said)[-1],
                         "send: warning: 1 lines of this run carry no gate.run and gate.turn")

    def test_a_whole_run_whose_closes_name_their_turns_warns_nothing(self):
        prompts = self.prompts([task(1, 0), task(1, 1, n_prompt=8000)])
        self.stub()
        status, lines, said = self.send(prompts)
        self.assertEqual((status, [line["reason"] for line in lines]), (0, [None, "too_long"]), said)
        self.assertNotIn("warning", said)

    def test_a_task_two_done_lines_name_is_warned_of_and_not_sent(self):
        prompts = self.prompts([task(1, i) for i in range(3)])
        files = []
        for number, indexes in enumerate(((0, 1), (1,))):
            files.append(os.path.join(self.dir, "done.%d.jsonl" % number))
            with open(files[-1], "w", encoding="utf-8") as f:
                f.write("".join(json.dumps(card_line(i)) + "\n" for i in indexes))
        self.stub()
        status, lines, said = self.send(prompts, "--done", files[0], "--done", files[1])
        self.assertEqual((status, [line["task_id"] for line in lines]), (0, ["T/2"]), said)
        self.assertEqual([line for line in said.splitlines() if "named before" in line],
                         ["send: warning: %s names T/1, which a done line named before: merge "
                          "refuses a task named twice" % files[1]])

    def test_a_lone_surrogate_in_another_share_refuses_this_one(self):
        prompts = self.prompts([task(1, 0), task(1, 1, content="\ud800")])
        self.stub()
        status, lines, said = self.send(prompts, "--share", "0/2")
        self.assertEqual((status, lines, self.gate.seen), (2, [], []), said)
        self.assertIn("T/1: its text has no UTF-8 form", said)

    def test_no_gate_exits_1(self):
        prompts = self.prompts([task(1, 0)])
        self.stub()
        self.gate.close()
        os.unlink(self.gate.path)
        status, lines, said = self.send(prompts)
        self.assertEqual((status, lines), (1, []))
        self.assertIn("T/0: no gate at", said)

    def test_a_connect_that_fails_otherwise_exits_1_naming_the_task(self):
        # A socket path past the kernel's limit fails connect with an OSError of no
        # named kind, which once ended in a traceback.
        prompts = self.prompts([task(1, 0)])
        self.stub()
        long_path = os.path.join(self.dir, "x" * 200)
        status, lines, said = self.run_drive("send", "an-agent", "--prompts", prompts, "--config",
                                             "1", "--budget", "1024", "--card", "0", "--socket",
                                             long_path)
        self.assertEqual((status, lines), (1, []), said)
        self.assertIn("T/0: cannot reach the gate at", said)
        self.assertNotIn("Traceback", said)

    def test_a_thinking_on_configuration_refuses_before_any_send(self):
        prompts = self.prompts([task(2, 0), task(1, 1)])
        self.stub()
        for config in ("2", "4", "6"):
            status, lines, said = self.send(prompts, config=config)
            self.assertEqual((status, lines), (2, []))
            self.assertIn("thinking on", said)
        self.assertEqual(self.gate.seen, [])

    def test_a_task_too_long_for_the_context_is_written_unsent(self):
        prompts = self.prompts([task(5, 0, n_prompt=6912), task(5, 1, n_prompt=6913)])
        self.stub()
        status, lines, said = self.send(prompts, config="5", budget="1280")
        self.assertEqual(status, 0, said)
        self.assertEqual([(l["task_id"], l["reason"], l["failed"]) for l in lines],
                         [("T/0", None, False), ("T/1", "too_long", True)])
        self.assertEqual(len(self.gate.seen), 1)

    def test_a_task_too_long_is_written_unsent_even_past_the_line_bound(self):
        prompts = self.prompts([task(1, 0), task(1, 1, content="x" * 48_900, n_prompt=9000)])
        self.stub()
        status, lines, said = self.send(prompts)
        self.assertEqual(status, 0, said)
        self.assertEqual([(l["task_id"], l["reason"]) for l in lines], [("T/0", None), ("T/1", "too_long")])

    def test_a_request_past_the_gate_s_line_bound_refuses_before_any_send(self):
        prompts = self.prompts([task(1, 0), task(1, 1, content="x" * 48_900)])
        self.stub()
        status, lines, said = self.send(prompts)
        self.assertEqual((status, lines, self.gate.seen), (2, [], []))
        self.assertIn("past the gate's bound of 48894", said)

    def test_usage_errors_send_nothing(self):
        prompts = self.prompts([task(1, 0)])
        self.stub()
        for extra in (["--share", "2/2"], ["--share", "x"], ["--bound", "0"], ["--colour", "red"]):
            status, lines, said = self.send(prompts, *extra)
            self.assertEqual((status, lines), (2, []), extra)
        status, _, said = self.run_drive("send", "an/agent", "--prompts", prompts, "--config", "1",
                                         "--budget", "1", "--card", "0", "--socket", self.gate.path)
        self.assertEqual(status, 2)
        self.assertEqual(self.gate.seen, [])

    def card_files(self, groups):
        paths = []
        for number, lines in enumerate(groups):
            path = os.path.join(self.dir, "replies.card%d.jsonl" % number)
            with open(path, "w", encoding="utf-8") as f:
                for line in lines:
                    f.write(json.dumps(line, sort_keys=True) + "\n")
            paths.append(path)
        return paths

    def test_merge_writes_every_task_once_sorted_by_task_id(self):
        prompts = self.prompts([task(1, i) for i in (3, 1, 2, 10)])
        cards = self.card_files([[card_line(3), card_line(2)], [card_line(1), card_line(10)]])
        status, lines, said = self.run_drive("merge", "--prompts", prompts, "--config", "1", *cards)
        self.assertEqual(status, 0, said)
        self.assertEqual([line["task_id"] for line in lines], ["T/1", "T/10", "T/2", "T/3"])

    def test_merge_carries_the_digest_and_leaves_a_line_without_one_as_it_is(self):
        prompts = self.prompts([task(1, 0, content="caf\u00e9"), task(1, 1), task(1, 2, content="x")])
        group = [card_line(0, sent_sha256=digest("caf\u00e9")), card_line(1),
                 card_line(2, sent_sha256=None, reason="too_long")]
        status, lines, said = self.run_drive("merge", "--prompts", prompts, "--config", "1",
                                             *self.card_files([group]))
        self.assertEqual(status, 0, said)
        self.assertEqual(lines, group)
        self.assertIn("merge: 1 lines carry no sent_sha256", said)

    def test_merge_refuses_a_task_twice_missing_foreign_of_another_configuration_or_unlike(self):
        prompts = self.prompts([task(1, i) for i in range(2)])
        cases = {
            "a second time": [[card_line(0)], [card_line(0), card_line(1)]],
            "have no line": [[card_line(0)]],
            "no task of configuration": [[card_line(0), card_line(1), card_line(9)]],
            "a line of configuration": [[card_line(0), card_line(1, config=3)]],
            "carries prompt_sha256": [[card_line(0)], [card_line(1, prompt_sha256="%064x" % 7)]],
            "carries sent_sha256": [[card_line(0)], [card_line(1, sent_sha256=digest("another"))]],
            "was sent with budget 1280": [[card_line(0)], [card_line(1, budget=1280)]],
            "carries budget None": [[card_line(0, budget=None)], [card_line(1)]],
            "carries budget 0": [[card_line(0)], [card_line(1, budget=0)]],
            "carries budget '1024'": [[card_line(0)], [card_line(1, budget="1024")]],
            "carries budget True": [[card_line(0, budget=True)], [card_line(1)]],
            "is not a string": [[card_line(0)], [card_line(1, task_id=["T/1"])]],
        }
        # A first line with no budget once left the budget unset, so the next line's
        # budget stood in for it and the two merged.
        status, lines, said = self.run_drive(
            "merge", "--prompts", prompts, "--config", "1",
            *self.card_files([[without(card_line(0), "budget")], [card_line(1)]]))
        self.assertEqual((status, lines), (2, []), said)
        self.assertIn("carries budget None", said)
        for said_part, groups in cases.items():
            status, lines, said = self.run_drive("merge", "--prompts", prompts, "--config", "1",
                                                 *self.card_files(groups))
            self.assertEqual((status, lines), (2, []), said_part)
            self.assertIn(said_part, said)
            self.assertNotIn("Traceback", said)


if __name__ == "__main__":
    unittest.main(verbosity=2)
