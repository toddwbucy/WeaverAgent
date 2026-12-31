"""The lifecycle suite's wires for the ends a loop may choose (src/lifecycle/tests.rs, act 7's
C3): the request's text names the end, so a test meets each close the dialer receives
with no generation behind it."""


def on_turn(board, text):
    if text == "text":
        board.end({"text": "the loop's own"})
    elif text == "nothing":
        board.end(None)
    elif text == "adapter":
        board.turn([{"role": "user", "content": [{"type": "text", "text": text}]}], None, "base")
    else:
        board.refuse()
