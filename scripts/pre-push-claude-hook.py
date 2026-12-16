#!/usr/bin/env python3
"""Run the pre-push gate before a Claude Code agent's `git push`.

The body of the PreToolUse hook on Claude Code's Bash tool. The hook is
scripts/pre-push-claude-hook, which passes any command without "push"
before Python starts and hands the rest here. stdin is the tool call as
JSON ({"tool_name", "tool_input": {"command"}, "cwd", ...}). Each `git
push` in the command runs `scripts/pre-push --quick` of the checkout it
pushes from (the JSON's cwd, moved by `cd` and `git -C`), so every
worktree is checked by its own gate.

- The gate fails (exit 1 with a FAIL line): the hook blocks the command;
  stderr, which the agent sees, names the failed checks.
- The gate passes, skips (3) or only warns: the command runs.
- No `git push` in the command (`echo "git push"`, `git log --grep
  push`, a commit message), `git push --no-verify`, a push that only
  deletes branches, or a checkout with no scripts/pre-push: it runs.
- Anything unexpected (bad JSON, a missing directory, a gate that cannot
  run or crashes, gates that take over SCOOT_PRE_PUSH_HOOK_TIMEOUT seconds
  together, default 240, or a bug here): it runs, and stderr says why the
  push was not checked.

The hook runs before the whole command, so it sees the checkout as it is
then. For a `git commit -m ... && git push` it tells the gate the subject
to come (--next-subject). It reads the command's text, not the shell's
mind: a push inside double quotes (`out="$(git push)"`), a script, a git
alias or a heredoc fed to a shell is not seen.

Stdlib only; tests in scripts/test_pre_push_claude_hook.py.
"""
import os
import re
import sys

# What scripts/pre-push-claude-hook expects; it turns BLOCK into exit 2.
ALLOW, FAIL_OPEN, BLOCK = 0, 1, 20
DEFAULT_TIMEOUT = 240
# Shell words a command can follow.
KEYWORDS = {"if", "then", "elif", "else", "while", "until", "do", "!", "{"}
# Commands that run the command after them, with their options that take a value.
RUNNERS = {"env": {"-u", "-C"}, "command": set(), "exec": {"-a"}, "nohup": set(), "time": set(),
           "timeout": {"-s", "-k"}, "nice": {"-n"}, "stdbuf": {"-i", "-o", "-e"},
           "sudo": {"-u", "-g"}}
SHELLS = {"sh", "bash", "dash", "zsh"}
# git's global options that take the next word as their value.
GIT_VALUE_OPTIONS = {"-C", "-c", "--git-dir", "--work-tree", "--namespace", "--config-env"}
OPERATORS, REDIRECTS = set(";&|()\n"), set("<>")


def fail_open(why):
    print(f"pre-push hook: push not checked: {why}", file=sys.stderr)
    return FAIL_OPEN


def after_heredocs(text, start, pending):
    """The index after the bodies of the pending [(end word, strips tabs)]
    heredocs that begin at start; start when one never ends."""
    at = start
    for word, dash in pending:
        while True:
            if at >= len(text):
                return start
            end = text.find("\n", at)
            end = len(text) if end < 0 else end
            line = text[at:end]
            at = end + 1
            if (line.lstrip("\t") if dash else line) == word:
                break
    return at


def code_only(text):
    """The command without what the shell does not run: comments, heredoc
    bodies and escaped newlines. Quoted text, such as a message made with
    `-m "$(cat <<'EOF' ...)"`, is left whole."""
    out, quote, pending, i = [], None, [], 0
    while i < len(text):
        c = text[i]
        if quote == "'":
            quote = None if c == "'" else quote
        elif c == "\\":
            if text[i + 1:i + 2] != "\n":
                out.append(text[i:i + 2])
            i += 2
            continue
        elif quote == '"':
            quote = None if c == '"' else quote
        elif c in "'\"":
            quote = c
        elif c == "#" and (i == 0 or text[i - 1] in " \t\n;&|()"):
            end = text.find("\n", i)
            i = len(text) if end < 0 else end
            continue
        elif text.startswith("<<<", i):
            out.append("<<<")
            i += 3
            continue
        elif heredoc := re.compile(r"<<(-?)[ \t]*([^\s;&|<>()]+)").match(text, i):
            pending.append((re.sub(r"['\"\\]", "", heredoc[2]), heredoc[1]))
            out.append(heredoc[0])
            i = heredoc.end()
            continue
        elif c == "\n" and pending:
            out.append(c)
            i = after_heredocs(text, i + 1, pending)
            pending = []
            continue
        out.append(c)
        i += 1
    return "".join(out)


