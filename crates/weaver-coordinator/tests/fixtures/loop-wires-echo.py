"""The lifecycle suite's echo wires (src/lifecycle/tests.rs, the Python loop's act L5):
every pass turns once with the request's text as one user message and asks nothing
else, so a test's scripted organs see the turn the test sends and no loop's own
content."""


def on_turn(board, text):
    board.turn([{"role": "user", "content": [{"type": "text", "text": text}]}])
