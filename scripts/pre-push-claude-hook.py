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
  push`, a commit message), `git push --no-verify`, a push of only tags or
  branch deletions, or a checkout with no scripts/pre-push: it runs.
- The push sends a ref that is not what is checked out, or anything
  unexpected happens (bad JSON, a missing directory, a gate that cannot run
  or crashes, gates that take over SCOOT_PRE_PUSH_HOOK_TIMEOUT seconds
  together, default 240, or a bug here): it runs, and stderr says what was
  not checked.

The hook runs before the whole command, so it sees the checkout as it is
then. For a `git add -A && git commit -m ... && git push` it tells the gate
the files and the subject to come (--new-files, --next-subject). It reads
the command's text, not the shell's mind: a push inside double quotes
(`out="$(git push)"`), a script, a git alias or a heredoc fed to a shell is
not seen.

Stdlib only; tests in scripts/test_pre_push_claude_hook.py.
"""
import os
import re
import sys

# What scripts/pre-push-claude-hook expects; it turns BLOCK into exit 2.
ALLOW, FAIL_OPEN, BLOCK = 0, 1, 20
DEFAULT_TIMEOUT = 240
SIGNALS = []  # those that told the hook to stop
# Shell words a command can follow.
KEYWORDS = {"if", "then", "elif", "else", "while", "until", "do", "!", "{"}
# Commands that run the command after them, with their options that take a value.
RUNNERS = {"env": {"-u", "-C"}, "command": set(), "exec": {"-a"}, "nohup": set(), "time": set(),
           "timeout": {"-s", "--signal", "-k", "--kill-after"}, "nice": {"-n"}, "stdbuf": {"-i", "-o", "-e"},
           "sudo": {"-u", "-g"}}
SHELLS = {"sh", "bash", "dash", "zsh"}
# git's global options that take the next word as their value.
GIT_VALUE_OPTIONS = {"-C", "-c", "--git-dir", "--work-tree", "--namespace", "--config-env"}
PUSH_VALUE_OPTIONS = {"-o", "--push-option", "--repo", "--receive-pack", "--exec"}
# Substitutions whose value the hook knows: the checkout, and what is on it.
KNOWN = {"$(git rev-parse --show-toplevel)": ".", "$(git branch --show-current)": "HEAD",
         "$(git rev-parse --abbrev-ref HEAD)": "HEAD"}
MESSAGE_HEREDOC = re.compile(r"\$\(cat <<(-?)[ \t]*(['\"]?)(\w+)\2[ \t]*\n")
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
    `-m "$(cat <<'EOF' ...)"`, is left whole, its own quotes escaped."""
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
        elif quote == '"' and (heredoc := MESSAGE_HEREDOC.match(text, i)):
            end = after_heredocs(text, heredoc.end(), [(heredoc[3], heredoc[1])])
            out.append(heredoc[0].replace('"', "") + re.sub(r'(["\\])', r"\\\1", text[heredoc.end():end]))
            i = max(end, heredoc.end())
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
    for substitution, value in KNOWN.items():
        command = command.replace(substitution, value)
    text = code_only(command)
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


def push_sources(args, variables):
    """The refs a push sends, without deletions and what is plainly a tag:
    like the git hook, the gate has no say in those."""
    if {"-d", "--delete", "-h", "--help"} & set(args):
        return []
    refs, words = [], iter(args)
    for word in words:
        if word in PUSH_VALUE_OPTIONS:
            next(words, None)
        elif not word.startswith("-"):
            refs.append(expand(word, variables))
    if {"--all", "--branches", "--mirror"} & set(args):
        return ["HEAD", "every branch"]
    if not refs[1:]:
        return [] if "--tags" in args else ["HEAD"]
    sources, refs = [], iter(refs[1:])
    for ref in refs:
        source, _, destination = ref.lstrip("+").partition(":")
        if ref == "tag":
            next(refs, None)
        elif ref == ":":
            sources += ["HEAD", "every matching branch"]
        elif source and not (source + "\n" + destination).count("refs/tags/"):
            sources.append(source)
    return sources


class Plan:
    """What the command does to one checkout before it pushes."""

    def __init__(self):
        self.adding, self.flags, self.notes = [], [], []
        self.commits, self.tags, self.branch, self.switched = False, set(), None, None

    def add(self, args, where, root, variables):
        end = args.index("--") if "--" in args else len(args)
        options = [a for a in args[:end] if a.startswith("-")]
        if any(re.fullmatch(r"-[a-zA-Z]*u[a-zA-Z]*|--update", a) for a in options):
            return  # tracked files only, which the gate sees anyway
        paths = [expand(a, variables) for i, a in enumerate(args) if i > end or a not in options and i < end]
        paths += [a for a in options if a.startswith("--pathspec-from-file")]
        if not paths and any(re.fullmatch(r"-[a-zA-Z]*A[a-zA-Z]*|--all", a) for a in options):
            paths = [root]
        for path in paths:
            if re.search(r"[$`{]|^:|^--pathspec", path):
                self.notes.append(f"the new files of `git add {path}`")
            else:
                self.adding += ["--new-files", moved(where, path, variables)]

    def commit(self, args):
        self.flags += self.adding + (commit_subject(args) or [])
        self.adding, self.commits = [], True

    def checkout(self, args, variables):
        """Only a new branch here and `-- FILES` keep what the gate sees. A
        lone name can be a branch or a file, so it counts as a branch."""
        names = [expand(a, variables) for a in args if a == "-" or not a.startswith("-")]
        if len(names) == 1 and {"-b", "-B", "-c", "-C", "--create"} & set(args):
            self.branch = names[0]
        elif "--" not in args:
            self.switched, self.branch = (names or ["another branch"])[0], None

    def judge(self, root, sources):
        """(whether the gate's checkout is what the push sends, what it
        sends besides)."""
        if sources == ["HEAD"] and not self.switched:
            return True, []
        current = git_output(root, "symbolic-ref", "-q", "--short", "HEAD")
        if self.switched and self.switched != current:
            return False, [f"{self.switched}, which the command checks out first"]
        name = self.branch or current
        here = {"HEAD", "@", name, f"heads/{name}", f"refs/heads/{name}"}
        checked, others = False, []
        for source in sources:
            commit = git_output(root, "rev-parse", "-q", "--verify", source + "^{commit}")
            if source in here:
                checked = True
            elif source in self.tags and not commit or (  # a tag the command makes, or one there is
                    git_output(root, "rev-parse", "-q", "--verify", f"refs/tags/{source}")
                    and not git_output(root, "rev-parse", "-q", "--verify", f"refs/heads/{source}")):
                continue
            elif not self.commits and commit == git_output(root, "rev-parse", "HEAD"):
                checked = True
            else:
                others.append(f"{source} (the checkout is on {name or 'no branch'})")
        return checked, others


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


