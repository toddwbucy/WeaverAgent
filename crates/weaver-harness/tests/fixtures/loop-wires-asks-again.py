"""The lifecycle suite's wires for a loop that asks past its decode cap
(src/lifecycle/cap_tests.rs): the text "for good" asks whatever it is told, "in words" ends
with its own text once it is capped, "the last" ends with the last decode that ran, and
every other text ends with no reply once it is capped."""


def on_turn(board, text):
    said = [{"role": "user", "content": [{"type": "text", "text": text}]}]
    last = None
    while True:
        value = board.decode(said)
        if "capped" in value and text != "for good":
            break
        last = value.get("decode", last)
    if text == "in words":
        board.end({"text": "stopped after %d" % value["capped"]})
    elif text == "the last":
        board.end({"decode": last})
    else:
        board.end(None)
