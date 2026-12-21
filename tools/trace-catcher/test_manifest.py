#!/usr/bin/env python3
"""The catcher's manifest: every Python file here imports the standard library and
its own siblings alone, so it shares no type and no code with the service, the way
Weaver Web's catcher will not.

Run: `python3 tools/trace-catcher/test_manifest.py`. Standard library alone.
"""

import ast
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def imports(path):
    with open(path, encoding="utf-8") as f:
        tree = ast.parse(f.read(), path)
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            for alias in node.names:
                yield alias.name.split(".")[0], node.lineno
        elif isinstance(node, ast.ImportFrom):
            if node.level:
                yield ".", node.lineno
            else:
                yield node.module.split(".")[0], node.lineno


def foreign(directory):
    """Every import in the directory's Python files of a module that is neither the
    standard library's nor a sibling file's, as `<file>:<line> imports <module>`."""
    files = sorted(f for f in os.listdir(directory) if f.endswith(".py"))
    siblings = {f[:-3] for f in files}
    out = []
    for name in files:
        for module, line in imports(os.path.join(directory, name)):
            if module not in sys.stdlib_module_names and module not in siblings:
                out.append(f"{name}:{line} imports {module}")
    return out


class Manifest(unittest.TestCase):
    def test_standard_library_and_siblings_alone(self):
        self.assertIn("feed.py", os.listdir(HERE))
        self.assertEqual(foreign(HERE), [])

    def test_the_check_names_a_foreign_import(self):
        # The check itself fires: a file importing a module of no standard library and
        # no sibling is named, as is a relative import, while a sibling and the
        # standard library pass.
        with tempfile.TemporaryDirectory() as d:
            with open(os.path.join(d, "a.py"), "w") as f:
                f.write("import json\nimport b\nimport weaver_types\n"
                        "from serde import x\nfrom . import c\n")
            with open(os.path.join(d, "b.py"), "w") as f:
                f.write("import os.path\n")
            self.assertEqual(foreign(d), ["a.py:3 imports weaver_types",
                                          "a.py:4 imports serde", "a.py:5 imports ."])


if __name__ == "__main__":
    unittest.main()
