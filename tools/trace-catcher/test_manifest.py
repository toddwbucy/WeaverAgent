#!/usr/bin/env python3
"""The catcher's manifest: every Python file here imports the standard library and
its own siblings alone, so it shares no type and no code with the service, the way
Weaver Web's catcher will not.

Run: `python3 tools/trace-catcher/test_manifest.py`. Standard library alone.
"""

import ast
import os
import sys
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


class Manifest(unittest.TestCase):
    def test_standard_library_and_siblings_alone(self):
        files = sorted(f for f in os.listdir(HERE) if f.endswith(".py"))
        siblings = {f[:-3] for f in files}
        self.assertIn("feed", siblings)
        foreign = []
        for name in files:
            for module, line in imports(os.path.join(HERE, name)):
                if module not in sys.stdlib_module_names and module not in siblings:
                    foreign.append(f"{name}:{line} imports {module}")
        self.assertEqual(foreign, [])

    def test_the_check_names_a_foreign_import(self):
        # The check itself fires: a module of no standard library is named.
        self.assertNotIn("weaver_types", sys.stdlib_module_names)
        self.assertIn("json", sys.stdlib_module_names)
        tree = list(imports(__file__))
        self.assertIn(("ast", 9), tree)


if __name__ == "__main__":
    unittest.main()
