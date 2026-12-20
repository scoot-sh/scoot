#!/usr/bin/env python3
"""Tests for packaging/scootgreet/fill-scripts and check-installed.

Run: python3 packaging/scootgreet/test_fill_scripts.py (ci.yml's repo-rules
job). Stdlib only; runs the real scripts with /bin/sh on stand-ins, never
greetd.
"""

import os
import re
import shutil
import stat
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
FILL = HERE / "fill-scripts"
CHECK = HERE / "check-installed"
TEMPLATES = HERE.parent.parent / "crates/scootgreet/scripts"
FILES = ("scootgreet-greeter", "scootgreet-fallback", "scootgreet.conf",
         "greetd-config.toml.example")
PATH_LINE = 'PATH="${PATH:+$PATH:}/usr/local/bin:/usr/bin:/bin"; export PATH'
PATH_NOTE = ("# Set by the package: greetd gives its greeter only what its PAM",
             "# service sets, which need not hold date and sleep.")


def run(*args, env=None):
    return subprocess.run(["sh", *map(str, args)], capture_output=True,
                          text=True, env=env, check=False)


def fill(out, *extra, agreety="/usr/sbin/agreety", user="_greetd"):
    return run(FILL, "--out", out, "--agreety", agreety,
               "--greeter-user", user, *extra)


def assignments(text):
    """NAME='value' lines, as the shell reads them."""
    found = {}
    for line in text.splitlines():
        m = re.match(r"^([a-z]+)=('.*')$", line)
        if m:
            value = subprocess.run(
                ["sh", "-c", f"v={m.group(2)}; printf %s \"$v\""],
                capture_output=True, text=True, check=True).stdout
            found[m.group(1)] = value
    return found


def executable(path, text):
    path.write_text(text)
    path.chmod(0o755)


class Scratch(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp(prefix="sgfill-"))
        self.addCleanup(shutil.rmtree, self.dir, True)
        self.out = self.dir / "out"


