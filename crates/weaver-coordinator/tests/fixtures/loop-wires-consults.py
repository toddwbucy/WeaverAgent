"""The further models' suite's wires (src/lifecycle/consult_ask_tests.rs): the text names the
models to ask, in order, a name ending "*" with a sampling of its own; then the loop asks the
decoder, and ends with what every ask came to as its own text."""
import json
import weaver_board


def said(text):
    return [{"role": "user", "content": [{"type": "text", "text": text}]}]


def on_turn(board, text):
    before = board.fullness()
    came = []
    for at, word in enumerate(text.split()):
        sampling = None
        if word[-1] == "*":
            word, sampling = word[:-1], {"seed": 9}
        came.append(board.consult(word, said("q%d" % at), sampling))
    after = board.fullness()
    main = board.decode(said(text))
    board.end({"text": json.dumps({"came": came, "fullness": [before, after], "main": main})})
