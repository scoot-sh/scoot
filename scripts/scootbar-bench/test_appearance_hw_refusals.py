"""What scripts/scootbar-appearance-hw-test.sh refuses, it refuses with a status of
its own and with nothing written: so "--tty" by mistake, from inside a desktop,
touches neither the seat nor the disk."""

import os
import subprocess
import tempfile
import unittest

SCRIPT = os.path.join(os.path.dirname(os.path.realpath(__file__)), "../scootbar-appearance-hw-test.sh")


class Refusals(unittest.TestCase):
    def refused(self, status, words, **env):
        with tempfile.TemporaryDirectory() as top:
            out = top + "/out"
            # No seat and no binary of this machine is in reach, should it go on.
            env = {
                "PATH": os.environ.get("PATH", ""),
                "XDG_RUNTIME_DIR": top,
                "HOME": top,
                "SCOOT": top + "/none",
                "SCOOTBAR_HW_OUT": out,
                **env,
            }
            ran = subprocess.run(["bash", SCRIPT], env=env, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=60)
            self.assertEqual(ran.returncode, status, ran.stderr)
            self.assertIn(words, ran.stderr)
            self.assertEqual(os.listdir(top), [])

    def test_the_seat_is_not_taken_from_a_desktop_that_runs(self):
        for name in "WAYLAND_DISPLAY", "DISPLAY":
            with self.subTest(name):
                self.refused(3, "refusing --tty", SCOOTBAR_HW_MODE="--tty", **{name: "x"})

    def test_a_wrong_size_or_mode(self):
        for name, value in (
            ("SCOOTBAR_HW_SIZE", "size"),
            ("SCOOTBAR_HW_SIZE", "10x"),
            ("SCOOTBAR_HW_SIZE", "1600"),
            ("SCOOTBAR_HW_SIZE", "-1x5"),
            ("SCOOTBAR_HW_MODE", "--x"),
        ):
            with self.subTest(value):
                self.refused(2, name, **{name: value})

    def test_a_font_that_is_no_font_file(self):
        for value in "/nonexistent/DejaVuSans.ttf", os.path.dirname(SCRIPT), os.path.realpath(__file__):
            with self.subTest(value):
                self.refused(2, "SCOOTBAR_HW_FONT", SCOOTBAR_HW_FONT=value)

    def test_a_wrong_list_of_outputs(self):
        for value in "eDP-1 DP-1", "eDP-1,", ",eDP-1", "a,,b", 'a"b', "a;b":
            with self.subTest(value):
                self.refused(2, "SCOOTBAR_HW_OUTPUTS", SCOOTBAR_HW_OUTPUTS=value)


if __name__ == "__main__":
    unittest.main()
