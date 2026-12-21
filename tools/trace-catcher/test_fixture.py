#!/usr/bin/env python3
"""The fixture format's own tests, with no service: every line kept regenerates
byte for byte, a pattern run of 8 MiB keeps a few hundred bytes, and a fixture whose
segments do not regenerate the line it names is refused.

Run: `python3 tools/trace-catcher/test_fixture.py`. Standard library alone.
"""

import hashlib
import json
import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import fixture  # noqa: E402


class Clock:
    def __init__(self):
        self.now = 100.0

    def __call__(self):
        return self.now


class Pattern(unittest.TestCase):
    def test_the_rule(self):
        self.assertEqual(fixture.pattern(20), b"0123456789abcdef0123")
        self.assertEqual(fixture.pattern(5, phase=14), b"ef012")
        self.assertEqual(fixture.pattern(0), b"")
        self.assertEqual(len(fixture.pattern(8 * 1024 * 1024 + 3, phase=7)), 8 * 1024 * 1024 + 3)


class Segments(unittest.TestCase):
    def test_a_byte_that_starts_no_run_costs_a_short_compare(self):
        """Bytes of the pattern's alphabet that start no run are not each met
        with a 64 KiB pattern (CodeRabbit on #844). Perturbation: compare a
        64 KiB block from the start, and the bytes asked pass 64 a byte."""
        asked = []
        real = fixture.pattern

        def counting(n, phase=0):
            asked.append(n)
            return real(n, phase)

        fixture.pattern = counting
        try:
            data = b"a" * 262144
            self.assertEqual(fixture.decode(fixture.encode(data)), data)
        finally:
            fixture.pattern = real
        self.assertLess(sum(asked), 64 * len(data))

    def round_trip(self, data):
        segs = fixture.encode(data)
        self.assertEqual(fixture.decode(segs), data)
        return segs

    def test_short_and_odd_lines_kept_whole(self):
        for data in (b"", b"\n", b'{"n":1}\n', bytes(range(256)), b"0123456789abcdef" * 10):
            with self.subTest(data=data[:20]):
                segs = self.round_trip(data)
                self.assertTrue(all("b64" in s for s in segs))

    def test_an_8_mib_emission_keeps_its_frame_and_its_length(self):
        head = b'{"n":9,"prev":"%s","event":{"kind":"model.output","emission":"' % (b"c" * 64)
        body = fixture.pattern(8 * 1024 * 1024, phase=3)
        data = head + body + b'"}}\n'
        segs = self.round_trip(data)
        self.assertEqual([s.get("pattern") for s in segs if "pattern" in s], [len(body)])
        self.assertLess(len(json.dumps(segs)), 1024)

    def test_runs_below_the_minimum_stay_bytes(self):
        data = b"x" + fixture.pattern(fixture.RUN_MIN - 1) + b"y"
        self.assertFalse(any("pattern" in s for s in self.round_trip(data)))
        data = b"x" + fixture.pattern(fixture.RUN_MIN) + b"y"
        self.assertTrue(any("pattern" in s for s in self.round_trip(data)))

    def test_two_runs_and_a_break_inside_one(self):
        run = fixture.pattern(70000)
        broken = run[:50000] + b"Z" + run[50001:]
        data = b"a" + run + b"," + run + b"b" + broken
        segs = self.round_trip(data)
        self.assertEqual(sum(1 for s in segs if "pattern" in s), 4)


