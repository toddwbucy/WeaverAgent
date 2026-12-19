#!/usr/bin/env python3
"""The rows that need the service alone, with cta1 and cta2 made and never loaded:
admission and the opening (A), the feed before a run (F01), the exchange's own clocks
(E06, E15), the setting and the size (T), a control `from` (M05) and a new instance
(N01 to N03). Each row's ID, name and assertion are the clause list's, as amended by
the plan of 2026-12-18; `CLAUSES` names the sections of `weaver-admin-operator-contract`
each row reads.

Not here, and why:

- A12, T03, T06, T08 to T11, the second half of T07, and T13's `run` check need a
  loaded agent, and come with the stub SPU's rows.
- T13 and N05 wait for the stack's `--trace-buffer` and the refusal in
  `update-stack.sh`, which are act S's fourth child's.

Run only through `live.py`, as root on the test machine.
"""

import grp
import os
import pwd
import re
import stat
import time

import feed
import live
import wire
from live import AGENT1, AGENT2, CEILING, CONNECTOR, MIN_BUFFER, VERSION

# A uid no account holds, in the connector's group: section 8.1 admits by uid alone.
STRANGER = 61999
OUTSIDER = (65534, 65534, [])


def connector_gid():
    return grp.getgrnam(CONNECTOR).gr_gid