def expand(text, variables):
    """text with the $VARS the command or the hook's environment sets
    expanded; a `$` that is left means its value is not known."""
    def value(match):
        name = match[1] or match[2]
        return variables.get(name, os.environ.get(name, match[0]))
    return re.sub(r"\$(?:\{(\w+)\}|(\w+))", value, text)


def moved(here, target, variables):
    """here after `cd target`."""
    target = os.path.expanduser(expand(target, variables))
    return os.path.normpath(os.path.join(here, target))


def git_output(root, *args):
    import subprocess
    return subprocess.run(["git", "-C", root, *args], stdin=subprocess.DEVNULL,
                          stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
                          errors="replace").stdout.strip()


def pushes(command, here, variables=None):
    """[(directory, gate arguments, whether to run the gate, what it does
    not check)] of each `git push` the command runs, in order."""
    variables = dict(variables or {})
    found, plans, subshells, previous = [], {}, [], here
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
            root = checkout_of(where)
            plan = plans.setdefault(root, Plan())
            if root is None:
                if subcommand == "push":
                    found.append((where, [], True, []))
            elif subcommand in ("add", "stage"):
                plan.add(args, where, root, variables)
            elif subcommand == "commit":
                plan.commit(args)
            elif subcommand == "tag":
                plan.tags.update(expand(a, variables) for a in args)
            elif subcommand in ("checkout", "switch"):
                plan.checkout(args, variables)
            elif (subcommand == "push" and "--no-verify" not in args
                    and (sources := push_sources(args, variables))):
                extra = list(plan.flags)
                title = {**variables, **assigns}.get("SCOOT_PR_TITLE")
                title = title and expand(title, variables)
                if title and ("$" in title or "`" in title):
                    extra += ["--next-subject", ""]  # not known: no title can block
                elif title:
                    extra += ["--title", title]
                checked, others = plan.judge(root, sources)
                if checked or others:
                    found.append((where, extra, checked, others + plan.notes))
    return found


