"""The one-line loop, a fixture of crates/weaver-coordinator/tests/recorded_loops.rs
(weaver-coordinator-loop-contract section 8): each pass decodes the turn's request alone,
its prompt the one state holds, and ends with that decode as its reply. It is never the
product's: no install lays it and no carry set carries it, and an agent is laid with no
loop until a release decides one. The test holds it to its recorded expectations
(tests/fixtures/one-line-loop-expected.json)."""


def on_turn(board, text):
    board.turn([{"role": "user", "content": [{"type": "text", "text": text}]}])
