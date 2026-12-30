#!/usr/bin/env python3
"""Tests for scripts/smoke-test.sh: its parts that read the session's log,
run against a stand-in for scoot that is slow to write it."""
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "smoke-test.sh"
CAPITAL = "config: [binds] `A`: a single capital letter names the unshifted key"
BROKEN = "could not use config file"

# Its socket is there at once, the log line half a second later, and an answer
# only after that, as with scoot. It never has a window.
SCOOT = """#!/usr/bin/env python3
import os, socket, sys, time
if sys.argv[1] == "msg":
    s = socket.socket(socket.AF_UNIX)
    s.settimeout(10)
    s.connect(os.environ["SCOOT_SOCKET"])
    s.recv(1)
    print('{"windows": []}')
    sys.exit(0)
s = socket.socket(socket.AF_UNIX)
s.bind(sys.argv[sys.argv.index("--socket") + 1])
s.listen()
time.sleep(0.5)
print(os.environ["SAYS"], flush=True)
while True:
    s.accept()[0].sendall(b"x")
"""


class ReadsTheLog(unittest.TestCase):
    def part(self, function, prefix, says):
        """The output of one part of the script, up to its first wait for a window."""
        body = re.search(rf"^{function}\(\) \{{\n.*?^\}}$", SCRIPT.read_text(), re.M | re.S).group()
        with tempfile.TemporaryDirectory() as tmp:
            scoot = Path(tmp) / "scoot"
            scoot.write_text(SCOOT)
            scoot.chmod(0o755)
            quick = "seq() { command seq 1 $(($2 > 60 ? 1 : $2)); }"
            code = f"set -euo pipefail\n{quick}\n{body}\n( {function} ) || exit 1\n"
            env = dict(os.environ, SCOOT=str(scoot), SAYS=says)
            env.update({f"{prefix}_SOCK": f"{tmp}/s", f"{prefix}_LOG": f"{tmp}/log",
                        f"{prefix}_TEMPLATE": f"{tmp}/config.XXXXXX"})
            return subprocess.run(["bash", "-c", code], env=env, capture_output=True, text=True,
                                  timeout=60).stdout

    def test_a_warning_written_after_the_socket_is_there_is_seen(self):
        self.assertIn("ok: the capital-letter fold was logged",
                      self.part("run_capital_bind_test", "CAPITAL", CAPITAL))
        self.assertIn("ok: the fallback to defaults was logged",
                      self.part("run_broken_config_test", "BROKEN", BROKEN))

    def test_a_session_that_never_warns_fails(self):
        for function, prefix in (("run_capital_bind_test", "CAPITAL"), ("run_broken_config_test", "BROKEN")):
            with self.subTest(function):
                self.assertRegex(self.part(function, prefix, "scoot is up"), "BUG: no (warning|log message)")


if __name__ == "__main__":
    unittest.main()
