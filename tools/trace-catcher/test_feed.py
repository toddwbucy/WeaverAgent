#!/usr/bin/env python3
"""The feed checker's own tests, with no service: feeds built byte for byte as
`weaver-admin-operator-contract` section 8.5.1 describes them, clean and then broken
one way at a time, each break named by the checker.

Run: `python3 tools/trace-catcher/test_feed.py`. Standard library alone.
"""

import hashlib
import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import feed  # noqa: E402


def line(n, prev, name, body):
    return b'{"n":%d,"prev":"%s","%s":%s}' % (n, prev.encode(), name.encode(), body)


def chain(bodies, first=1, prev=None):
    """Lines numbered from `first`, each chained to the one before it."""
    out, prev = [], (feed.ZEROS if first == 1 else prev)
    for at, (name, body) in enumerate(bodies):
        raw = line(first + at, prev, name, body)
        out.append(raw)
        prev = hashlib.sha256(raw).hexdigest()
    return out


CLEAN = [
    ("feed", b'{"agent":"cta1","instance":"0123456789abcdef"}'),
    ("run", b'{"started":"2026-12-18T21:00:00Z","on_full":"hold","buffer":67108864}'),
    ("event", b'{"kind":"load","seq":1}'),
    ("event", b'{ "kind" : "turn.open","seq":2 }'),
    ("on_full", b'"mark_gap"'),
    ("gap", b'{"lines":3,"bytes":12345}'),
    ("malformed", b'{"bytes":17000000,"sha256":"%s"}' % (b"a" * 64)),
    ("end", b'{"reason":"closed"}'),
    ("run", b'{"started":"2026-12-18T21:01:00Z","on_full":"mark_gap","buffer":33554432}'),
    ("end", b'{"reason":"stopping"}'),
]


class CleanFeed(unittest.TestCase):
    def test_a_clean_feed_has_no_fault(self):
        self.assertEqual(feed.check_feed(chain(CLEAN)), [])

    def test_a_feed_read_from_a_later_line_checks_from_the_hash_given(self):
        lines = chain(CLEAN)
        prev = hashlib.sha256(lines[3]).hexdigest()
        self.assertEqual(feed.check_feed(lines[4:], first=5, prev=prev), [])
        self.assertTrue(feed.check_feed(lines[4:], first=5, prev=feed.ZEROS))

    def test_an_event_is_carried_byte_for_byte(self):
        lines = chain(CLEAN)
        self.assertEqual(feed.event_bytes(lines[3]), b'{ "kind" : "turn.open","seq":2 }')
        with self.assertRaises(feed.Bad):
            feed.event_bytes(lines[0])

    def test_a_body_this_catcher_does_not_know_keeps_its_place(self):
        bodies = CLEAN[:3] + [("future", b'{"x":1}')] + CLEAN[3:]
        self.assertEqual(feed.check_feed(chain(bodies)), [])


