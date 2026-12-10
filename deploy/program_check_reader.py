"""**program_check.py's shell reader**: the lexer and the reader that walk a
copied script's command positions, through its wrappers, code strings,
heredocs and arrays, and name each program it runs or refuse the line
(Refused, Word, Tok, Command, Script, Reader). The allowances it consults
are in program_check_tables.py, and the files a script reaches beside itself
in program_check_siblings.py.

program_check.py is the entry point and imports every name here.
"""
import bisect
import os
import re

from program_check_tables import (
    ANYWHERE, ASSIGNMENT, BIN_DIRS, BUILTINS, CASE_ENDS, FENCED, KEYWORDS, MAX_APPENDS,
    MAX_DEPTH, NAME, OPTIONS, POSITIONAL, REDIRECT, UNREAD_RUNNERS, WRAPPERS,
)
from program_check_siblings import beside


class Refused(Exception):
    pass


class Word:
    __slots__ = ("raw", "pos", "dynamic", "value")

    def __init__(self, raw, pos, dynamic, value):
        self.raw, self.pos, self.dynamic, self.value = raw, pos, dynamic, value


class Tok:
    __slots__ = ("kind", "text", "pos", "word")

    def __init__(self, kind, text, pos, word=None):
        self.kind, self.text, self.pos, self.word = kind, text, pos, word


class Command:
    """One simple command: its words, and the heredocs it reads."""

    def __init__(self):
        self.words = []
        self.heredocs = []  # (body start, body end, quoted)
        self.shell_reads = False  # a shell reads its heredoc, whose body comes later


class Script:
    """One shell file: the text, its line offsets, and what a reading found."""

    def __init__(self, path, text):
        self.path, self.text = path, text
        self.name = os.path.basename(path)
        self.lines = [0] + [m.end() for m in re.finditer("\n", text)]
        self.functions = set()
        self.sources = []          # (sibling name, line)
        self.runs_args = {}        # function name -> line where it runs a command it was handed
        self.arg_names = {}        # function name -> the names it assigns from its arguments
        self.arrays = {}           # (function, NAME) -> [(appended, elements, in a loop)], each NAME=( ) or NAME+=( )
        self.refs = []             # (kind, word, line, pos): kind call, lookup, dynamic
        self.refusals = []         # (line, why)
        self.options_used = set()  # (program, spelling, line) for each row of OPTIONS a line uses

    def line(self, pos):
        return bisect.bisect_right(self.lines, pos)


