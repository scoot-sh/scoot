#!/usr/bin/env python3
"""Run the pre-push gate before a Claude Code agent's `git push`.

The body of the Claude Code PreToolUse hook on the Bash tool; Claude Code
runs scripts/pre-push-claude-hook, a shell front end that passes on any
command without "push" before Python starts, and hands the rest here.
Claude Code sends the tool call as JSON on stdin ({"tool_name",
"tool_input": {"command"}, "cwd", ...}). For each `git push` the command runs, the hook runs
`scripts/pre-push --quick` of the checkout the push runs in (the JSON's
cwd, moved by `cd` and `git -C`), so every worktree checks itself.

- The gate fails (exit 1 with a FAIL line): exit 2, which blocks the
  call; stderr, which the agent sees, names the failed checks and holds
  the gate's output.
- The gate passes, skips (3) or only warns: exit 0, the push goes ahead.
- A command that runs no `git push` passes: `echo "git push"`, `git log
  --grep push`, a commit message. So does `git push --no-verify`, as with the git hook, and a push from
  a checkout with no scripts/pre-push.
- Anything unexpected (bad JSON, a missing directory, a gate that cannot
  run, crashes or outlives SCOOT_PRE_PUSH_HOOK_TIMEOUT seconds, default
  240, or a bug here): exit 1, Claude Code's non-blocking error, which
  shows the note to the user and lets the command run.

When the command commits before it pushes (`git commit -m ... && git
push`), the gate is told the new subject (--next-subject), since the
commit does not exist yet when the hook runs. A SCOOT_PR_TITLE=...
prefix on the push becomes --title.

Stdlib only; tests in scripts/test_pre_push_claude_hook.py. The settings
entry is in dev/README.md.
"""
import sys

ALLOW, FAIL_OPEN, BLOCK = 0, 1, 2
DEFAULT_TIMEOUT = 240
# Words that run the command after them: `env FOO=1 git push`.
PREFIXES = {"env", "command", "exec", "nohup", "time", "timeout", "nice", "sudo"}
SHELLS = {"sh", "bash", "dash", "zsh"}
# git's global options that take the next word as their value.
GIT_VALUE_OPTIONS = {"-C", "-c", "--git-dir", "--work-tree", "--namespace", "--config-env",
                     "--super-prefix", "--exec-path"}
SEPARATORS = {";", "&", "&&", "||", "|", "|&", "(", ")", "\n", ";;"}


def fail_open(why):
    print(f"pre-push hook: push not checked: {why}", file=sys.stderr)
    return FAIL_OPEN


def strip_heredocs(text):
    """The command with the bodies of unquoted heredocs blanked: a body is
    data (`cat <<EOF` ... `git push` ... `EOF`), not commands. A heredoc
    inside quotes, such as `-m "$(cat <<'EOF' ...)"`, is left whole."""
    out, quote, i, pending = [], None, 0, []
    while i < len(text):
        c = text[i]
        if quote == "'":
            quote = None if c == "'" else quote
        elif c == "\\":
            out.append(text[i:i + 2])
            i += 2
            continue
        elif quote == '"':
            quote = None if c == '"' else quote
        elif c in "'\"":
            quote = c
        elif text.startswith("<<", i) and not text.startswith("<<<", i):
            j = i + 2
            dash = j < len(text) and text[j] == "-"
            j += dash
            while j < len(text) and text[j] in " \t":
                j += 1
            k = j
            while k < len(text) and text[k] not in " \t\n;&|<>()":
                k += 1
            word = text[j:k].replace("'", "").replace('"', "").replace("\\", "")
            if word:
                pending.append((word, dash))
            out.append(text[i:k])
            i = k
            continue
        elif c == "\n" and pending:
            out.append(c)
            lines = text[i + 1:].split("\n")
            skipped = 0
            for word, dash in pending:
                while skipped < len(lines):
                    line = lines[skipped]
                    skipped += 1
                    if (line.lstrip("\t") if dash else line) == word:
                        break
            pending = []
            consumed = "\n".join(lines[:skipped])
            i += 1 + len(consumed)
            continue
        out.append(c)
        i += 1
    return "".join(out)


