#!/usr/bin/env python3
"""Tests for packaging/scootgreet/fill-scripts and check-installed.

Run: python3 packaging/scootgreet/test_fill_scripts.py (ci.yml's repo-rules
job). Stdlib only; runs the real scripts with /bin/sh on stand-ins, never
greetd.
"""

import os
import re
import resource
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
SYSTEM = HERE / "check-system"
TEMPLATES = HERE.parent.parent / "resources/scootgreet"
FILES = ("scootgreet-greeter", "scootgreet-fallback", "scootgreet.conf",
         "greetd-config.toml.example")
PATH_LINE = 'PATH="${PATH:+$PATH:}/usr/local/bin:/usr/bin:/bin"; export PATH'
PATH_NOTE = ("# Set by the package: greetd gives its greeter only what its PAM",
             "# service sets, which need not hold date and sleep.")


def run(*args, env=None):
    return subprocess.run(["sh", *map(str, args)], capture_output=True,
                          text=True, env=env, check=False)


def fill(out, *extra, agreety="/usr/sbin/agreety", user="_greetd", vt="7"):
    return run(FILL, "--out", out, "--agreety", agreety,
               "--greeter-user", user, *(("--vt", vt) if vt is not None else ()), *extra)


# The package's block after the text login's session line: from its note
# to the end of the login-shell guard.
FALLBACK_BLOCK = re.compile(
    r"(?ms)^# Set by the package: an admin can name another session.*?-l'\nfi\n")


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
            "settings": "/etc/scootgreet/fallback.env",
        })
        # The block comes right after the session line, once.
        self.assertEqual(len(FALLBACK_BLOCK.findall(fallback)), 1)
        self.assertIn("session='/usr/bin/scoot-session'\n# Set by the package: an admin", fallback)
        self.assertNotIn("Set by the package: an admin", greeter)
        for name in ("scootgreet-greeter", "scootgreet-fallback"):
            mode = stat.S_IMODE((self.out / name).stat().st_mode)
            self.assertEqual(mode, 0o755, name)
            text = FALLBACK_BLOCK.sub("", (self.out / name).read_text())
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
        self.assertIn("The text login starts /usr/bin/scoot-session, or the session", example)

    def test_the_example_runs_on_the_console_it_is_given(self):
        for vt, written in (("1", "1"), ("7", "7"), ("63", "63"), ("next", '"next"'), ("current", '"current"')):
            out = self.dir / vt
            p = fill(out, vt=vt)
            self.assertEqual(p.returncode, 0, p.stderr)
            example = (out / "greetd-config.toml.example").read_text()
            self.assertIn(f"\n[terminal]\n# The console greetd's own config on this distribution uses.\nvt = {written}\n", example)
            self.assertEqual(example.count("vt = "), 1)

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