class Admission(live.Row):
    CLAUSES = {
        "A01": "8.1 the socket", "A02": "8.1 the socket", "A03": "8.1 the peer",
        "A04": "8.2, 8.5.3 open at once, 8.7", "A05": "8.1 the peer, 8.2 purpose_unknown",
        "A06": "8.1 the peer, 8.2 purpose_unknown", "A07": "8.2, 8.5 relay_unreachable",
        "A08": "8.2 version_unknown", "A09": "8.2 opening_malformed, 8.7",
        "A10": "8.2 opening_late, 8.7", "A11": "8.2 name_refused",
        "A13": "8.1 bounded in all, 8.2 full, 8.7", "A14": "8.1 bounded per agent, 8.7",
        "A15": "8.1, 8.5.3 replacement at a judged opening",
    }

    def test_A01_socket_owner_group_mode_0660(self):
        st = os.lstat(wire.SOCKET)
        self.assertTrue(stat.S_ISSOCK(st.st_mode))
        self.assertEqual(pwd.getpwuid(st.st_uid).pw_name, live.SERVICE_ACCOUNT)
        self.assertEqual(grp.getgrgid(st.st_gid).gr_name, CONNECTOR)
        self.assertEqual(st.st_mode & 0o7777, 0o660)
        self.rec.note("the socket: a socket, owner weaver-admin, group weaver-admincon, 0660")

    def test_A02_outsider_uid_cannot_connect(self):
        with self.assertRaises(PermissionError):
            self.dial(OUTSIDER)
        self.rec.note("a uid outside the group: connect() failed EACCES")

    def test_A03_other_uid_in_group_refused_silent(self):
        with self.assertRaises(KeyError):
            pwd.getpwuid(STRANGER)
        cursor = live.journal_cursor()
        conn = self.dial((STRANGER, STRANGER, [connector_gid()]), "trace")
        try:
            conn.send(wire.opening(VERSION, "trace", AGENT1))
        except (BrokenPipeError, ConnectionResetError):
            self.rec.note("the opening's write failed: the service had closed")
        self.ends(conn)
        # 8.1 says only that the service's own log names the uid, so the row looks for
        # the number standing alone in the unit's journal after the cursor, and for no
        # key of the implementation's.
        names = re.compile(rf"(?<![0-9]){STRANGER}(?![0-9])")
        deadline, log = time.monotonic() + 10, ""
        while time.monotonic() < deadline:
            log = live.journal_after(cursor)
            if names.search(log):
                break
            time.sleep(0.5)
        self.assertRegex(log, names)
        self.rec.note("a uid in the group but not the connector's: no byte, EOF; the "
                      "service's log names the uid")

    def test_A04_trace_open_v11(self):
        conn = self.dial(purpose="trace")
        began = time.monotonic()
        conn.send(wire.opening(VERSION, "trace", AGENT1))
        raw = conn.line(timeout=10)
        took = time.monotonic() - began
        self.assertIsNotNone(raw)
        self.assertLessEqual(len(raw) + 1, 4096)
        self.assertRegex(raw, rb'\A\{"open":\{"version":11,"instance":"[0-9a-f]{16}"\}\}\Z')
        self.rec.header["instance"] = wire.answer(raw)[2]
        self.rec.note(f"open answered in {int(took * 1000)} ms")

    def test_A05_root_opening_trace_control_log_refused(self):
        for purpose in ("trace", "control", "log"):
            conn = self.dial("root", purpose)
            conn.send(wire.opening(VERSION, purpose, AGENT1))
            body = self.refused(conn, "purpose_unknown")
            self.assertEqual(body["purposes"], ["intake"])
            self.ends(conn)

    def test_A06_connector_opening_intake_refused(self):
        conn = self.dial(purpose="intake")
        conn.send(wire.opening(VERSION, "intake", AGENT1))
        body = self.refused(conn, "purpose_unknown")
        self.assertEqual(body["purposes"], ["control", "trace", "log"])
        self.ends(conn)

    def test_A07_trace_v1_to_v10_relay_unreachable(self):
        for version in range(1, 11):
            conn = self.dial(purpose="trace")
            conn.send(wire.opening(version, "trace", AGENT1))
            self.refused(conn, "relay_unreachable")
            self.ends(conn)

    def test_A08_version_above_own(self):
        conn = self.dial(purpose="trace")
        conn.send(wire.opening(VERSION + 1, "trace", AGENT1))
        body = self.refused(conn, "version_unknown")
        self.assertIn(VERSION, body["versions"])
        self.assertEqual(max(body["versions"]), VERSION)
        self.ends(conn)

    def test_A09_opening_malformed_shapes(self):
        whole = wire.opening(VERSION, "trace", AGENT1)
        over = whole[:-1] + b" " * (4096 - len(whole) + 1) + b"\n"
        self.assertEqual(len(over), 4097)
        cases = [
            over, b"weaver\n", b"[1]\n",
            b'{"weaver_admin":{"version":11,"purpose":"trace"}}\n',
            b'{"weaver_admin":{"version":11,"agent":"cta1"}}\n',
        ] + [b'{"weaver_admin":{"version":%s,"purpose":"trace","agent":"cta1"}}\n' % v
             for v in (b"0", b"-1", b'"11"', b"1.5")]
        for line in cases:
            conn = self.dial(purpose="trace")
            conn.send(line)
            self.refused(conn, "opening_malformed")
            self.ends(conn)
        # The connection ends before a newline: a whole line, part of one, or nothing.
        for line in (whole[:-1], whole[:15], b""):
            conn = self.dial(purpose="trace")
            if line:
                conn.send(line)
            conn.shut()
            self.refused(conn, "opening_malformed")
            self.ends(conn)
        # Part of a line, then silence: late at 10 s.
        conn = self.dial(purpose="trace")
        began = time.monotonic()
        conn.send(whole[:15])
        self.refused(conn, "opening_late", timeout=12)
        self.assertGreaterEqual(time.monotonic() - began, 9.5)
        self.ends(conn)
        # Exactly 4096 with its newline is served.
        exact = whole[:-1] + b" " * (4096 - len(whole)) + b"\n"
        self.assertEqual(len(exact), 4096)
        conn = self.dial(purpose="trace")
        conn.send(exact)
        kind, _, _ = wire.answer(conn.line(timeout=10))
        self.assertEqual(kind, "open")

    def test_A10_opening_late_at_10s(self):
        conn = self.dial(purpose="trace")
        began = time.monotonic()
        self.refused(conn, "opening_late", timeout=12)
        took = time.monotonic() - began
        self.assertGreaterEqual(took, 9.5)
        self.assertLessEqual(took, 11)
        self.ends(conn)
        self.rec.note(f"opening_late after {int(took * 1000)} ms")
        conn = self.dial(purpose="trace")
        time.sleep(9)
        conn.send(wire.opening(VERSION, "trace", AGENT1))
        kind, _, _ = wire.answer(conn.line(timeout=5))
        self.assertEqual(kind, "open")

    def test_A11_name_refused(self):
        lines = [wire.opening(VERSION, "trace", name)
                 for name in ("admin", "", "a b", "a/b", "../x", "a\u00e9")]
        lines.append('{"weaver_admin":{"version":11,"purpose":"trace","agent":"a\u00e9"}}\n'
                     .encode("utf-8"))
        for line in lines:
            conn = self.dial(purpose="trace")
            conn.send(line)
            self.refused(conn, "name_refused")
            self.ends(conn)

    def test_A13_total_bound_1024(self):
        began = time.monotonic()
        silent = self.dials(1024)
        extra = self.dial(purpose="trace")
        self.refused(extra, "full", timeout=5)
        self.ends(extra)
        silent[0].close()
        while True:
            self.assertLess(time.monotonic() - began, 9, "no room again before the silent "
                            "connections' own 10 s")
            conn = self.dial(purpose="trace")
            conn.send(wire.opening(VERSION, "trace", "ct-a13"))
            raw = conn.line(timeout=5)
            if raw is not None and wire.answer(raw)[:2] == ("refused", "full"):
                self.ends(conn)
                time.sleep(0.1)
                continue
            self.assertEqual(wire.answer(raw)[0], "open")
            break
        self.rec.note(f"1024 silent connections stood; the next read full; after one "
                      f"closed, an opening was answered at "
                      f"{int((time.monotonic() - began) * 1000)} ms")
        limit = live.service_limit()
        self.rec.note("the service's start line: no line found" if limit is None else
                      f"the service's start line: nofile soft {limit[0]}, hard {limit[1]}")

    def test_A14_control_bound_8_not_trace(self):
        for _ in range(8):
            self.opened("control", AGENT1)
        # The per-agent bound is judged once the opening names the agent, so the
        # ninth sends its opening and reads `full` in answer to it.
        conn = self.dial(purpose="control")
        conn.send(wire.opening(VERSION, "control", AGENT1))
        self.refused(conn, "full", timeout=10)
        self.ends(conn)
        self.opened("trace", AGENT1)

    def test_A15_unjudged_connection_not_replaced(self):
        x = self.dial(purpose="trace")
        y = self.opened("trace", AGENT1)
        y.send(wire.ask("from", n=1))
        self.assertTrue(x.quiet(2))
        x.send(wire.opening(VERSION, "trace", AGENT1))
        kind, _, _ = wire.answer(x.line(timeout=10))
        self.assertEqual(kind, "open")
        x.send(wire.ask("from", n=1))
        while (raw := y.line(timeout=12)) is not wire.EOF:
            self.assertFalse(raw.startswith(b'{"refused"'), raw)