class FillTest(Scratch):
    def test_fills_every_name_and_writes_four_files(self):
        p = fill(self.out)
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(sorted(os.listdir(self.out)), sorted(FILES))
        greeter = (self.out / "scootgreet-greeter").read_text()
        fallback = (self.out / "scootgreet-fallback").read_text()
        self.assertEqual(assignments(greeter), {
            "scootgreet": "/usr/bin/scootgreet",
            "cage": "/usr/bin/cage",
            "fallback": "/usr/bin/scootgreet-fallback",
            "log": "/var/lib/scootgreet/fallback.log",
        })
        self.assertEqual(assignments(fallback), {
            "agreety": "/usr/sbin/agreety",
            "session": "/usr/bin/scoot-session",
        })
        for name in ("scootgreet-greeter", "scootgreet-fallback"):
            mode = stat.S_IMODE((self.out / name).stat().st_mode)
            self.assertEqual(mode, 0o755, name)
            text = (self.out / name).read_text()
            # The PATH line comes before the first assignment, once.
            self.assertEqual(text.count(PATH_LINE), 1, name)
            first = min(text.index(f"\n{n}=") for n in assignments(text))
            self.assertLess(text.index(PATH_LINE), first, name)
            # Nothing else of the template changed.
            template = (TEMPLATES / name).read_text()
            rest = [line for line in text.splitlines()
                    if not re.match(r"^[a-z]+='", line)
                    and line != PATH_LINE and line not in PATH_NOTE]
            want = [line for line in template.splitlines()
                    if not re.match(r"^[a-z]+=@[a-z]+@$", line)]
            self.assertEqual(rest, want, name)

    def test_the_tmpfiles_entry_and_the_example_name_the_greeter_user(self):
        p = fill(self.out, user="greeter")
        self.assertEqual(p.returncode, 0, p.stderr)
        conf = (self.out / "scootgreet.conf").read_text().splitlines()
        self.assertEqual([line for line in conf if not line.startswith("#")],
                         ["d /var/lib/scootgreet 0700 greeter greeter -"])
        example = (self.out / "greetd-config.toml.example").read_text()
        self.assertIn('\n[default_session]\ncommand = "/usr/bin/scootgreet-greeter"\nuser = "greeter"\n', example)
        self.assertIn("The text login starts /usr/bin/scoot-session.", example)

    def test_a_session_with_quotes_and_spaces_survives(self):
        session = "/opt/my session/it's $HOME `id`"
        p = fill(self.out, "--session", session)
        self.assertEqual(p.returncode, 0, p.stderr)
        fallback = (self.out / "scootgreet-fallback").read_text()
        self.assertEqual(assignments(fallback)["session"], session)

    def path_seen_by_agreety(self, with_line, path):
        """Run the filled text login with agreety a stand-in that records
        where sleep and date resolve, under the PATH greetd gave it."""
        out = self.dir / ("with" if with_line else "without")
        record = self.dir / "record"
        record.unlink(missing_ok=True)
        agreety = self.dir / "agreety"
        executable(agreety, "#!/bin/sh\n{ command -v sleep; command -v date; echo \"PATH=$PATH\"; } >"
                   + str(record) + "\nexit 0\n")
        p = fill(out, agreety=str(agreety))
        self.assertEqual(p.returncode, 0, p.stderr)
        script = out / "scootgreet-fallback"
        if not with_line:
            script.write_text(script.read_text().replace(PATH_LINE + "\n", ""))
        env = {} if path is None else {"PATH": path}
        r = subprocess.run(["/bin/sh", str(script)], env=env, capture_output=True,
                           text=True, timeout=30, check=False)
        self.assertEqual(r.returncode, 0, r.stderr)
        return record.read_text().splitlines()

    def test_the_text_login_finds_sleep_and_date_on_any_pam_path(self):
        # The matrix: the package's PATH line there or not, against a PAM
        # PATH without /usr/bin, no PATH at all, and a usual one.
        lacking = self.path_seen_by_agreety(True, "/nonexistent")
        self.assertTrue(lacking[0].endswith("/sleep"), lacking)
        self.assertTrue(lacking[1].endswith("/date"), lacking)
        self.assertTrue(lacking[2].startswith("PATH=/nonexistent:"), lacking)

        unset = self.path_seen_by_agreety(True, None)
        self.assertTrue(unset[0].endswith("/sleep"), unset)
        self.assertTrue(unset[1].endswith("/date"), unset)

        usual = self.path_seen_by_agreety(True, "/usr/bin:/bin")
        self.assertEqual(usual[2], "PATH=/usr/bin:/bin:/usr/local/bin:/usr/bin:/bin", usual)

        # Without the line, a PAM PATH that lacks them loses both: the
        # reason the line is there.
        without = self.path_seen_by_agreety(False, "/nonexistent")
        self.assertEqual(without, ["PATH=/nonexistent"])

    def test_the_greeter_dates_its_note_on_a_pam_path_without_date(self):
        p = fill(self.out)
        self.assertEqual(p.returncode, 0, p.stderr)
        log = self.dir / "fallback.log"
        marker = self.dir / "fell-back"
        stand_in = self.dir / "scootgreet"
        executable(stand_in, "#!/bin/sh\nexit 3\n")
        fallback = self.dir / "fallback"
        executable(fallback, f"#!/bin/sh\ntouch {marker}\n")
        text = (self.out / "scootgreet-greeter").read_text()
        for name, value in (("scootgreet", stand_in), ("fallback", fallback), ("log", log)):
            text = re.sub(f"(?m)^{name}='.*'$", f"{name}='{value}'", text)
        script = self.dir / "greeter"
        executable(script, text)
        r = subprocess.run(["/bin/sh", str(script)], env={"PATH": "/nonexistent"},
                           capture_output=True, text=True, timeout=30, check=False)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue(marker.exists())
        # The note is written in the background.
        deadline = time.monotonic() + 10
        while not (log.exists() and log.read_text().endswith("\n")) and time.monotonic() < deadline:
            time.sleep(0.05)
        self.assertRegex(log.read_text(), r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ scootgreet-greeter: scootgreet session exited with status 3\n$")


class RefusalTest(Scratch):
    def refused(self, p, words):
        self.assertEqual(p.returncode, 2, p.stdout + p.stderr)
        self.assertIn(words, p.stderr)
        written = [n for n in FILES if (self.out / n).exists()]
        self.assertEqual(written, [], "a refusal wrote files")

    def test_relative_paths_are_refused(self):
        self.refused(fill(self.out, agreety="agreety"), "--agreety must be an absolute path")
        self.refused(fill(self.out, "--session", "scoot-session"), "--session must start with an absolute path")

    def test_a_greeter_user_that_is_not_a_plain_name_is_refused(self):
        for user in ("two words", "-x", "a:b", "a\nb", ""):
            p = fill(self.out, user=user)
            self.assertEqual(p.returncode, 2, user)
            self.assertFalse((self.out / "scootgreet.conf").exists(), user)

    def templates(self, edit_greeter=None, edit_fallback=None):
        d = self.dir / "templates"
        d.mkdir()
        for name, edit in (("scootgreet-greeter", edit_greeter), ("scootgreet-fallback", edit_fallback)):
            text = (TEMPLATES / name).read_text()
            (d / name).write_text(edit(text) if edit else text)
        return d

    def test_a_template_without_a_line_to_fill_is_refused(self):
        d = self.templates(edit_greeter=lambda t: t.replace("\nlog=@log@\n", "\n"))
        self.refused(fill(self.out, "--templates", d), "has no 'log=@log@' line")

    def test_a_hole_left_outside_a_comment_is_refused(self):
        d = self.templates(edit_fallback=lambda t: t + 'echo "@other@"\n')
        self.refused(fill(self.out, "--templates", d), "still has a hole")

    def test_a_hole_in_a_comment_is_kept(self):
        d = self.templates(edit_fallback=lambda t: t + "# says @other@\n")
        p = fill(self.out, "--templates", d)
        self.assertEqual(p.returncode, 0, p.stderr)

    def test_a_script_that_does_not_parse_is_refused(self):
        d = self.templates(edit_greeter=lambda t: t + "if true; then\n")
        self.refused(fill(self.out, "--templates", d), "does not parse")


class CheckInstalledTest(Scratch):
    AGREETY = "/usr/bin/agreety"
    USER = "greeter"

    def tree(self):
        root = self.dir / "root"
        files = self.dir / "files"
        p = fill(files, agreety=self.AGREETY, user=self.USER)
        self.assertEqual(p.returncode, 0, p.stderr)
        (root / "usr/bin").mkdir(parents=True)
        executable(root / "usr/bin/scootgreet", "#!/bin/sh\n")
        for name in ("scootgreet-greeter", "scootgreet-fallback"):
            shutil.copy(files / name, root / "usr/bin" / name)
            (root / "usr/bin" / name).chmod(0o755)
        (root / "usr/lib/tmpfiles.d").mkdir(parents=True)
        shutil.copy(files / "scootgreet.conf", root / "usr/lib/tmpfiles.d/scootgreet.conf")
        (root / "usr/share/doc/scootgreet").mkdir(parents=True)
        shutil.copy(files / "greetd-config.toml.example", root / "usr/share/doc/scootgreet/")
        shutil.rmtree(files)
        return root

    def check(self, root, *extra):
        return run(CHECK, "--root", root, "--agreety", self.AGREETY,
                   "--greeter-user", self.USER, *extra)

    def test_a_good_tree_passes(self):
        p = self.check(self.tree())
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("ok:", p.stdout)

    def failed(self, root, words, *extra):
        p = self.check(root, *extra)
        self.assertEqual(p.returncode, 1, p.stdout + p.stderr)
        self.assertIn(words, p.stderr)

    def test_a_script_not_mode_755_fails(self):
        for name, mode in (("scootgreet-greeter", 0o644), ("scootgreet-fallback", 0o700)):
            root = self.tree()
            (root / "usr/bin" / name).chmod(mode)
            self.failed(root, f"/usr/bin/{name} has mode {mode:o}, not 755")
            shutil.rmtree(root)

    def test_a_missing_or_linked_fallback_fails(self):
        root = self.tree()
        (root / "usr/bin/scootgreet-fallback").unlink()
        self.failed(root, "/usr/bin/scootgreet-fallback is missing")
        (root / "usr/bin/scootgreet-fallback").symlink_to("scootgreet-greeter")
        self.failed(root, "/usr/bin/scootgreet-fallback is missing or not a regular file")

    def test_a_hole_or_another_value_fails(self):
        root = self.tree()
        path = root / "usr/bin/scootgreet-fallback"
        path.write_text(path.read_text().replace("agreety='/usr/bin/agreety'", "agreety=@agreety@"))
        self.failed(root, "/usr/bin/scootgreet-fallback is not the filled-in template")
        shutil.rmtree(root)
        self.failed(self.tree(), "/usr/bin/scootgreet-fallback is not the filled-in template",
                    "--session", "/usr/bin/sway")

    def test_another_greeter_user_fails(self):
        root = self.tree()
        p = run(CHECK, "--root", root, "--agreety", self.AGREETY, "--greeter-user", "_greetd")
        self.assertEqual(p.returncode, 1)
        self.assertIn("does not give /var/lib/scootgreet to the greeter user", p.stderr)

    def test_no_binary_no_tmpfiles_or_no_example_fails(self):
        for rel, words in (("usr/bin/scootgreet", "no scootgreet at /usr/bin/scootgreet"),
                           ("usr/lib/tmpfiles.d/scootgreet.conf", "no /usr/lib/tmpfiles.d/scootgreet.conf"),
                           ("usr/share/doc/scootgreet/greetd-config.toml.example", "greetd-config.toml.example")):
            root = self.tree()
            (root / rel).unlink()
            self.failed(root, words)
            shutil.rmtree(root)

    def test_the_doc_dir_is_where_the_package_puts_it(self):
        root = self.tree()
        moved = root / "usr/share/doc/packages/scootgreet"
        moved.mkdir(parents=True)
        shutil.move(root / "usr/share/doc/scootgreet/greetd-config.toml.example", moved)
        self.failed(root, "greetd-config.toml.example")
        p = self.check(root, "--doc-dir", "usr/share/doc/packages/scootgreet")
        self.assertEqual(p.returncode, 0, p.stderr)


if __name__ == "__main__":
    unittest.main(verbosity=2)
