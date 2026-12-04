"""The cross-language test's wires (src/loop_relay/tests.rs, the brief of 2026-11-25 item
10). "refuse" refuses its pass. "recall" asks a recall, whose return the seat makes past
64 KiB, and answers with a turn past 64 KiB that names the length it received. "state"
writes a value under a key, reads it back and reads a key never written, and turns with
what it found. Any other text asks seated and turns with the text."""

PAD = 100000


def say(text):
    return [{"role": "user", "content": [{"type": "text", "text": text}]}]


def on_turn(board, text):
    if text == "refuse":
        board.refuse()
        return
    if text == "recall":
        recalled = board.recall(4)
        received = len(recalled[0]["pairs"][0][1])
        board.turn(say("received %d " % received + "w" * PAD))
        return
    if text == "state":
        written = {"b": -5, "a": [18446744073709551615, -9223372036854775808, None, "\u0001\u00e9"], "z": {"y": True}}
        took = board.write("k", written)
        found = board.read("k")
        same = found["found"] and found["value"] == written and list(found["value"]) == ["b", "a", "z"]
        board.turn(say("took %s, same %s, never %s" % (took, same, board.read("never"))))
        return
    board.turn(say("%s, seated %s" % (text, board.seated())))