class FallbackSessionTest(Scratch):
    """What the packaged text login hands agreety: the built-in session,
    the admin's SCOOTGREET_SESSION, or the user's login shell when the
    program is not installed."""

    SHELL_LOGIN = '"${SHELL:-/bin/sh}" -l'

    def setUp(self):
        super().setUp()
        self.record = self.dir / "agreety-args"
        self.agreety = self.dir / "agreety"
        self.core = self.dir / "agreety-core"
        executable(self.agreety, f"#!/bin/sh\nprintf '%s\\n' \"$@\" >{self.record}\n"
                                 f"echo $(ulimit -S -c) $(ulimit -H -c) >{self.core}\nexit 0\n")
        self.installed = self.dir / "scoot-session"
        executable(self.installed, "#!/bin/sh\n")
        self.settings = self.dir / "fallback.env"
        self.marker = self.dir / "ran"

    def login(self, session, settings_text=None):
        """The --cmd agreety got, and what the script said."""
        out = self.dir / "out"
        shutil.rmtree(out, ignore_errors=True)
        self.settings.unlink(missing_ok=True)
        self.record.unlink(missing_ok=True)
        p = fill(out, "--session", session, "--settings", self.settings, agreety=str(self.agreety))
        self.assertEqual(p.returncode, 0, p.stderr)
        if settings_text is not None:
            self.settings.write_text(settings_text)
        r = subprocess.run(["/bin/sh", str(out / "scootgreet-fallback")],
                           env={"PATH": "/usr/bin:/bin"}, capture_output=True,
                           text=True, timeout=30, check=False)
        self.assertEqual(r.returncode, 0, r.stderr)
        args = self.record.read_text().splitlines()
        self.assertEqual(args[0], "--cmd", args)
        return "\n".join(args[1:]), r.stderr

    def test_a_password_typed_there_is_in_no_core_dump(self):
        soft, hard = resource.getrlimit(resource.RLIMIT_CORE)
        if hard == 0:
            self.skipTest("nothing here may leave a core dump anyway")
        resource.setrlimit(resource.RLIMIT_CORE, (hard, hard))
        self.addCleanup(resource.setrlimit, resource.RLIMIT_CORE, (soft, hard))
        self.login(str(self.installed))
        self.assertEqual(self.core.read_text(), "0 0\n")

    # The guard's matrix: the session's program installed or not, with no
    # settings file, and with one naming a program installed or not.
    def test_an_installed_session_is_started(self):
        cmd, said = self.login(f"{self.installed} --flag")
        self.assertEqual(cmd, f"{self.installed} --flag")
        self.assertEqual(said, "")

    def test_a_session_not_installed_gives_the_login_shell(self):
        cmd, said = self.login(str(self.dir / "missing-session"))
        self.assertEqual(cmd, self.SHELL_LOGIN)
        self.assertIn("is not installed, so a login starts your login shell", said)

    def test_a_directory_is_not_a_session(self):
        cmd, _ = self.login(str(self.dir))
        self.assertEqual(cmd, self.SHELL_LOGIN)

    def test_the_settings_file_names_another_session(self):
        other = self.dir / "other-session"
        executable(other, "#!/bin/sh\n")
        cmd, said = self.login(str(self.dir / "missing-session"),
                               f"# a comment\n\nSCOOTGREET_SESSION={other} --x 'y z'\n")
        self.assertEqual(cmd, f"{other} --x 'y z'")
        self.assertEqual(said, "")

    def test_a_setting_naming_a_program_not_installed_gives_the_login_shell(self):
        cmd, said = self.login(str(self.installed),
                               f"SCOOTGREET_SESSION={self.dir}/missing --x\n")
        self.assertEqual(cmd, self.SHELL_LOGIN)
        self.assertIn("missing is not installed", said)

    def test_a_comment_is_ignored_without_a_note(self):
        # Comments, indented or not, even ones naming the setting, are
        # not settings: no note and no change.
        cmd, said = self.login(str(self.installed),
                               "# SCOOTGREET_SESSION=/bin/false\n  # SCOOTGREET_SESSION=/bin/false\n"
                               " #note\n")
        self.assertEqual(cmd, str(self.installed))
        self.assertEqual(said, "")

    def test_a_relative_or_broken_setting_is_ignored(self):
        for text, words in (("SCOOTGREET_SESSION=sway\n", "must start with an absolute path"),
                            (f"SCOOTGREET_SESSION={self.dir}/x\r\n", "control character"),
                            (f"  SCOOTGREET_SESSION={self.dir}/x\n", "at the start of its line"),
                            (f"  SCOOTGREET_SESSION={self.dir}/x # a note\n", "at the start of its line"),
                            (f"export SCOOTGREET_SESSION={self.dir}/x\n", "with no export"),
                            ("OTHER=/bin/true\n", "")):
            cmd, said = self.login(str(self.installed), text)
            self.assertEqual(cmd, str(self.installed), text)
            self.assertIn(words, said)

    def test_a_program_path_with_a_space_gives_the_login_shell(self):
        # The program is the command's first word: a path with a space,
        # escaped or not, never names an installed program.
        spaced = self.dir / "my app"
        spaced.mkdir()
        executable(spaced / "run", "#!/bin/sh\n")
        for text in (f"SCOOTGREET_SESSION={spaced}/run\n", f"SCOOTGREET_SESSION={self.dir}/my\\ app/run\n"):
            cmd, said = self.login(str(self.installed), text)
            self.assertEqual(cmd, self.SHELL_LOGIN, text)
            self.assertIn("is not installed", said)

    def test_the_settings_file_is_read_never_run(self):
        cmd, _ = self.login(str(self.installed),
                            f"touch {self.marker}\nSCOOTGREET_SESSION={self.installed} $(touch {self.marker})\n")
        self.assertFalse(self.marker.exists(), "the settings file ran")
        # The value goes to greetd as written: it is the session command.
        self.assertEqual(cmd, f"{self.installed} $(touch {self.marker})")

    def test_the_login_shell_command_runs_the_users_shell_as_a_login(self):
        # greetd runs a session as /bin/sh -c "exec CMD" with SHELL set to
        # the user's shell: the command must start that shell, with -l.
        shell = self.dir / "users-shell"
        executable(shell, f"#!/bin/sh\nprintf '%s\\n' \"$0\" \"$@\" >{self.marker}\n")
        cmd, _ = self.login(str(self.dir / "missing-session"))
        subprocess.run(["/bin/sh", "-c", f"exec {cmd}"], env={"SHELL": str(shell)},
                       check=True, timeout=30)
        self.assertEqual(self.marker.read_text().splitlines(), [str(shell), "-l"])
        # An empty SHELL: /bin/sh. (Unset cannot be tried here: a bash
        # /bin/sh sets SHELL itself.)
        r = subprocess.run(["/bin/sh", "-c", f"exec {cmd} -c 'echo $0'"], env={"SHELL": ""},
                           capture_output=True, text=True, check=True, timeout=30)
        self.assertEqual(r.stdout.strip(), "/bin/sh")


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
        for user in ("two words", "-x", "a:b", "a\nb", "", ".", ".."):
            p = fill(self.out, user=user)
            self.assertEqual(p.returncode, 2, user)
            self.assertFalse((self.out / "scootgreet.conf").exists(), user)

    def test_a_control_character_in_a_value_is_refused(self):
        for flag in ("--session", "--settings"):
            for bad in ("/usr/bin/x\n[evil]", "/usr/bin/x\ty", "/usr/bin/x\r"):
                self.refused(fill(self.out, flag, bad), "control character")
        self.refused(fill(self.out, agreety="/usr/bin/agreety\n"), "control character")

    def test_a_relative_settings_file_is_refused(self):
        self.refused(fill(self.out, "--settings", "fallback.env"), "--settings must be an absolute path")

    def test_a_vt_that_is_not_a_console_is_refused(self):
        self.refused(fill(self.out, vt=None), "--vt is required")
        for vt in ("", "0", "07", "64", "x", "1 2", "-1", "Next", '"next"'):
            self.refused(fill(self.out, vt=vt), "--vt")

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
    VT = "1"

    def tree(self):
        root = self.dir / "root"
        files = self.dir / "files"
        p = fill(files, agreety=self.AGREETY, user=self.USER, vt=self.VT)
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
                   "--greeter-user", self.USER, "--vt", self.VT, *extra)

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
        p = run(CHECK, "--root", root, "--agreety", self.AGREETY, "--greeter-user", "_greetd",
                "--vt", self.VT)
        self.assertEqual(p.returncode, 1)
        self.assertIn("does not give /var/lib/scootgreet to the greeter user", p.stderr)

    def test_another_vt_or_settings_file_fails(self):
        root = self.tree()
        self.failed(root, "greetd-config.toml.example is not the filled-in example", "--vt", "7")
        shutil.rmtree(root)
        self.failed(self.tree(), "/usr/bin/scootgreet-fallback is not the filled-in template",
                    "--settings", "/etc/other.env")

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


