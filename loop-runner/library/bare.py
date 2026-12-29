"""The bare loop, an example of the loop library (weaver-coordinator-loop-contract section
8; docs/crates/weaver-coordinator/Loops/bare-loop.md): the agent's own path with nothing
added to it. Each pass flushes the context to its identity prefix, then asks one decode
of the turn's request and ends with that decode as its reply, or with none where it
halted. Where nothing is seated the request is led by an empty system message, as the
Granite template leads a conversation that carries no system message; that match is
measured for Granite alone (bare-loop.md 2.04). It reads and
writes no state, recalls nothing and calls no tool. The pass is refused where the
flush is not confirmed, where it grew the context, where an unseeded context still
holds a token, and where a seated context holds none. A seated cut that leaves the
context as it was cannot be told from a first pass, since a loop keeps nothing between
passes, so there the SPU's confirmation is the word.
crates/weaver-coordinator/tests/recorded_loops.rs holds it to its cases."""


def message(role, text):
    return {"role": role, "content": [{"type": "text", "text": text}]}


def on_turn(board, text):
    seated = board.seated()
    flushed = board.flush(0)
    if flushed is None or flushed["resident_after"] > flushed["resident_before"]:
        board.refuse()
        return
    # An unseeded context cuts to nothing, and a seated one keeps its prefix.
    if (seated and flushed["resident_after"] == 0) or (not seated and flushed["resident_after"] != 0):
        board.refuse()
        return
    if seated:
        board.turn([message("user", text)])
    else:
        board.turn([message("system", ""), message("user", text)])
