"""Runs a test file of scripts/ on all cores: `sys.exit(parallel_tests.main(__file__))` under
`if __name__ == "__main__"`.

For files whose tests start programs in scratch folders of their own and share nothing.
Each test is a task; a class with a `setUpClass` stays one, so that what it makes is made once.
With other arguments than a folder (`-v`, `-k NAME`, a test's name) it is plain `unittest.main()`.
"""
import importlib.util
import io
import os
import sys
import time
import unittest
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

_module = None


def _load(path):
    """The test file as a module, in this process."""
    global _module
    name = Path(path).stem
    spec = importlib.util.spec_from_file_location(name, path)
    _module = sys.modules[name] = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(_module)
    return _module


def _flatten(suite):
    for item in suite:
        if isinstance(item, unittest.TestSuite):
            yield from _flatten(item)
        else:
            yield item


def tasks(module):
    """What to run, each with how many tests it has: `Class.test`, or `Class` for one with a setUpClass."""
    count = {}
    for test in _flatten(unittest.defaultTestLoader.loadTestsFromModule(module)):
        kind = type(test)
        shared = kind.setUpClass.__func__ is not unittest.TestCase.setUpClass.__func__
        name = kind.__qualname__ if shared else f"{kind.__qualname__}.{test._testMethodName}"
        count[name] = count.get(name, 0) + 1
    return count


def _run(name):
    """One task in a worker: (tests run, skipped, passed, report)."""
    stream = io.StringIO()
    suite = unittest.defaultTestLoader.loadTestsFromName(name, _module)
    result = unittest.TextTestRunner(stream=stream, verbosity=0).run(suite)
    return result.testsRun, len(result.skipped), result.wasSuccessful(), stream.getvalue()


def main(path):
    """The exit code: 0 when every test of the file ran and passed."""
    # A folder is the repository to look at, which the test file reads itself.
    if any(not os.path.isdir(arg) for arg in sys.argv[1:]):
        return unittest.main(module="__main__")
    wanted = tasks(_load(path))
    cores = os.cpu_count() or 1
    start = time.monotonic()
    # What has a setUpClass is long: first, so that it does not run on alone at the end.
    order = sorted(wanted, key=lambda name: "." in name)
    with ProcessPoolExecutor(max_workers=cores, initializer=_load, initargs=(path,)) as pool:
        results = list(pool.map(_run, order))
    ran = skipped = 0
    failed = []
    for name, (n, left_out, ok, report) in zip(order, results):
        ran += n
        skipped += left_out
        # A test that is left out counts as run, unless its whole class is; one that nobody ran must not pass.
        if not ok or n != wanted[name] and not (n == 0 and left_out):
            failed.append(name)
            print(f"=== {name}: {n} of {wanted[name]} ran\n{report}")
    print(f"Ran {ran} tests in {time.monotonic() - start:.1f}s on {cores} cores: "
          + (f"FAILED ({len(failed)})" if failed or not ran else "OK") + (f", {skipped} skipped" if skipped else ""))
    return 1 if failed or not ran else 0