class Recorder(unittest.TestCase):
    def test_a_row_written_and_read_back(self):
        clock = Clock()
        rec = fixture.Recorder("E01", "from_1_replays_then_live", "1132-1139, 1450", clock=clock)
        rec.header["instance"] = "0123456789abcdef"
        rec.header["stand_ins"] = {"libcuda.so.1": "a" * 64}
        rec.header["kernel"] = "7.3.9-300.fc45.x86_64"
        rec.event("c1", "connect")
        clock.now += 0.25
        rec.bytes("c1", "send", b'{"from":{"n":1}}\n')
        big = b'{"n":3,"prev":"%s","event":{"e":"' % (b"0" * 64) + fixture.pattern(100000) + b'"}}\n'
        rec.bytes("c1", "recv", big)
        rec.note("a remark")
        clock.now += 1
        rec.event("c1", "eof")
        text = rec.text()
        self.assertTrue(text.isascii())
        self.assertLess(len(text), 2048)
        header, steps = fixture.read(text)
        self.assertEqual(header["row"], "E01")
        self.assertEqual(header["stand_ins"], {"libcuda.so.1": "a" * 64})
        self.assertEqual(header["kernel"], "7.3.9-300.fc45.x86_64")
        self.assertEqual([s["dir"] for s in steps], ["connect", "send", "recv", "note", "eof"])
        self.assertEqual([s["t_ms"] for s in steps], [0, 250, 250, 250, 1250])
        self.assertEqual(steps[2]["data"], big)

    def test_a_fixture_that_does_not_regenerate_is_refused(self):
        rec = fixture.Recorder("A04", "trace_open_v11", "690", clock=Clock())
        rec.bytes("c1", "recv", b'{"open":{"version":11,"instance":"0123456789abcdef"}}\n')
        good = rec.text()
        fixture.read(good)
        lines = good.splitlines()
        step = json.loads(lines[1])
        step["sha256"] = hashlib.sha256(b"other").hexdigest()
        with self.assertRaises(fixture.FixtureError):
            fixture.read(lines[0] + "\n" + json.dumps(step) + "\n")
        step = json.loads(lines[1])
        step["len"] += 1
        with self.assertRaises(fixture.FixtureError):
            fixture.read(lines[0] + "\n" + json.dumps(step) + "\n")
        step = json.loads(lines[1])
        step["segments"] = [{"pattern": 5}]
        with self.assertRaises(fixture.FixtureError):
            fixture.read(lines[0] + "\n" + json.dumps(step) + "\n")

    def test_the_machines_ids_are_stood_in_when_written(self):
        """**uids, pids and gids are stood in** (the Planner's review of #869): in a
        line's bytes, with its len and sha256 recomputed so the fixture still reads
        back, and in a note, with a final note saying so. A name that only ends in
        the letters is no id. **A peer's `groups` are gids** (the Planner's grade of
        #869), as `PeerIdentity` carries them.

        Perturbation: write the steps as recorded and the ids stay; drop `groups` from
        the pattern and the peer's groups stay."""
        rec = fixture.Recorder("E01", "x", "8.5.3", clock=Clock())
        line = (b'{"n":3,"prev":"' + b"a" * 64 + b'","event":{"kind":"load","uid":1000,'
                b'"cause":{"uid":0},"worker_pid":4021,"allowed-gids":[1001, 1002],'
                b'"peer":{"gid":1003,"groups":[1004,1005]},"rapid":7}}\n')
        rec.bytes("c1", "recv", line)
        rec.note('cta1 show: ran exit 0 {"kind": "state", "constituents": [11, 12]}')
        rec.bytes("c1", "send", b'{"from":{"n":1}}\n')
        header, steps = fixture.read(rec.text())
        data = steps[0]["data"]
        for want in (b'"uid":"<uid>"', b'"cause":{"uid":"<uid>"}', b'"worker_pid":"<pid>"',
                     b'"allowed-gids":["<gid>","<gid>"]',
                     b'"peer":{"gid":"<gid>","groups":["<gid>","<gid>"]}', b'"rapid":7'):
            self.assertIn(want, data)
        for gone in (b"1000", b"4021", b"1001", b"1004", b"1005"):
            self.assertNotIn(gone, data)
        self.assertEqual(steps[1]["text"],
                         'cta1 show: ran exit 0 {"kind": "state", "constituents": '
                         '["<pid>","<pid>"]}')
        self.assertEqual(steps[2]["data"], b'{"from":{"n":1}}\n')
        self.assertEqual(steps[-1]["text"], fixture.STOOD_IN)
        self.assertEqual(rec.steps[0]["len"], len(line), "the recorded step is kept as read")

    def test_a_fixture_with_no_id_gets_no_note(self):
        rec = fixture.Recorder("E01", "x", "8.5.3", clock=Clock())
        rec.bytes("c1", "recv", b'{"idle":{"next":4}}\n')
        _, steps = fixture.read(rec.text())
        self.assertEqual([s["dir"] for s in steps], ["recv"])

    def test_a_header_of_other_members_is_refused(self):
        with self.assertRaises(fixture.FixtureError):
            fixture.read('{"row":"A01","name":"x","clauses":"1","instance":null,'
                         '"kernel":null,"stand_ins":{},"host":"h"}\n')
        with self.assertRaises(fixture.FixtureError):
            fixture.read('{"row":"A01","name":"x","clauses":"1","instance":null,'
                         '"stand_ins":{}}\n')
        with self.assertRaises(fixture.FixtureError):
            fixture.read('{"row":"A01","name":"x","clauses":"1","instance":null,'
                         '"kernel":null,"stand_ins":[]}\n')


if __name__ == "__main__":
    unittest.main()