class Exchange(live.Row):
    CLAUSES = {
        "F01": "8.5.1 the feed begins at the first run, 8.5.3 idle",
        "E06": "8.5.3 from first, 8.2 ask_malformed, 8.7",
        "E15": "8.1 one trace connection per agent",
    }

    def test_F01_no_feed_before_first_run(self):
        trace = live.Trace(self, AGENT1)
        began = time.monotonic()
        item = trace.read(timeout=8)
        took = time.monotonic() - began
        self.assertEqual(item, ("idle", 1))
        self.assertGreaterEqual(took, 4.5)
        self.assertLessEqual(took, 6.5)
        self.rec.note(f"idle next 1 after {int(took * 1000)} ms, no feed line")

    def test_E06_no_from_within_10s(self):
        conn = self.opened("trace", AGENT1)
        began = time.monotonic()
        self.refused(conn, "ask_malformed", timeout=12)
        took = time.monotonic() - began
        self.assertGreaterEqual(took, 9.5)
        self.assertLessEqual(took, 11)
        self.ends(conn)
        conn = self.opened("trace", AGENT1)
        time.sleep(9)
        conn.send(wire.ask("from", n=1))
        self.assertEqual(feed.classify(conn.line(timeout=7)), ("idle", 1))

    def test_E15_replacement_per_agent(self):
        one, two = live.Trace(self, AGENT1), live.Trace(self, AGENT2)
        for _ in range(2):
            self.assertEqual(one.read(timeout=7), ("idle", 1))
            self.assertEqual(two.read(timeout=7), ("idle", 1))


