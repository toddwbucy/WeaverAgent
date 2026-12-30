# The chat forms the SPU serves

Each `<sha256>.jinja` is the text of one served form of
`weaver_types::chat_forms::CHAT_FORMS`, byte for byte as the publisher's file carries
it, under its own sum. They are not this project's work: the forms of Granite, Qwen and
SmolLM2 are under Apache-2.0 and those of Phi-4 and Phi-4-mini under MIT, as their
publishers' pages state. The list names where each was read.

**Nemotron's three texts do not stand here**: their publisher's licence is its own. The
goldens hold what they write, and the tests reach those rows by the sum.

`goldens.json` holds what each form writes for the conversations of `cases.json`,
and of `calls.json` where the row writes calls the comparison covers,
rendered by Jinja2 3.1.6 as Transformers sets it. The test
`every_served_form_is_written_in_its_own_characters` holds the SPU to it.

To add a form: put its text here under its sum, run `python3 regenerate.py` with
the folder of the texts that are kept elsewhere, and add its
line to the list. The agent runs none of these.
