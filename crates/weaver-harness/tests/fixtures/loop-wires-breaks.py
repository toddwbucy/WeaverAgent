"""The lifecycle suite's wires for a loop that never answers (src/lifecycle/stop_tests.rs):
the text "hang" runs for good, and every other text is one turn of it."""


def on_turn(board, text):
    while text == "hang":
        pass
    board.turn([{"role": "user", "content": [{"type": "text", "text": text}]}])
