"""**The files a deploy script reaches beside itself** (#607), as
program_check.py's --copy check and DeployedCopyTests read them: `beside`,
the anchors a script names its own directory by (HERE), the sibling names it
joins to them (SIBLING_NAME), `siblings`, and `moves_to_itself`, which
refuses a change to the script's own directory.

It is no module of its own: program_check.py runs it inside its namespace,
after program_check_tables.py.
"""
import os
import re


def beside(path, sourced):
    """The text of every other shell file beside PATH, and of each file it
    sources by name, for the array fence. Read at each use, since a file may
    change between two checks in one process."""
    here = os.path.dirname(os.path.abspath(path))
    names = {n for n in os.listdir(here) if n.endswith(".sh")} | set(sourced)
    texts = []
    for n in sorted(names - {os.path.basename(path)}):
        try:
            with open(os.path.join(here, n)) as f:
                texts.append(f.read())
        except OSError:
            pass
    return "\n".join(texts)


HERE = r"(?:BASH_SOURCE|\$0\b|\$\{0[^A-Za-z0-9_]|__file__)"
SIBLING_NAME = r"[/\"']([A-Za-z0-9_.+-]+\.(?:sh|py))\b"


def siblings(path):
    """**The files a script reaches beside itself** (#607): each name a line
    outside comments joins to the script's own directory, by BASH_SOURCE or
    $0 in shell and __file__ in Python, or by a name assigned from one
    (`HERE=$(dirname "$0")`, `here = Path(__file__).parent`), after a / or a
    quote (`"$HERE/<name>.sh"`, `here / "<name>.py"`, `os.path.join(here, "<name>.py")`)."""
    with open(path) as f:
        lines = [line for line in f.read().split("\n") if not line.lstrip().startswith("#")]
    anchors = [HERE]
    while True:
        anchor = "(?:" + "|".join(anchors) + ")"
        named = {m.group(1) for line in lines
                 for m in [re.match(r"\s*(?:(?:local|readonly|declare|export)\s+(?:-\S+\s+)*)?"
                                    r"([A-Za-z_][A-Za-z0-9_]*)\s*=(.*)", line)]
                 if m and re.search(anchor, m.group(2))}
        more = [r"\$\{?" + n + r"\b" if not str(path).endswith(".py") else r"\b" + n + r"\b" for n in sorted(named)]
        if len(more) + 1 == len(anchors):
            break
        anchors = [HERE] + more
    for line in lines:
        if moves_to_itself(line, anchor, str(path).endswith(".py")):
            raise ValueError(f"{path}: a change to the script's own directory, after which a relative path "
                             f"reaches a sibling this reader cannot name (name it through the directory "
                             f"instead): {line.strip()}")
    found = re.compile(anchor + r"[^\n]*?" + SIBLING_NAME)
    return sorted({n for line in lines for n in found.findall(line)} - {os.path.basename(path)})


def moves_to_itself(line, anchor, python):
    """Whether LINE changes directory to the script's own: a cd or pushd, or
    os.chdir in Python, whose argument holds the anchor, outside a $( ) (the
    `HERE=$(cd "$(dirname "$0")" && pwd)` idiom changes only the
    substitution's directory)."""
    for m in re.finditer(r"\bos\.chdir\(" if python else r"(?<![\w.-])(?:cd|pushd)\s", line):
        stack, k = [], 0
        while k < m.start():
            if line.startswith("$(", k):
                stack.append("$")
                k += 2
                continue
            if line[k] == "(":
                stack.append("(")
            elif line[k] == ")" and stack:
                stack.pop()
            k += 1
        if "$" not in stack and re.search(anchor, re.split(r"[;&|]", line[m.end():], maxsplit=1)[0]):
            return True
    return False