def tokens(text):
    """Shell words and operators; None when the quoting does not close."""
    import shlex
    lexer = shlex.shlex(strip_heredocs(text), posix=True, punctuation_chars=";&|()\n")
    lexer.whitespace = " \t\r"
    lexer.whitespace_split = True
    lexer.commenters = ""  # shlex ends a word at `#` (`a#b`); a comment's words run nothing
    try:
        return list(lexer)
    except ValueError:
        return None


def simple_commands(words):
    """Split words at operators into simple commands. A run of operator
    characters (`;\n`, `)&&`) splits like one."""
    command = []
    for word in words:
        if word and set(word) <= set(";&|()\n"):
            if command:
                yield command
            command = []
        else:
            command.append(word)
    if command:
        yield command


def unwrap(argv):
    """(assignments, argv) with leading VAR=x words and runner prefixes
    (env, command, timeout 60, ...) taken off."""
    assigns = {}
    i = 0
    while i < len(argv):
        word = argv[i]
        name, eq, value = word.partition("=")
        if eq and name.isidentifier():
            assigns[name] = value
            i += 1
        elif word in PREFIXES:
            i += 1
            while i < len(argv) and argv[i].startswith("-"):
                i += 1
            if word == "timeout" and i < len(argv):
                i += 1  # the duration
        else:
            break
    return assigns, argv[i:]


def git_call(argv):
    """(-C dirs, --work-tree, subcommand, its args) of a git call, else None."""
    if not argv or argv[0].rsplit("/", 1)[-1] != "git":
        return None
    dirs, work_tree, i = [], None, 1
    while i < len(argv) and argv[i].startswith("-"):
        option, eq, value = argv[i].partition("=")
        if option in GIT_VALUE_OPTIONS and not eq and option != "--exec-path":
            value = argv[i + 1] if i + 1 < len(argv) else ""
            i += 1
        if option == "-C":
            dirs.append(value)
        elif option == "--work-tree":
            work_tree = value
        i += 1
    if i >= len(argv):
        return None
    return dirs, work_tree, argv[i], argv[i + 1:]


def commit_subject(args):
    """(kind, subject) of a `git commit` with a message, else None."""
    message = None
    i = 0
    while i < len(args):
        word = args[i]
        if word in ("-m", "--message") and i + 1 < len(args):
            message = args[i + 1]
            break
        if word.startswith("--message="):
            message = word.split("=", 1)[1]
            break
        if word.startswith("-") and not word.startswith("--") and "m" in word[1:]:
            # -am MSG, -qm MSG, or -mMSG.
            rest = word[word.index("m", 1) + 1:]
            if rest:
                message = rest
            elif i + 1 < len(args):
                message = args[i + 1]
            break
        i += 1
    if message is None:
        return None
    lines = message.split("\n")
    if lines[0].lstrip().startswith("$(cat <<"):
        lines = lines[1:]  # the subject is the heredoc's first line
    subject = next((line.strip() for line in lines if line.strip()), None)
    if subject is None:
        return None
    return ("--amended-subject" if "--amend" in args else "--next-subject"), subject


def moved(here, target):
    """here after `cd target`: ~ and $VARS expanded from the hook's own
    environment, which Claude Code's Bash tool shares."""
    import os
    return os.path.normpath(os.path.join(here, os.path.expandvars(os.path.expanduser(target))))


def pushes(command, cwd):
    """[(directory, gate arguments)] of each `git push` the command runs
    without --no-verify, in order."""
    import os
    words = tokens(command)
    if words is None:  # unbalanced quotes: when in doubt, look anyway
        words = command.replace(";", " ; ").replace("&&", " && ").split()
    found, planned = [], []
    here = cwd
    for argv in simple_commands(words):
        assigns, argv = unwrap(argv)
        if not argv:
            continue
        name = argv[0].rsplit("/", 1)[-1]
        if name == "cd":
            target = argv[1] if len(argv) > 1 and argv[1] != "--" else (
                argv[2] if len(argv) > 2 else "~")
            if target != "-":
                here = moved(here, target)
            continue
        if name in SHELLS and "-c" in argv[1:-1]:
            script = argv[argv.index("-c", 1) + 1]
            if "push" in script:
                found += pushes(script, here)
            continue
        call = git_call(argv)
        if call is None:
            continue
        dirs, work_tree, sub, args = call
        where = here
        for d in dirs + ([work_tree] if work_tree else []):
            where = moved(where, d)
        if sub == "commit":
            subject = commit_subject(args)
            if subject:
                planned.append((checkout_of(where), subject))
        elif sub == "push" and "--no-verify" not in args:
            extra = [a for w, (flag, s) in planned if w == checkout_of(where) for a in (flag, s)]
            if "SCOOT_PR_TITLE" in assigns:
                extra += ["--title", assigns["SCOOT_PR_TITLE"]]
            found.append((where, extra))
    return found