def shell_words(command):
    """Words and runs of operator characters, in order."""
    import shlex
    text = code_only(command.replace("$(git rev-parse --show-toplevel)", "."))
    lexer = shlex.shlex(text, posix=True, punctuation_chars=";&|()\n<>")
    lexer.whitespace = " \t\r"
    lexer.whitespace_split = True
    lexer.commenters = ""
    try:
        return list(lexer)
    except ValueError:  # a quote that never closes: when in doubt, look anyway
        return re.findall(r"[;&|()\n]+|[^\s;&|()]+", text)


def simple_commands(words):
    """Each simple command as a list of words without its redirections, and
    "(" and ")" where a subshell starts and ends."""
    command, skip = [], False
    for word in words:
        if not word or not set(word) <= OPERATORS | REDIRECTS:
            if not skip:
                command.append(word)
            skip = False
            continue
        redirects = bool(set(word) & REDIRECTS)
        if redirects and command and command[-1].isdigit():
            command.pop()  # the 2 of 2>&1
        if set(word) & (OPERATORS - {"&"} if redirects else OPERATORS):
            if command:
                yield command
            command = []
            yield from (c for c in word if c in "()")
        skip = redirects and word[-1] in "<>&"
    if command:
        yield command


def unwrap(argv):
    """(assignments, argv) with the keywords, VAR=x words and runners
    (env, timeout 60, ...) before the command taken off."""
    assigns, i = {}, 0
    while i < len(argv):
        word = argv[i]
        name, eq, value = word.partition("=")
        i += 1
        if eq and name.isidentifier():
            assigns[name] = value
        elif word in RUNNERS:
            while i < len(argv) and argv[i].startswith("-"):
                i += 2 if argv[i] in RUNNERS[word] else 1
            i += word == "timeout"  # the duration
        elif word not in KEYWORDS:
            return assigns, argv[i - 1:]
    return assigns, []


def git_call(argv):
    """(directories it moves to, subcommand, its arguments), or None."""
    dirs, i = [], 1
    while i < len(argv) and argv[i].startswith("-"):
        option, eq, value = argv[i].partition("=")
        if option in GIT_VALUE_OPTIONS and not eq:
            i += 1
            value = argv[i] if i < len(argv) else ""
        if option in ("-C", "--work-tree"):
            dirs.append(value)
        i += 1
    return (dirs, argv[i], argv[i + 1:]) if i < len(argv) else None


def only_deletes(args):
    """Whether a push only deletes remote branches, which the gate has no
    say in (the git hook lets those through too)."""
    if "--delete" in args or "-d" in args:
        return True
    refspecs = [a for a in args if not a.startswith("-")][1:]
    return bool(refspecs) and all(r.startswith(":") and r != ":" for r in refspecs)


def commit_subject(args):
    """The gate's arguments for the commit `git commit args` makes: its
    subject, "" when the text does not tell (an editor, -F, a $VARIABLE).
    None when the subject stays the same."""
    amend = "--amend" in args
    if amend and "--no-edit" in args:
        return None
    message = ""
    for i, word in enumerate(args):
        short = re.match(r"-[aeinopqsvz]*m(.*)", word, re.DOTALL)
        if word.startswith("--message="):
            message = word.partition("=")[2]
        elif word == "--message" or (short and not short[1]):
            message = args[i + 1] if i + 1 < len(args) else ""
        elif short:
            message = short[1]
        else:
            continue
        break
    message = re.sub(r"\A\s*\$\(cat <<.*\n", "", message)  # the subject is the heredoc's first line
    subject = next((line.strip() for line in message.split("\n") if line.strip()), "")
    if "$" in subject or "`" in subject:
        subject = ""
    return ["--amended-subject" if amend else "--next-subject", subject]


def moved(here, target, variables):
    """here after `cd target`, with ~ and the $VARS the command or the
    hook's environment sets expanded."""
    def value(match):
        name = match[1] or match[2]
        return variables.get(name, os.environ.get(name, match[0]))
    target = re.sub(r"\$(?:\{(\w+)\}|(\w+))", value, target)
    return os.path.normpath(os.path.join(here, os.path.expanduser(target)))