class Reader:
    """Reads one stretch of a script's text, [start, end), as shell code."""

    def __init__(self, script, start, end, scope, functions, function=None, stop=None, arrays=None, depth=0,
                 loops=0, fresh=False):
        if depth > MAX_DEPTH:
            raise Refused(f"code nested deeper than {MAX_DEPTH}")
        self.depth = depth
        self.loops = loops          # the loops this reading stands in, from for, select, while or until to done
        self.fresh = fresh          # a new shell's code, which inherits none of the script's functions
        self.conds = 0              # the ifs this reading stands in
        self.continued = False      # the last operator was &&, ||, | or |&, so a newline continues the list
        self.chained = False        # after &&, ||, | or |&, before the list ends
        self.at_start = True        # the command being read starts a list
        self.in_array = False       # reading an array's elements
        self.s, self.t = script, script.text
        self.i, self.end = start, end
        self.scope = scope          # the own wrappers in scope, by name
        self.functions = functions  # the functions in scope: the script's and its siblings'
        self.arrays = {} if arrays is None else arrays  # a first reading's arrays, by name
        self.function = function    # the function whose body this is
        self.stop = stop            # ")" inside $( ), else None
        self.frames = []            # "{", "(" or ("case",)
        self.pattern = False        # reading a case pattern
        self.pending_function = None
        self.heredocs = []          # (command, delimiter, strip tabs, quoted)
        self.cur = None             # the command being read

    # ---- characters -------------------------------------------------------
    def at(self, k=0):
        j = self.i + k
        return self.t[j] if j < self.end else ""

    def starts(self, s):
        return self.t.startswith(s, self.i) and self.i + len(s) <= self.end

    def blanks(self):
        while self.i < self.end:
            c = self.t[self.i]
            if c in " \t":
                self.i += 1
            elif c == "\\" and self.at(1) == "\n":
                self.i += 2
            else:
                return

    # ---- nested code --------------------------------------------------------
    def nested(self, start):
        """Read $( ... ) from START, the first character inside, and return
        the position just past its closing parenthesis."""
        sub = Reader(self.s, start, self.end, self.scope, self.functions, self.current_function(), stop=")",
                     arrays=self.arrays, depth=self.depth + 1, loops=self.loops, fresh=self.fresh)
        return sub.read()

    def code_string(self, word, fresh=True):
        """Read a code string a command hands a shell (sh -c, tar -I), or this
        shell (eval and trap, not FRESH). A new shell inherits none of the
        script's functions, so each name in its code is a program."""
        raw = word.raw
        if len(raw) >= 2 and raw[0] == raw[-1] and raw[0] in "'\"":
            start, end = word.pos + 1, word.pos + len(raw) - 1
        else:
            start, end = word.pos, word.pos + len(raw)
        Reader(self.s, start, end, self.scope, self.functions, self.current_function(), arrays=self.arrays,
               depth=self.depth + 1, loops=self.loops, fresh=fresh or self.fresh).read()

    def established(self):
        """Whether the array just read is assigned on every path that reaches
        what follows it: read by the script's own reading (not in $( ), a
        code string or a heredoc), outside any if, case, loop, group or
        subshell but its own function's body, starting its list, and ending
        its statement (a newline, a ; or a comment next), so no condition,
        pipe or background can skip it or take it into a subshell."""
        frames = [f for f in self.frames if not (isinstance(f, tuple) and len(f) == 2)]
        own = [f for f in self.frames if isinstance(f, tuple) and len(f) == 2]
        if self.depth or self.fresh or self.stop or self.loops or self.conds or frames or len(own) > 1:
            return False
        if not self.at_start or self.chained:
            return False
        j = self.i
        while j < self.end and self.t[j] in " \t":
            j += 1
        return j >= self.end or self.t[j] in "\n#" or self.t[j] == ";" and self.t[j + 1:j + 2] not in (";", "&")

    def parameter(self):
        """Skip ${ ... } from just past its brace, reading any $( ) inside."""
        depth = 1
        while self.i < self.end:
            c = self.t[self.i]
            if c == "\\":
                self.i += 2
            elif c == "'":
                self.single()
            elif c == '"':
                self.i += 1
                self.double()
            elif self.starts("$(") and not self.starts("$(("):
                self.i = self.nested(self.i + 2)
            elif self.starts("${"):
                self.i += 2
                depth += 1
            elif c == "}":
                self.i += 1
                depth -= 1
                if depth == 0:
                    return
            else:
                self.i += 1
        raise Refused("an unclosed ${")

    def arithmetic(self):
        """Skip arithmetic from just past its (( , reading any $( ) inside."""
        depth = 2
        while self.i < self.end:
            if self.starts("$(") and not self.starts("$(("):
                self.i = self.nested(self.i + 2)
                continue
            c = self.t[self.i]
            self.i += 1
            if c == "(":
                depth += 1
            elif c == ")":
                depth -= 1
                if depth == 0:
                    return
        raise Refused("an unclosed arithmetic expression")

    def single(self):
        j = self.t.find("'", self.i + 1, self.end)
        if j < 0:
            raise Refused("an unclosed single quote")
        self.i = j + 1

    def double(self, end_at=None):
        """Read double-quoted text from just past the quote to just past the
        closing one (or to END_AT for an unquoted heredoc's body). Returns
        whether it expands anything."""
        limit = self.end if end_at is None else end_at
        dynamic = False
        while self.i < limit:
            c = self.t[self.i]
            if c == "\\":
                self.i += 2
            elif c == '"' and end_at is None:
                self.i += 1
                return dynamic
            elif self.starts("$(("):
                self.i += 3
                self.arithmetic()
                dynamic = True
            elif self.starts("$("):
                self.i = self.nested(self.i + 2)
                dynamic = True
            elif self.starts("${"):
                self.i += 2
                self.parameter()
                dynamic = True
            elif c == "$" and (self.at(1).isalnum() or self.at(1) in "_@*#?$!-"):
                self.i += 2
                dynamic = True
            elif c == "`":
                raise Refused("a backtick substitution")
            else:
                self.i += 1
        if end_at is None:
            raise Refused("an unclosed double quote")
        return dynamic

    # ---- tokens -----------------------------------------------------------
    def word(self):
        start, dynamic = self.i, False
        value = []
        while self.i < self.end:
            c = self.t[self.i]
            if c in " \t\n;&|()<>":
                if c in "<>" and self.at(1) == "(":
                    self.i += 2
                    self.i = self.nested(self.i)
                    dynamic = True
                    continue
                if c == "(" and ASSIGNMENT.match(self.t[start:self.i]) and self.t[self.i - 1] == "=":
                    if self.in_array:
                        raise Refused("an array inside an array")
                    name = re.match(r"[A-Za-z_][A-Za-z0-9_]*", self.t[start:self.i]).group(0)
                    appended = self.t[self.i - 2] == "+"
                    self.in_array = True
                    try:
                        elements = self.array()
                    finally:
                        self.in_array = False
                    self.s.arrays.setdefault((self.current_function(), name), []).append(
                        (appended, elements, self.loops != 0, self.established(), start))
                    dynamic = True
                    continue
                break
            if c == "\\":
                if self.at(1) == "\n":
                    self.i += 2
                    continue
                value.append(self.at(1))
                self.i += 2
            elif c == "'":
                j = self.i
                self.single()
                value.append(self.t[j + 1:self.i - 1])
            elif self.starts("$'"):
                self.i += 1
                j = self.i
                self.i += 1
                while self.i < self.end and self.t[self.i] != "'":
                    self.i += 2 if self.t[self.i] == "\\" else 1
                if self.i >= self.end:
                    raise Refused("an unclosed $' quote")
                self.i += 1
                value.append(self.t[j + 1:self.i - 1])
            elif c == '"' or self.starts('$"'):
                self.i += 2 if c == "$" else 1
                j = self.i
                if self.double():
                    dynamic = True
                value.append(self.t[j:self.i - 1])
            elif self.starts("$(("):
                self.i += 3
                self.arithmetic()
                dynamic = True
            elif self.starts("$("):
                self.i = self.nested(self.i + 2)
                dynamic = True
            elif self.starts("${"):
                self.i += 2
                self.parameter()
                dynamic = True
            elif c == "$" and (self.at(1).isalnum() or self.at(1) in "_@*#?$!-"):
                self.i += 2
                dynamic = True
            elif c == "`":
                raise Refused("a backtick substitution")
            else:
                value.append(c)
                self.i += 1
        raw = self.t[start:self.i]
        return Word(raw, start, dynamic, "".join(value))

    def array(self):
        """Read NAME=( ... ) from its parenthesis, and return its elements."""
        self.i += 1
        elements = []
        while True:
            while self.i < self.end and self.t[self.i] in " \t\n":
                self.i += 1
            if self.i >= self.end:
                raise Refused("an unclosed array")
            if self.t[self.i] == ")":
                self.i += 1
                return elements
            if self.t[self.i] == "#":
                j = self.t.find("\n", self.i, self.end)
                self.i = self.end if j < 0 else j
                continue
            at = self.i
            element = self.word()
            if self.i == at:
                # An operator where an element stands (`(;)`, `(|)`, `(()`),
                # which bash refuses: word() reads nothing there, and reading
                # on would append empty elements without end.
                raise Refused(f"an array element that starts with {self.t[at]}")
            elements.append(element)

    def heredoc_bodies(self):
        """At the start of a line after heredoc operators: read each body,
        and the code in it a shell would run."""
        for command, delim, strip, quoted in self.heredocs:
            start = self.i
            while self.i < self.end:
                j = self.t.find("\n", self.i, self.end)
                j = self.end if j < 0 else j
                line = self.t[self.i:j]
                if (line.lstrip("\t") if strip else line) == delim:
                    body_end = self.i
                    self.i = min(j + 1, self.end)
                    break
                self.i = j + 1
            else:
                raise Refused(f"a heredoc never closed by {delim}")
            command.heredocs.append((start, body_end, quoted))
            if command.shell_reads:
                Reader(self.s, start, body_end, self.scope, self.functions, self.current_function(),
                       arrays=self.arrays, depth=self.depth + 1, loops=self.loops, fresh=True).read()
            if not quoted:
                keep = self.i
                self.i = start
                self.double(end_at=body_end)
                self.i = keep
        self.heredocs = []

    def token(self):
        """The next token, or None at the end of this stretch."""
        while True:
            self.blanks()
            if self.i >= self.end:
                return None
            c = self.t[self.i]
            if c == "#":
                j = self.t.find("\n", self.i, self.end)
                self.i = self.end if j < 0 else j
                continue
            break
        pos = self.i
        if c == "\n":
            self.i += 1
            if self.heredocs:
                self.heredoc_bodies()
            return Tok("op", "\n", pos)
        for op in (";;&", ";;", ";&", ";", "&&", "||", "|&", "|"):
            if self.starts(op):
                self.i += len(op)
                return Tok("op", op, pos)
        if self.starts("(("):
            self.i += 2
            self.arithmetic()
            return Tok("arith", "((", pos)
        if c in "()":
            self.i += 1
            return Tok("op", c, pos)
        if c in "<>" and self.at(1) == "(":
            return Tok("word", None, pos, self.word())
        for op in ("&>>", "&>"):
            if self.starts(op):
                self.i += len(op)
                return Tok("redirect", op, pos)
        if c == "&":
            self.i += 1
            return Tok("op", "&", pos)
        m = REDIRECT.match(self.t, self.i, self.end)
        if m:
            self.i = m.end()
            return Tok("redirect", m.group(2), pos)
        return Tok("word", None, pos, self.word())

    # ---- commands ---------------------------------------------------------
    def read(self):
        """Read to the end of the stretch, or past the ) that closes $( ).
        Returns the position just past it."""
        tok = None
        while True:
            tok = self.token() if tok is None else tok
            if tok is None:
                if self.stop:
                    raise Refused("an unclosed $(")
                if self.heredocs:
                    raise Refused("a heredoc with no body")
                return self.i
            if self.pattern:
                tok = self.case_pattern(tok)
                continue
            if tok.kind == "op":
                if tok.text in ("&&", "||", "|", "|&"):
                    self.chained = True
                elif tok.text != "\n":
                    self.chained = False
                elif not self.continued:
                    self.chained = False
                # Bash lets blank lines follow &&, ||, | and |&: the list goes
                # on to the next command, so the newlines keep it pending.
                self.continued = tok.text in ("&&", "||", "|", "|&") or tok.text == "\n" and self.continued
                if tok.text == ")":
                    if self.frames and self.kind_of(self.frames[-1]) == "(":
                        self.frames.pop()
                        tok = self.after_compound()
                        continue
                    if self.stop == ")":
                        if any(f == ("case",) for f in self.frames):
                            raise Refused("an unclosed case inside $( )")
                        if self.heredocs:
                            raise Refused("a heredoc inside $( ) whose body follows the )")
                        return self.i
                    raise Refused("an unmatched )")
                if tok.text == "(":
                    self.open_frame("(")
                elif tok.text in CASE_ENDS:
                    if not (self.frames and self.frames[-1] == ("case",)):
                        raise Refused(f"{tok.text} outside a case")
                    self.pattern = True
                tok = None
                continue
            if tok.kind == "arith":
                self.continued = False
                tok = self.after_compound()
                continue
            self.at_start, self.continued = not self.chained, False
            tok = self.command(tok)

    def open_frame(self, kind):
        self.frames.append(kind)
        if self.pending_function:
            self.frames[-1] = (kind, self.pending_function)
            self.pending_function = None

    @staticmethod
    def kind_of(frame):
        return frame[0] if isinstance(frame, tuple) and len(frame) == 2 else frame

    def current_function(self):
        for f in reversed(self.frames):
            if isinstance(f, tuple) and len(f) == 2:
                return f[1]
        return self.function

    def close_frame(self, kind):
        while self.frames:
            f = self.frames.pop()
            if f == kind or self.kind_of(f) == kind:
                return
        raise Refused(f"an unmatched {'}' if kind == '{' else ')'}")

    def after_compound(self):
        """After }, ), done, fi, esac or (( )): skip redirections to the next
        separator, and hand back the token that ends them."""
        while True:
            tok = self.token()
            if tok is None:
                return None
            if tok.kind == "redirect":
                self.redirect_target(tok, Command())
                continue
            if tok.kind == "word":
                raise Refused(f"a word after a compound command: {tok.word.raw}")
            return tok

    def redirect_target(self, tok, command):
        self.blanks()
        target = self.token()
        if target is None or target.kind != "word":
            raise Refused(f"a redirection {tok.text} with no target")
        if tok.text in ("<<", "<<-"):
            raw = target.word.raw
            quoted = any(q in raw for q in "'\"\\")
            self.heredocs.append((command, target.word.value, tok.text == "<<-", quoted))

    def case_pattern(self, tok):
        """Read one case pattern, through its ), or esac."""
        while tok is not None and tok.kind == "op" and tok.text == "\n":
            tok = self.token()
        if tok is None:
            raise Refused("an unclosed case")
        if tok.kind == "word" and tok.word.raw == "esac":
            self.pattern = False
            self.close_frame(("case",))
            return self.after_compound()
        if tok.kind == "op" and tok.text == "(":
            tok = self.token()
        while tok is not None and not (tok.kind == "op" and tok.text == ")"):
            if tok.kind == "op" and tok.text not in ("|",):
                raise Refused(f"{tok.text!r} inside a case pattern")
            tok = self.token()
        if tok is None:
            raise Refused("an unclosed case pattern")
        self.pattern = False
        return None

    def command(self, tok):
        """Read one command from TOK, the first token at a command position.
        Returns the token after it, if read."""
        if tok.kind == "word":
            w = tok.word.raw
            if w == "{":
                self.open_frame("{")
                return None
            if w == "}":
                self.close_frame("{")
                return self.after_compound()
            if w in ("fi", "done"):
                if w == "done":
                    self.loops -= 1
                else:
                    self.conds -= 1
                return self.after_compound()
            if w == "esac":
                # The last branch's ;; is optional.
                if not (self.frames and self.frames[-1] == ("case",)):
                    raise Refused("esac outside a case")
                self.frames.pop()
                return self.after_compound()
            if w in ("then", "do", "else", "elif", "if", "while", "until", "!"):
                if w in ("while", "until"):
                    self.loops += 1
                elif w == "if":
                    self.conds += 1
                return None
            if w == "time":
                nxt = self.token()
                while nxt is not None and nxt.kind == "word" and nxt.word.raw in ("-p", "--"):
                    nxt = self.token()
                return nxt
            if w == "case":
                subject = self.token()
                into = self.token()
                if subject is None or into is None or into.kind != "word" or into.word.raw != "in":
                    raise Refused("a case with no in")
                self.frames.append(("case",))
                self.pattern = True
                return None
            if w in ("for", "select"):
                self.loops += 1
                nxt = self.token()
                if nxt is not None and nxt.kind == "arith":
                    return None
                nxt = self.token()
                while nxt is not None and nxt.kind == "op" and nxt.text == "\n":
                    nxt = self.token()
                if nxt is not None and nxt.kind == "word" and nxt.word.raw == "in":
                    while True:
                        nxt = self.token()
                        if nxt is None or (nxt.kind == "op" and nxt.text in (";", "\n")):
                            return None
                return nxt
            if w == "function":
                name = self.token()
                if name is None or name.kind != "word":
                    raise Refused("function with no name")
                self.define(name.word)
                nxt = self.token()
                if nxt is not None and nxt.kind == "op" and nxt.text == "(":
                    close = self.token()
                    if close is None or close.text != ")":
                        raise Refused("function name( with no )")
                    return None
                return nxt
            if w == "[[":
                while True:
                    nxt = self.token()
                    if nxt is None:
                        raise Refused("an unclosed [[")
                    if nxt.kind == "word" and nxt.word.raw == "]]":
                        return self.after_compound()
            if w == "coproc":
                raise Refused("coproc")
        command = Command()
        self.cur = command
        while tok is not None:
            if tok.kind == "word":
                command.words.append(tok.word)
            elif tok.kind == "redirect":
                self.redirect_target(tok, command)
            elif tok.kind == "op" and tok.text == "(" and len(command.words) == 1 \
                    and NAME.match(command.words[0].raw.replace("-", "_")):
                close = self.token()
                if close is None or close.kind != "op" or close.text != ")":
                    raise Refused("name( with no )")
                self.define(command.words[0])
                return None
            else:
                break
            tok = self.token()
        self.resolve(command)
        return tok

    def define(self, word):
        self.s.functions.add(word.raw)
        self.pending_function = word.raw

    # ---- what a command runs ---------------------------------------------
    def handed(self, raw):
        """Whether RAW expands a parameter the current function was handed,
        or a name it assigned from one."""
        fn = self.current_function()
        if fn is None:
            return False
        return bool(POSITIONAL.search(raw)) or any(
            re.search(r"\$\{?" + re.escape(n) + r"\b", raw) for n in self.s.arg_names.get(fn, ()))

    def note_assignment(self, word):
        if ASSIGNMENT.match(word.raw) and self.handed(word.raw.split("=", 1)[1]):
            name = re.match(r"[A-Za-z_][A-Za-z0-9_]*", word.raw).group(0)
            self.s.arg_names.setdefault(self.current_function(), set()).add(name)

    def resolve(self, command, external=False, expanded=frozenset()):
        """Read what COMMAND runs. EXTERNAL: a wrapper execs it, so it is a
        program, which no builtin, keyword or function can be. EXPANDED: the
        arrays already read in place, which are not read again, and whose
        elements are never assignments, as bash reads them."""
        words = command.words
        k = 0
        while not expanded and k < len(words) and ASSIGNMENT.match(words[k].raw):
            self.note_assignment(words[k])
            k += 1
        if k >= len(words):
            return
        # What runs here is never a function: behind command, a wrapper or a
        # path, or in a new shell's code.
        skip_functions = external or self.fresh
        while k < len(words):
            w = words[k]
            line = self.s.line(w.pos)
            m = re.match(r'^"?\$\{([A-Za-z_][A-Za-z0-9_]*)\[@\]\}"?$', w.raw)
            if m:
                self.array_run(m.group(1), w, line, words[k + 1:], external, expanded)
                return
            if w.dynamic:
                # **A command it was handed**: "$@", "$1", or a name it took
                # from them, as `"$c" "$@"` runs after `local c=$1`, which
                # OWN_WRAPPERS fences. Any other word it cannot name is fenced
                # by DYNAMIC.
                if self.handed(w.raw):
                    self.s.runs_args.setdefault(self.current_function(), line)
                    self.s.refs.append(("handed", w.raw, line, w.pos))
                else:
                    self.s.refs.append(("dynamic", w.raw, line, w.pos))
                return
            name = w.value
            if "/" in name:
                if os.path.dirname(name) not in BIN_DIRS:
                    self.s.refs.append(("dynamic", w.raw, line, w.pos))
                    return
                # **A program by its path in a bin directory** (`/usr/bin/env
                # hostname`): read by its name, and always a program, so the
                # command a wrapper runs, and an unread runner, are read as
                # they are by name.
                name = os.path.basename(name)
                external = skip_functions = True
            rest = words[k + 1:]
            if name == "time":
                # **The program time**: command() reads the keyword at a
                # command's start, so a time here (after an assignment or a
                # redirect, quoted, escaped, behind command, a wrapper or an
                # array) is the program, which runs a command of its own and
                # which no copied script names (UNREAD_RUNNERS).
                self.s.refs.append(("call", name, line, w.pos))
                self.s.refusals.append((line, f"this reader does not follow what {name} runs"))
                return
            if external and (name in BUILTINS or name in KEYWORDS):
                # **What a wrapper execs is a program** (`xargs printf`,
                # `sudo cd`): looked for on the list, as any program is.
                self.s.refs.append(("call", name, line, w.pos))
                return
            if name in self.scope and not skip_functions:
                k = k + 1 + self.own_skip(self.scope[name], rest)
                external = skip_functions = True
                continue
            if name in ("command",) and not external:
                # command skips functions, never builtins. Its options pass by
                # OPTIONS, and -v looks the words past them up.
                skip_functions = True
                read = self.tabled(name, rest)
                if read is None:
                    return
                if "lookup" in read[2]:
                    for looked in rest[read[0]:]:
                        self.lookup(looked)
                    return
                k = k + 1 + read[0]
                continue
            if name in ("enable", "alias") or name == "hash" and any(re.fullmatch(r"-[A-Za-z]*p[A-Za-z]*", a.value)
                                                                     for a in rest) \
                    or name == "shopt" and any(a.value == "expand_aliases" for a in rest):
                self.s.refusals.append((line, f"this reader does not follow {name}, which changes what a name runs"))
                return
            if name in ("type", "hash"):
                for looked in rest:
                    if not looked.value.startswith("-"):
                        self.lookup(looked)
                return
            if name == "builtin":
                # The builtin it names, never a function.
                k, skip_functions = k + 1, True
                continue
            if name == "exec":
                read = self.tabled(name, rest)
                if read is None:
                    return
                k = k + 1 + read[0]
                external = skip_functions = True
                continue
            if name in ("eval",):
                for arg in rest:
                    self.code_string(arg, fresh=False)
                return
            if name == "trap":
                if rest and rest[0].value == "--":
                    rest = rest[1:]
                if rest and rest[0].value not in ("-", "") and not rest[0].value.startswith("-"):
                    self.code_string(rest[0], fresh=False)
                return
            if name in ("source", "."):
                if rest:
                    m = re.search(r"/([A-Za-z0-9_.+-]+)\"?$", rest[0].raw)
                    if m and ("BASH_SOURCE" in rest[0].raw or "$0" in rest[0].raw):
                        self.s.sources.append((m.group(1), line))
                return
            if name in ("local", "declare", "typeset", "readonly", "export"):
                for arg in rest:
                    self.note_assignment(arg)
            if name in BUILTINS or name in KEYWORDS:
                return
            if not skip_functions and (name in self.s.functions or name in self.functions):
                return
            self.s.refs.append(("call", name, line, w.pos))
            if name in UNREAD_RUNNERS:
                self.s.refusals.append((line, f"this reader does not follow what {name} runs"))
                return
            j = self.wrapped(name, rest)
            if j is None:
                return
            k = k + 1 + j
            external = skip_functions = True

    def array_run(self, name, w, line, rest, external, expanded):
        """**An array run as a command** (verify-load's LDD_ENV), read in each
        state its appends can leave, or refused. Fenced: every mention of the
        name in the script is NAME=( ), NAME+=( ) or ${NAME[...]}, and none
        stands in another shell file beside it or a file it sources, so no
        other write (an element, a scalar, unset, mapfile, read -a) can reach
        the run. There is one assignment and at most MAX_APPENDS appends, all
        in the run's own function or all at the top level, since bash's local
        reaches the functions a function calls, and none in a loop, which can
        repeat it. The assignment is established (see established()) and
        stands earlier in the text than the run, and the run is not in a new
        shell's code, which inherits no array. An append may stand under a condition that skips it, or
        later in the text than the run, so the command is read in every
        subset of the appends, in their order. An array run inside another's
        run is refused, which bounds the reading."""
        why = None
        entries = [(scope, entry) for (scope, n), recorded in self.arrays.items() if n == name for entry in recorded]
        scopes = {scope for scope, _ in entries}
        assigned = [entry for _, entry in entries]
        mention = r"(?<![A-Za-z0-9_])" + name + r"(?![A-Za-z0-9_])"
        known = r"(?<![A-Za-z0-9_])" + name + r"\+?=\(|\$\{[#!]?" + name + r"\["
        if self.fresh:
            why = "run in a new shell's code, which inherits none of the script's arrays"
        elif expanded:
            why = "run inside another array's run"
        elif len(re.findall(mention, self.s.text)) != len(re.findall(known, self.s.text)) \
                or re.search(mention, beside(self.s.path, tuple(n for n, _ in self.s.sources))):
            why = f"written elsewhere than {name}=( ), {name}+=( ) and ${{{name}[...]}}, or beside this script"
        elif not (len(scopes) == 1 and scopes <= {self.current_function(), None}):
            why = "assigned nowhere, or outside the run's function, or in more than one scope"
        elif assigned[0][0] or not all(e[0] for e in assigned[1:]) or len(assigned) - 1 > MAX_APPENDS:
            why = f"not one assignment and at most {MAX_APPENDS} appends"
        elif any(e[2] for e in assigned):
            why = "assigned or appended in a loop"
        elif not assigned[0][3] or assigned[0][4] > w.pos:
            why = ("assigned where it may not run before the run: not a statement of its own at the top of its "
                   "scope, or later in the text")
        if why is not None:
            self.s.refusals.append((line, f"this reader does not follow {w.raw} run as a command, since it is {why}"))
            return
        first, appends = assigned[0][1], [e[1] for e in assigned[1:]]
        for mask in range(1 << len(appends)):
            run = Command()
            run.words = first + [e for i, elements in enumerate(appends) if mask >> i & 1 for e in elements] + rest
            self.resolve(run, external, expanded | {name})

    def lookup(self, word):
        if word.dynamic:
            return
        name = os.path.basename(word.value) if os.path.dirname(word.value) in BIN_DIRS else word.value
        if "/" in name or name in BUILTINS or name in KEYWORDS:
            return
        if name in self.s.functions or name in self.functions:
            return
        self.s.refs.append(("lookup", name, self.s.line(word.pos), word.pos))

    def own_skip(self, grammar, rest):
        j = 0
        for part in grammar:
            if part == "NAME=":
                while j < len(rest) and ASSIGNMENT.match(rest[j].value):
                    j += 1
            elif part == "ARG":
                j += 1
            else:
                flag, *arg = part.split()
                if j < len(rest) and rest[j].value == flag:
                    j += 1 + len(arg)
        return j

    def row(self, name, w):
        """The reading OPTIONS gives NAME's word W, its use noted by line, or
        None, with the line refused, where no row holds it. A word the shell
        expands is never a row, since its value is not the word as written
        (`-u$X` reads as -u here)."""
        line = self.s.line(w.pos)
        found = None if w.dynamic else OPTIONS.get((name, w.value))
        if found is None:
            self.s.refusals.append((line, f"this reader does not follow {name} {w.raw}, a spelling OPTIONS does "
                                          "not hold"))
            return None
        self.s.options_used.add((name, w.value, line))
        return found[0]

    def tabled(self, name, rest):
        """NAME's options in REST, each read by its row in OPTIONS: before
        its first operand, or anywhere for a program in ANYWHERE, where tar's
        first word is always options. Returns (the index past the options,
        the operands' indexes, the readings met), or None where a spelling
        has no row or lacks its argument, refused by its line."""
        anywhere = name in ANYWHERE
        j, operands, marks = 0, [], set()
        while j < len(rest):
            w = rest[j]
            if not (w.value.startswith("-") or name == "tar" and j == 0):
                if not anywhere:
                    break
                operands.append(j)
                j += 1
                continue
            reading = self.row(name, w)
            if reading is None:
                return None
            if reading in ("argument", "code"):
                if j + 1 >= len(rest):
                    self.s.refusals.append((self.s.line(w.pos), f"this reader does not follow {name} {w.raw} "
                                                                "with its argument missing"))
                    return None
                if reading == "code":
                    self.code_string(rest[j + 1])
                j += 2
                continue
            marks.add(reading)
            j += 1
        if not anywhere:
            operands = list(range(j, len(rest)))
        return j, operands, marks

    def wrapped(self, name, rest):
        """The index in REST of the command NAME runs, or None when NAME runs
        none this reader can name (code strings it reads itself). Its options
        pass only by OPTIONS, and a leaf outside FENCED runs nothing whatever
        its options."""
        if name not in WRAPPERS and name not in FENCED:
            return None
        here = rest[0].pos if rest else self.i

        def refuse(why):
            self.s.refusals.append((self.s.line(here), f"this reader does not follow {why}"))
            return None

        if name == "find":
            # find's own options stand before its one starting point, as
            # every copied script gives it, and every word past it is a row:
            # each -exec runs the words to its ; or +.
            j = 0
            while j < len(rest) and OPTIONS.get((name, rest[j].value), ("",))[0] == "leading":
                self.row(name, rest[j])
                j += 1
            if j < len(rest) and not (rest[j].value.startswith("-") or rest[j].value in ("(", "!")):
                j += 1
            while j < len(rest):
                reading = self.row(name, rest[j])
                if reading in (None, "leading"):
                    return None if reading is None else refuse(f"find {rest[j].value} past its starting points")
                if reading == "argument":
                    if j + 1 >= len(rest):
                        return refuse(f"find {rest[j].raw} with its argument missing")
                    j += 2
                elif reading == "command":
                    end = next((e for e in range(j + 1, len(rest)) if rest[e].value in (";", "+")), len(rest))
                    run = Command()
                    run.words = rest[j + 1:end]
                    self.resolve(run, external=True)
                    j = end + 1
                else:
                    j += 1
            return None
        read = self.tabled(name, rest)
        if read is None:
            return None
        j, operands, marks = read
        if name == "sh":
            # The code string is the first word past the options.
            if "code flag" in marks:
                if j >= len(rest):
                    raise Refused("sh -c with no code string")
                self.code_string(rest[j])
                return None
            if j < len(rest):
                return None  # a script, run by its path
            # **The shell reads its standard input**: its own heredoc, read
            # now or when its body comes, or nothing this reader can follow.
            if self.cur is not None and self.cur.heredocs:
                for start, end, _ in self.cur.heredocs:
                    Reader(self.s, start, end, self.scope, self.functions, self.current_function(),
                           arrays=self.arrays, depth=self.depth + 1, loops=self.loops, fresh=True).read()
                return None
            if self.cur is not None and any(c is self.cur for c, _, _, _ in self.heredocs):
                self.cur.shell_reads = True
                return None
            raise Refused(f"{name} reading a standard input that is not its own heredoc")
        if name in ("sudo", "env"):
            while j < len(rest) and ASSIGNMENT.match(rest[j].value):
                j += 1
        if name in ("sudo", "env", "xargs"):
            return j if j < len(rest) else None
        if name == "visudo" and not any(re.fullmatch(r"-[A-Za-z]*c[A-Za-z]*", a.value) for a in rest):
            return refuse("visudo without -c, which opens an editor")
        if name == "pacman" and not (rest and not rest[0].dynamic and rest[0].value == "-Q"):
            return refuse("pacman without -Q first, the query, which runs no hooks")
        if name == "awk" and operands:
            program = rest[operands[0]]
            if program.dynamic:
                return refuse("awk with a program the shell expands (a variable or a substitution in it), whose "
                              "text this reader does not see")
            if re.search(r"system|(?<!\|)\|(?!\|)", program.value):
                return refuse("awk with system() or a pipe in its program, which runs a program")
        if name == "sed" and operands and rest[operands[0]].dynamic:
            return refuse("sed with a script the shell expands (a variable or a substitution in it), whose text this "
                          "reader does not see")
        if name == "sed" and operands:
            # A backslash is read only with the character it escapes, as sed
            # reads it, so no run of backslashes can be split two ways and the
            # match stays linear.
            addr = r"(?:\d+|\$|/(?:\\.|[^/\\])*/)"
            plain = re.compile(r"(?:" + addr + r"(?:," + addr + r")?)?[pdq]"
                               r"|(?:" + addr + r"(?:," + addr + r")?)?s(?P<d>[^\\\n])(?:\\.|(?!(?P=d))[^\\\n])*(?P=d)"
                               r"(?:\\.|(?!(?P=d))[^\\\n])*(?P=d)[gpI0-9]*")
            if not plain.fullmatch(rest[operands[0]].value):
                return refuse("sed past its s, p, d and q commands, whose e runs a program")
        return None
