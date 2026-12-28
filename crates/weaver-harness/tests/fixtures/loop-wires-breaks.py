"""The lifecycle suite's wires for a loop that never answers (src/lifecycle/stop_tests.rs):
the text "hang" runs for good, "refused" does so after a decode the harness refuses, and
every other text is one turn of it."""


def on_turn(board, text):
    said = [{"role": "user", "content": [{"type": "text", "text": text}]}]
    if text == "refused":
        board.decode(said, adapter="undeclared")
    while text in ("hang", "refused"):
        pass
    board.turn(said)