def pushes(command, here, variables=None):
    """[(directory, gate arguments)] of each `git push` the command runs
    that the gate should check, in order."""
    variables = dict(variables or {})
    found, planned, subshells, previous = [], [], [], here
    for argv in simple_commands(shell_words(command)):
        if argv == "(":
            subshells.append(here)
            continue
        if argv == ")":
            here = subshells.pop() if subshells else here
            continue
        assigns, argv = unwrap(argv)
        if argv[:1] == ["export"]:
            assigns, argv = unwrap(argv[1:])[0], []
        if not argv:
            variables.update(assigns)
            continue
        name = argv[0].rsplit("/", 1)[-1]
        if name in ("cd", "pushd", "popd"):
            target = next((a for a in argv[1:] if a == "-" or not a.startswith("-")), "~")
            back = name == "popd" or target == "-"
            here, previous = previous if back else moved(here, target, variables), here
        elif name in SHELLS:
            # The word after -c, -lc, ...
            script = next((argv[i + 1] for i, a in enumerate(argv[:-1])
                           if re.fullmatch(r"-[a-z]*c", a)), "")
            found += pushes(script, here, variables)
        elif name == "git" and (call := git_call(argv)):
            dirs, subcommand, args = call
            where = here
            for directory in dirs:
                where = moved(where, directory, variables)
            if subcommand == "commit":
                planned.append((checkout_of(where), commit_subject(args) or []))
            elif subcommand == "push" and "--no-verify" not in args and not only_deletes(args):
                extra = [a for root, flags in planned if root == checkout_of(where) for a in flags]
                title = {**variables, **assigns}.get("SCOOT_PR_TITLE")
                found.append((where, extra + (["--title", title] if title else [])))
    return found


def checkout_of(directory):
    """The checkout holding directory (walking up to a .git), or None."""
    while not os.path.exists(os.path.join(directory, ".git")):
        parent = os.path.dirname(directory)
        if parent == directory:
            return None
        directory = parent
    return directory


def run_gate(root, extra, timeout):
    """(ALLOW, FAIL_OPEN or BLOCK, message) of the gate in this checkout."""
    import signal
    import subprocess
    try:
        # Its own process group, so a timeout stops the checks it started too.
        gate = subprocess.Popen([sys.executable, os.path.join(root, "scripts", "pre-push"),
                                 "--quick", *extra], cwd=root, stdin=subprocess.DEVNULL,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                                errors="replace", start_new_session=True)
    except OSError as err:
        return FAIL_OPEN, f"could not run the gate in {root}: {err}"
    try:
        output = gate.communicate(timeout=max(timeout, 0))[0].strip()
    except subprocess.TimeoutExpired:
        os.killpg(gate.pid, signal.SIGKILL)
        return FAIL_OPEN, f"the gate in {root} did not finish in time and was stopped"
    if gate.returncode in (0, 3):
        return ALLOW, output
    failed = re.findall(r"^FAIL (.*?)(?: \([\d.]+s\))?$", output, re.MULTILINE)
    if gate.returncode == 1 and failed:
        return BLOCK, (
            f"pre-push gate failed in {root}: {', '.join(failed)}. Nothing in this command "
            "has run: the gate checks the checkout as it was before it. Fix the failures in a "
            f"command of their own, then push again.\n{output}")
    return FAIL_OPEN, f"the gate in {root} stopped with exit {gate.returncode}:\n{output}"


def check(raw):
    import json
    import time
    try:
        event = json.loads(raw)
        tool, command = event.get("tool_name", "Bash"), event["tool_input"].get("command", "")
        if tool != "Bash":
            return ALLOW
        if not isinstance(command, str):
            raise ValueError("tool_input.command is not a string")
    except (ValueError, AttributeError, KeyError) as err:
        return fail_open(f"unexpected hook input ({err!r})")
    cwd = event.get("cwd")
    found = pushes(command, cwd if isinstance(cwd, str) else "")
    if not found:
        return ALLOW
    if not isinstance(cwd, str) or not os.path.isabs(cwd) or not os.path.isdir(cwd):
        return fail_open(f"no working directory to run the gate in (cwd: {cwd!r})")
    try:
        timeout = float(os.environ.get("SCOOT_PRE_PUSH_HOOK_TIMEOUT") or DEFAULT_TIMEOUT)
    except ValueError:
        timeout = DEFAULT_TIMEOUT
    deadline = time.monotonic() + timeout
    verdict, seen = ALLOW, []
    for directory, extra in found:
        if not os.path.isdir(directory):
            verdict = max(verdict, fail_open(f"no directory {directory}"))
            continue
        root = checkout_of(directory)
        if (root is None or (root, extra) in seen
                or not os.path.isfile(os.path.join(root, "scripts", "pre-push"))):
            continue
        seen.append((root, extra))
        code, message = run_gate(root, extra, deadline - time.monotonic())
        if code == FAIL_OPEN:
            fail_open(message)
        elif message:
            print(message, file=sys.stderr)
        verdict = max(verdict, code)
    return verdict


if __name__ == "__main__":
    try:
        sys.exit(check(sys.stdin.buffer.read().decode("utf-8", "replace")))
    except Exception as err:  # a bug here must never block a command
        sys.exit(fail_open(f"the hook crashed: {err!r}"))