class BrokenFeed(unittest.TestCase):
    def faults(self, lines):
        found = feed.check_feed(lines)
        self.assertTrue(found, "the break went unnamed")
        return " | ".join(found)

    def test_a_number_skipped(self):
        lines = chain(CLEAN)
        del lines[4]
        self.assertIn("numbered 6", self.faults(lines))

    def test_a_line_changed_after_it_was_sent(self):
        lines = chain(CLEAN)
        lines[2] = lines[2].replace(b'"seq":1', b'"seq":7')
        self.assertIn("line 4: prev is not the hash", self.faults(lines))

    def test_a_line_parsed_and_written_again_breaks_the_chain(self):
        # The service's bytes carry spaces inside the event; a catcher that hashes a
        # re-serialized line instead of the bytes it received meets a broken chain.
        lines = chain(CLEAN)
        lines[3] = line(4, hashlib.sha256(lines[2]).hexdigest(), "event",
                        b'{"kind":"turn.open","seq":2}')
        self.assertIn("line 5: prev is not the hash", self.faults(lines))

    def test_line_one_prev_not_zeros(self):
        lines = chain(CLEAN, first=1)
        lines[0] = line(1, "1" * 64, "feed", CLEAN[0][1])
        self.assertIn("line 1: prev", self.faults(lines))

    def test_whitespace_between_the_members(self):
        bad = b'{"n":1, "prev":"%s","feed":%s}' % (feed.ZEROS.encode(), CLEAN[0][1])
        self.assertIn("does not open with n, prev", self.faults([bad]))

    def test_members_out_of_order(self):
        bad = b'{"prev":"%s","n":1,"feed":%s}' % (feed.ZEROS.encode(), CLEAN[0][1])
        self.assertIn("does not open with n, prev", self.faults([bad]))

    def test_a_fourth_member(self):
        bad = line(1, feed.ZEROS, "feed", CLEAN[0][1])[:-1] + b',"x":1}'
        self.assertIn("three members", self.faults([bad]))

    def test_a_member_named_twice(self):
        bad = line(1, feed.ZEROS, "feed", b'{"agent":"a","agent":"b","instance":"0123456789abcdef"}')
        self.assertIn("named twice", self.faults([bad]))

    def test_each_body_out_of_shape(self):
        rows = [
            ("feed", b'{"agent":"cta1","instance":"0123456789ABCDEF"}', "instance"),
            ("run", b'{"started":"2026-12-18 21:00:00","on_full":"hold","buffer":67108864}', "started"),
            ("run", b'{"started":"2026-12-18T21:00:00Z","on_full":"drop","buffer":67108864}', "on_full"),
            ("run", b'{"started":"2026-12-18T21:00:00Z","on_full":"hold","buffer":33554431}', "buffer"),
            ("run", b'{"started":"2026-12-18T21:00:00Z","on_full":"hold","buffer":true}', "buffer"),
            ("event", b'[1,2]', "event is not one JSON object"),
            ("event", b'{"v":NaN}', "not JSON: NaN"),
            ("malformed", b'{"bytes":1}', "exactly the members"),
            ("gap", b'{"lines":0,"bytes":0}', "gap's lines"),
            ("on_full", b'"hold "', "on_full is not"),
            ("end", b'{"reason":"done"}', "end's reason"),
        ]
        for name, body, word in rows:
            with self.subTest(name=name, body=body):
                bodies = list(CLEAN[:2]) + [(name, body), ("end", b'{"reason":"closed"}')]
                if name == "feed":
                    bodies = [(name, body)]
                self.assertIn(word, self.faults(chain(bodies)))

    def test_brackets(self):
        rows = [
            ([CLEAN[0], CLEAN[2]], "event outside a run"),
            ([CLEAN[0], CLEAN[7]], "an end with no run open"),
            ([CLEAN[0], CLEAN[1], CLEAN[1]], "a run opens before"),
            ([CLEAN[1]], "line 1 is not feed"),
            ([CLEAN[0], CLEAN[1], CLEAN[0]], "feed stands only as line 1"),
        ]
        for bodies, word in rows:
            with self.subTest(word=word):
                self.assertIn(word, self.faults(chain(bodies)))


class Classify(unittest.TestCase):
    def test_each_line_of_a_trace_connection(self):
        self.assertEqual(feed.classify(chain(CLEAN)[0]), ("feed", 1))
        self.assertEqual(feed.classify(b'{"gone":{"oldest":4096}}'), ("gone", 4096))
        self.assertEqual(feed.classify(b'{"idle":{"next":18}}'), ("idle", 18))
        self.assertEqual(feed.classify(b'{"refused":{"word":"ask_malformed","detail":"x"}}'),
                         ("refused", "ask_malformed"))
        for bad in (b'{"idle":{"next":"18"}}', b'{"gone":{}}', b'{"open":{}}', b'[]',
                    b'{"idle":{"next":1},"gone":{"oldest":1}}'):
            with self.subTest(bad=bad), self.assertRaises(feed.Bad):
                feed.classify(bad)


if __name__ == "__main__":
    unittest.main()
