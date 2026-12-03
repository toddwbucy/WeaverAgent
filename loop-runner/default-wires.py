"""The default loop, the one-line loop of weaver-harness-loop-contract section 8: a
verification that the agent, its loop and its gate run. Each pass decodes the turn's
request alone, its prompt the one state holds, and ends with that decode as its reply.
create-agent.sh lays it as every agent's loop/wires.py, and
crates/weaver-harness/tests/default_loop.rs holds it to its recorded expectations
(tests/fixtures/default-loop-expected.json). The context-keeping loop it replaced is in
loop-runner/library/."""


def on_turn(board, text):
    board.turn([{"role": "user", "content": [{"type": "text", "text": text}]}])