class CheckSystemTest(Scratch):
    """check-system on a stand-in installed system, owned by whoever runs
    the tests (it cannot chown)."""

    USER = __import__("pwd").getpwuid(os.getuid()).pw_name

    def system(self, vt="7", config='[terminal]\nvt = 7\n', config_at="etc/greetd"):
        root = self.dir / "sys"
        shutil.rmtree(root, ignore_errors=True)
        p = fill(self.dir / "files", vt=vt, user=self.USER)
        self.assertEqual(p.returncode, 0, p.stderr)
        (root / "usr/share/doc/scootgreet").mkdir(parents=True)
        shutil.copy(self.dir / "files/greetd-config.toml.example", root / "usr/share/doc/scootgreet/")
        (root / "var/lib/scootgreet").mkdir(parents=True)
        (root / "var/lib/scootgreet").chmod(0o700)
        (root / "usr/bin").mkdir(parents=True)
        executable(root / "usr/bin/cage", "#!/bin/sh\n")
        (root / "usr/sbin").mkdir(parents=True)
        executable(root / "usr/sbin/agreety", "#!/bin/sh\n")
        if config is not None:
            (root / config_at).mkdir(parents=True)
            (root / config_at / "config.toml").write_text(config)
        return root

    def check(self, root):
        return run(SYSTEM, "--root", root, "--greeter-user", self.USER, "--agreety", "/usr/sbin/agreety")

    def test_a_good_system_passes(self):
        for config, at in (('[terminal]\nvt = 7\n', "etc/greetd"),
                           ('[terminal]\n  vt = "7"  # the console\n', "etc/greetd"),
                           ('[terminal]\nvt = 7\n', "usr/etc/greetd")):
            p = self.check(self.system(config=config, config_at=at))
            self.assertEqual(p.returncode, 0, p.stderr)
            self.assertIn("keeps greetd on vt 7", p.stdout)
        # openSUSE's greetd config: vt = next, unquoted.
        p = self.check(self.system(vt="next", config="[terminal]\n# a note\nvt = next\n"))
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("keeps greetd on vt next", p.stdout)

    def test_another_vt_fails(self):
        for config in ('[terminal]\nvt = 1\n', '[terminal]\nvt = "next"\n', "[terminal]\nvt = 7x\n", "[terminal]\n"):
            p = self.check(self.system(config=config))
            self.assertEqual(p.returncode, 1, config)
            self.assertIn("fix the package's --vt", p.stderr)
        p = self.check(self.system(config=None))
        self.assertEqual(p.returncode, 1)
        self.assertIn("greetd has no config", p.stderr)

    def test_the_state_directory_must_be_the_greeter_users_alone(self):
        root = self.system()
        (root / "var/lib/scootgreet").chmod(0o755)
        p = self.check(root)
        self.assertEqual(p.returncode, 1)
        self.assertIn(f"/var/lib/scootgreet is {self.USER}:", p.stderr)
        p = run(SYSTEM, "--root", self.system(), "--greeter-user", "nobody-here", "--agreety", "/usr/sbin/agreety")
        self.assertEqual(p.returncode, 1)
        self.assertIn("not nobody-here:nobody-here:700", p.stderr)
        root = self.system()
        (root / "var/lib/scootgreet").rmdir()
        self.assertIn("tmpfiles.d entry was not applied", self.check(root).stderr)

    def test_no_cage_or_agreety_fails(self):
        for rel, words in (("usr/bin/cage", "no cage"), ("usr/sbin/agreety", "no agreety")):
            root = self.system()
            (root / rel).unlink()
            p = self.check(root)
            self.assertEqual(p.returncode, 1, rel)
            self.assertIn(words, p.stderr)


if __name__ == "__main__":
    unittest.main(verbosity=2)
