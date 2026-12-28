"""Runs Python unit tests (tests/unit/test_*.py), every test class in its own
process and several at once: the same tests `unittest discover` finds.

Usage: python3 scripts/checks/python_tests.py [FILE...]"""

import os
import re
import subprocess
import sys
import time
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TESTS = ROOT / "tests/unit"


def each(suite):
    for test in suite:
        if isinstance(test, unittest.TestSuite):
            yield from each(test)
        else:
            yield test


def groups(files):
    """{(module, class): how many tests} of the given files, or of all."""
    sys.path.insert(0, str(TESTS))
    loader = unittest.TestLoader()
    found = {}
    for file in files or sorted(TESTS.glob("test_*.py")):
        for test in each(loader.loadTestsFromName(Path(file).stem)):
            key = (type(test).__module__, type(test).__qualname__)
            if key[0] == "unittest.loader":
                # The file could not be imported: `unittest` says why.
                key = (Path(file).stem, "")
            found[key] = found.get(key, 0) + 1
    if loader.errors:
        print("\n".join(loader.errors))
    return found, bool(loader.errors)


def run(group):
    (module, name), count = group
    began = time.monotonic()
    done = subprocess.run([sys.executable, "-m", "unittest", "-v", f"{module}.{name}" if name else module], cwd=ROOT, text=True,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env={**os.environ, "PYTHONDONTWRITEBYTECODE": "1",
                                                                       "PYTHONPATH": os.pathsep.join(filter(None, (str(TESTS), os.environ.get("PYTHONPATH"))))})
    ran = sum(map(int, re.findall(r"^Ran (\d+) tests? in", done.stdout, re.M)))
    return module, name, count, ran, done, time.monotonic() - began


def main(files):
    found, broken = groups(files)
    total, skipped, failed = 0, [], broken or not found
    with ThreadPoolExecutor(max(2, os.cpu_count() or 2)) as pool:
        for module, name, count, ran, done, seconds in pool.map(run, found.items()):
            total += ran
            skipped += re.findall(r"\.\.\. skipped (.*)$", done.stdout, re.M)
            wrong = done.returncode != 0 or ran != count
            failed |= wrong
            print(f"{'FAILED' if wrong else 'ok'}  {seconds:5.1f} s  {module}.{name}: {ran} of {count} tests")
            if wrong:
                print(done.stdout)
    for why in sorted(set(skipped)):
        print(f"SKIPPED {skipped.count(why)}: {why}")
    print(f"Ran {total} tests, {len(skipped)} skipped")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