class Setting(live.Row):
    CLAUSES = {
        "T01": "8.2 ask_unknown, 8.3", "T02": "8.5.2 the ceiling, 8.5.4",
        "T04": "8.5.4 the bounds", "T05": "8.5.4 buffer_refused",
        "T07": "8.5.4 no feed yet", "T12": "8.5.4 for each agent",
        "T14": "8.2 agent_unknown, 8.5.4 a name of no agent",
        "M05": "8.2 ask_unknown", "N01": "8.5.1 a new instance, 8.5.5",
        "N02": "8.5.3 above the next line, 8.5.5", "N03": "8.5.4 held in RAM",
    }

    def defaults(self):
        return {"on_full": "hold", "buffer": CEILING, "ceiling": CEILING}

    def test_T01_trace_full_unknown_before_v11(self):
        control = live.Control(self, AGENT1, version=10)
        control.conn.send(wire.ask("trace_full"))
        self.refused(control.conn, "ask_unknown")
        raw, value = control.ask("grants")
        self.assertEqual(list(value), ["grants"], raw[:300])
        self.assertIsInstance(value["grants"]["verbs"], list)

    def test_T02_trace_full_read_defaults(self):
        self.restart()
        control = live.Control(self, AGENT1)
        control.conn.send(wire.ask("trace_full"))
        raw = control.conn.line(timeout=10)
        self.assertEqual(raw, b'{"trace_full":{"on_full":"hold","buffer":67108864,'
                              b'"ceiling":67108864}}')
        trace = live.Trace(self, AGENT1)
        self.assertEqual(trace.read(timeout=7), ("idle", 1))

    def test_T04_buffer_bounds_accepted(self):
        control = live.Control(self, AGENT1)
        for size in (MIN_BUFFER, CEILING):
            self.assertEqual(control.trace_full(buffer=size)["buffer"], size)
        self.assertEqual(control.trace_full(), self.defaults())

    def test_T05_buffer_refused_atomic(self):
        control = live.Control(self, AGENT1)
        before = control.trace_full()
        bad = [b"33554431", b"%d" % (CEILING + 1), b'"67108864"', b"33554432.5", b"-1",
               b"null"]
        for value in bad:
            control.conn.send(b'{"trace_full":{"on_full":"mark_gap","buffer":%s}}\n' % value)
            body = self.refused(control.conn, "buffer_refused")
            self.assertEqual(body["ceiling"], CEILING)
            self.assertEqual(control.trace_full(), before)

    def test_T07_on_full_before_feed_no_line(self):
        control = live.Control(self, AGENT2)
        self.assertEqual(control.trace_full(on_full="mark_gap")["on_full"], "mark_gap")
        trace = live.Trace(self, AGENT2)
        self.assertEqual(trace.read(timeout=7), ("idle", 1))
        self.assertEqual(control.trace_full(on_full="hold")["on_full"], "hold")
        self.assertEqual(trace.read(timeout=7), ("idle", 1))
        self.rec.note("the second half, the first run naming mark_gap, needs a load")

    def test_T12_settings_per_agent(self):
        one, two = live.Control(self, AGENT1), live.Control(self, AGENT2)
        set_ = one.trace_full(on_full="mark_gap", buffer=MIN_BUFFER)
        self.assertEqual((set_["on_full"], set_["buffer"]), ("mark_gap", MIN_BUFFER))
        self.assertEqual(two.trace_full(), self.defaults())
        one.trace_full(on_full="hold", buffer=CEILING)

    def test_T14_trace_full_for_no_agent_refused(self):
        control = live.Control(self, "ct-t14")
        for members in ({"on_full": "mark_gap"}, {"buffer": MIN_BUFFER}, {"buffer": 1}, {}):
            control.conn.send(wire.ask("trace_full", **members))
            self.refused(control.conn, "agent_unknown")
        # The connection stands: the next ask on it is answered, by the service alone.
        control.conn.send(wire.ask("from", n=1))
        self.refused(control.conn, "ask_unknown")
        # Nothing was kept for the name, and a made agent's setting is still answered.
        trace = live.Trace(self, "ct-t14")
        self.assertEqual(trace.read(timeout=7), ("idle", 1))
        made = live.Control(self, AGENT1).trace_full()
        self.assertEqual(sorted(made), ["buffer", "ceiling", "on_full"])

    def test_M05_from_on_control_ask_unknown(self):
        control = live.Control(self, AGENT1)
        control.conn.send(wire.ask("from", n=1))
        self.refused(control.conn, "ask_unknown")
        self.assertEqual(control.trace_full(), self.defaults())

    def test_N01_restart_new_instance_new_feed(self):
        from rows_inject import Intake
        agent = "ct-n01"
        intake = Intake(self, agent)
        intake.write(b'{"ct":"n01"}')
        intake.conn.close()
        trace = live.Trace(self, agent)
        got = trace.until("end")
        self.assertEqual([g[2] for g in got], ["feed", "run", "event", "end"])
        old = trace.instance
        self.restart()
        # The stop waits for the lines held, and the connection reads `idle` meanwhile.
        while (item := trace.read(timeout=10)) is not None:
            self.assertEqual(item[0], "idle", item)
        trace = live.Trace(self, agent)
        self.assertNotEqual(trace.instance, old)
        self.assertEqual(trace.read(timeout=7), ("idle", 1))
        intake = Intake(self, agent)
        intake.write(b'{"ct":"n01"}')
        first = trace.until("feed", timeout=10)[0]
        self.assertEqual(first[1], 1)
        self.assertTrue(first[3].startswith(b'{"n":1,"prev":"' + b"0" * 64 + b'","feed":'))
        self.assertIn(b'"instance":"%s"' % trace.instance.encode(), first[3])
        intake.conn.close()
        trace.until("end")
        trace.take_all()

    def test_N02_old_position_after_restart_malformed(self):
        from rows_inject import Intake
        agent = "ct-n02"
        intake = Intake(self, agent)
        intake.write(b'{"ct":"n02"}')
        intake.conn.close()
        trace = live.Trace(self, agent)
        last = trace.until("end")[-1][1]
        self.restart()
        conn = self.opened("trace", agent)
        conn.send(wire.ask("from", n=last + 1))
        self.refused(conn, "ask_malformed")
        self.ends(conn)

    def test_N03_settings_reset_at_restart(self):
        control = live.Control(self, AGENT1)
        control.trace_full(on_full="mark_gap", buffer=MIN_BUFFER)
        self.restart()
        control = live.Control(self, AGENT1)
        self.assertEqual(control.trace_full(), self.defaults())