def checkout_of(directory):
    """The checkout holding directory (walking up to a .git), or None."""
    while not os.path.exists(os.path.join(directory, ".git")):
        parent = os.path.dirname(directory)
        if parent == directory:
            return None
        directory = parent
    return directory


def stop_gate(gate):
    """End the gate and its checks; SIGTERM lets it remove its files first."""
    import signal
    import subprocess
    for signum in (signal.SIGTERM, signal.SIGKILL):
        try:
            os.killpg(gate.pid, signum)
            gate.wait(5)
        except (ProcessLookupError, PermissionError, subprocess.TimeoutExpired):
            pass


def run_gate(root, extra, timeout):
    """(ALLOW, FAIL_OPEN or BLOCK, message) of the gate in this checkout."""
    import signal
    import subprocess
    import time
    deadline = time.monotonic() + timeout
    # Only noted, never raised: a signal can come while the gate starts,
    # before there is anything to stop, or again while it is being stopped.
    for signum in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(signum, lambda signum, _frame: SIGNALS.append(signum))
    try:
        # Its own process group, so stop_gate ends the checks it started too.
        gate = subprocess.Popen([sys.executable, os.path.join(root, "scripts", "pre-push"),
                                 "--quick", *extra], cwd=root, stdin=subprocess.DEVNULL,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                                errors="replace", start_new_session=True,
                                env={**os.environ, "SCOOT_PRE_PUSH_TRACKED": "1"})
    except OSError as err:
        return FAIL_OPEN, f"could not run the gate in {root}: {err}"
    output = None
    try:
        while output is None and not SIGNALS and time.monotonic() < deadline:
            try:
                output = gate.communicate(timeout=0.1)[0].strip()
            except subprocess.TimeoutExpired:
                pass
    finally:
        if gate.returncode is None:
            stop_gate(gate)
    if SIGNALS:
        sys.exit(FAIL_OPEN)
    if output is None:
        return FAIL_OPEN, f"the gate in {root} did not finish in time and was stopped"
    if gate.returncode in (0, 3):
        unseen = re.search(r"^warn new files \((.*)\) \(", output, re.MULTILINE)
        if unseen:
            return FAIL_OPEN, f"the new files {unseen[1]}; the rest was checked\n{output}"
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
    if not 0 <= timeout < 86400:  # nan and inf too
        timeout = DEFAULT_TIMEOUT
    deadline = time.monotonic() + timeout
    verdict, seen = ALLOW, []
    for directory, extra, checked, unchecked in found:
        if not os.path.isdir(directory):
            verdict = max(verdict, fail_open(f"no directory {directory}"))
            continue
        root = checkout_of(directory)
        if (root is None or (root, extra) in seen
                or not os.path.isfile(os.path.join(root, "scripts", "pre-push"))):
            continue
        if unchecked:
            verdict = max(verdict, fail_open("it sends " + ", ".join(unchecked)))
        if not checked:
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
