"""The bare loop, an example of the loop library (weaver-harness-loop-contract section
8; docs/crates/weaver-harness/Loops/bare-loop.md): the agent's own path with nothing
added to it. Each pass flushes the context to its identity prefix, then asks one decode
of the turn's request and ends with that decode as its reply, or with none where it
halted. Where nothing is seated the request is led by an empty system message, as the
model's own template leads a conversation that carries no system message. It reads and
writes no state, recalls nothing and calls no tool. A flush the harness does not
confirm, or one that leaves an unseeded context holding any token, refuses the pass, so
no reply comes from a context an earlier turn left.
crates/weaver-harness/tests/recorded_loops.rs holds it to its cases."""


def message(role, text):
    return {"role": role, "content": [{"type": "text", "text": text}]}


def on_turn(board, text):
    seated = board.seated()
    flushed = board.flush(0)
    if flushed is None or (not seated and flushed["resident_after"] != 0):
        board.refuse()
        return
    if seated:
        board.turn([message("user", text)])
    else:
        board.turn([message("system", ""), message("user", text)])