def checkout_of(directory):
    """The checkout holding directory (walking up to a .git), or None."""
    import os
    path = directory
    while True:
        if os.path.exists(os.path.join(path, ".git")):
            return path
        parent = os.path.dirname(path)
        if parent == path:
            return None
        path = parent


def run_gate(root, extra):
    """(hook exit code, message) of the gate in this checkout."""
    import os
    import subprocess
    try:
        timeout = float(os.environ.get("SCOOT_PRE_PUSH_HOOK_TIMEOUT") or DEFAULT_TIMEOUT)
    except ValueError:
        timeout = DEFAULT_TIMEOUT
    gate = os.path.join(root, "scripts", "pre-push")
    try:
        proc = subprocess.run([sys.executable, gate, "--quick", *extra], cwd=root,
                              stdin=subprocess.DEVNULL, capture_output=True, text=True,
                              timeout=timeout)
    except subprocess.TimeoutExpired:
        return FAIL_OPEN, f"the gate in {root} ran past {timeout:g} s and was stopped"
    except OSError as err:
        return FAIL_OPEN, f"could not run {gate}: {err}"
    output = (proc.stdout + proc.stderr).strip()
    failed = [line[5:] for line in proc.stdout.splitlines() if line.startswith("FAIL ")]
    if proc.returncode in (0, 3):
        return ALLOW, output
    if proc.returncode == 1 and failed:
        names = ", ".join(name.rsplit(" (", 1)[0] for name in failed)
        return BLOCK, (f"pre-push gate failed in {root}: {names}. Fix them, commit, and push "
                       f"again.\n{output}")
    return FAIL_OPEN, f"the gate in {root} stopped with exit {proc.returncode}:\n{output}"


def check(raw):
    import json
    import os
    try:
        event = json.loads(raw)
        if not isinstance(event, dict):
            raise ValueError("not an object")
        if event.get("tool_name", "Bash") != "Bash":
            return ALLOW
        command = (event.get("tool_input") or {}).get("command", "")
        if not isinstance(command, str):
            raise ValueError("tool_input.command is not a string")
    except (ValueError, AttributeError) as err:
        return fail_open(f"unexpected hook input ({err})")
    found = pushes(command, event.get("cwd") or "")
    if not found:
        return ALLOW
    cwd = event.get("cwd")
    if not isinstance(cwd, str) or not os.path.isabs(cwd) or not os.path.isdir(cwd):
        return fail_open(f"no working directory to run the gate in (cwd: {cwd!r})")
    verdict, notes, seen = ALLOW, [], set()
    for directory, extra in found:
        if not os.path.isdir(directory):
            verdict = max(verdict, fail_open(f"no directory {directory}"))
            continue
        root = checkout_of(directory)
        if root is None or not os.path.isfile(os.path.join(root, "scripts", "pre-push")):
            continue  # not a scoot checkout
        if (root, tuple(extra)) in seen:
            continue
        seen.add((root, tuple(extra)))
        code, message = run_gate(root, extra)
        if code == FAIL_OPEN:
            fail_open(message)
        elif message:
            notes.insert(0, message) if code == BLOCK else notes.append(message)
        verdict = max(verdict, code)
    if notes:
        print("\n\n".join(notes), file=sys.stderr)
    return verdict


def main():
    try:
        raw = sys.stdin.buffer.read()
    except (OSError, ValueError) as err:
        return fail_open(f"could not read the hook input ({err})")
    if b"push" not in raw:
        return ALLOW
    try:
        return check(raw.decode("utf-8", "replace"))
    except Exception as err:  # a bug here must never block a command
        return fail_open(f"the hook crashed: {err!r}")


if __name__ == "__main__":
    sys.exit(main())
