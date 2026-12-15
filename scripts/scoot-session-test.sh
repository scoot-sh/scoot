#!/bin/sh
# scoot-session-test.sh: a stub harness for `resources/scoot-session`.
#
# Runs the launcher against fake `systemctl --user`, `busctl --user`,
# `flock`, `dbus-update-activation-environment`, `timeout`, `date`,
# `sleep` and `scoot` binaries on PATH, with unit state in files, and
# asserts the session ordering the Asahi bug was about:
#
#   - `scoot-session.target` is started only AFTER the scoped display
#     import, and starting it is what reaches `graphical-session.target`
#     (a `WantedBy` probe unit with
#     `ConditionEnvironment=WAYLAND_DISPLAY` starts on a real login and
#     is skipped when the display is missing -- the swayidle shape);
#   - starting `scoot.service` alone never reaches any session target;
#   - a readiness-deadline failure stops the service and starts
#     nothing (leaves nothing active);
#   - a stale session (units active, IPC silent, lock free) is healed
#     -- the session target stopped too -- and the login proceeds;
#   - a lock held by another launcher, or another desktop's graphical
#     target with IPC silent, refuses without touching any unit;
#   - the session identity rides the same import: `XDG_CURRENT_DESKTOP`
#     defaults to `scoot` and `XDG_SESSION_TYPE` is exported as
#     `wayland` even over a console login's inherited `tty` (the
#     Chrome shape), and both are restored on exit;
#   - without the dbus tool the display still reaches the user manager
#     through `import-environment`;
#   - the session wait blocks in `busctl wait` on the unit's
#     `PropertiesChanged` instead of polling: an idle session asks the
#     manager nothing, a 50-re-exec storm (every `show` failing, the bus
#     staying up, as a real `daemon-reexec` behaves) neither exits the
#     launcher nor costs it a poll, and logout ends the wait at once;
#   - the "asks nothing" counts (T7, T8, T13) start only once the
#     loop's one re-ask is logged, since it races the backgrounded
#     waiter by design; that gate still fails a launcher that polls
#     every 0.2 s (T26) and never passes one that subscribes without
#     re-asking (T27);
#   - without `busctl` the wait falls back to the 1 s poll, loudly, and
#     the session still works;
#   - a transient resolve failure falls back for a second and re-engages
#     the wait the moment the resolve succeeds;
#   - an unanswered re-ask (manager mid-re-exec) never blocks on a
#     fresh waiter whose wake may already be consumed: it reaps the
#     waiter and polls through the outage, ending the session the
#     moment the manager answers down (T14 pins the stall: a stop that
#     wakes the waiter followed by unanswered re-asks must still exit
#     within ~2 s);
#   - every background child (the bus waiter, the agent watcher) is
#     forked with the launcher's signal traps dropped, so a reap's TERM
#     landing just after the fork kills it instead of being dropped or
#     running the launcher's cleanup in the child (T25 runs the real
#     spawner and TERMs each child at once; it also pins that every
#     background spawn goes through it);
#   - without `timeout(1)` the wait runs bare (no 5-minute stall bound)
#     and the session still works;
#   - with no user manager at all the launcher execs bare `scoot --tty`
#     with its generic note -- and under a `user-light` login (TTY
#     autologin, which never starts `user@UID.service`) it names that
#     cause and the one-line linger fix, mirrored into the journal past
#     the tty takeover; any other class, or no `loginctl` to ask, keeps
#     the generic note alone (no linger advice, no journal write);
#   - the healed login over an already-active graphical target does not
#     re-run its bound units (systemd fires Wants only on the
#     inactive-to-active transition), so they keep the old session's
#     display until logout -- the carried limitation, pinned here rather
#     than fixed: restarting "the session's own" graphical-bound units
#     cannot tell them from another desktop's in the shared-target case
#     (T5's shape), and stopping them all would tear down that session.
#
# Usage: scripts/scoot-session-test.sh [--launcher PATH] [--keep DIR]
# Defaults to the tree's `resources/scoot-session`. Exit nonzero on the
# first failed assert; prints `ok` lines and a final `N/N asserts`
# count. POSIX sh (runs on macOS and Linux); sockets are real unix
# sockets (python3), since the launcher tests them with `-S`.
set -u

LAUNCHER="$(dirname "$0")/../resources/scoot-session"
KEEP=""
while [ "$#" -gt 0 ]; do
    case "$1" in
        --launcher) LAUNCHER="$2"; shift 2 ;;
        --keep) KEEP="$2"; shift 2 ;;
        *) echo "usage: $0 [--launcher PATH] [--keep DIR]" >&2; exit 2 ;;
    esac
done

PASS=0
TOTAL=0
ok() { TOTAL=$((TOTAL + 1)); PASS=$((PASS + 1)); echo "ok: $1"; }
# bad: fail. The running test's launcher is TERMed first, while its
# start_launcher subshell still parents it (killing the subshell first
# would orphan it out of reach): T27's edited launcher never sees the
# service stop and would loop on after the harness exits. Only a
# launcher with no exit code yet is signalled, so a reused pid is not.
bad() {
    TOTAL=$((TOTAL + 1)); echo "FAIL: $1" >&2
    if [ -n "${T:-}" ] && [ -f "$T/pid" ] && [ ! -f "$T/exit-code" ]; then
        pkill -TERM -P "$(cat "$T/pid")" 2>/dev/null || true
        # Its cleanup talks to the fakes: let it finish (~2 s at most)
        # before $ROOT goes, or it retries a missing manager for 10 s.
        i=0
        while [ ! -f "$T/exit-code" ] && [ "$i" -lt 20 ]; do "$REAL_SLEEP" 0.1; i=$((i + 1)); done
    fi
    for p in $(jobs -p 2>/dev/null); do kill "$p" 2>/dev/null || true; done
    [ -n "$KEEP" ] || rm -rf "$ROOT"; exit 1
}
[ -x "$LAUNCHER" ] || { echo "launcher not executable: $LAUNCHER" >&2; exit 2; }
command -v python3 >/dev/null 2>&1 || { echo "needs python3 (unix sockets)" >&2; exit 2; }

ROOT="$(mktemp -d "${TMPDIR:-/tmp}/scoot-session-test.XXXXXX")"
FAKES="$ROOT/fakes"
# Prepended, never replaced: NixOS keeps its tools outside /usr/bin.
BASE_PATH="$PATH"
mkdir -p "$FAKES"
REAL_SLEEP="$(command -v sleep)"
REAL_DATE="$(command -v date)"
export REAL_SLEEP

# --- fake binaries -------------------------------------------------
# Every fake records `index: name argv...` to $HARNESS_STATE/calls.log
# and keeps unit state under $HARNESS_STATE/ (active/<unit> holding the
# ActiveState, `env-manager` as KEY=VALUE lines, `swayidle` as
# active|skipped|inactive). The fakes encode real systemd semantics:
# starting scoot-session.target pulls in graphical-session.target
# (BindsTo); starting scoot.service pulls in nothing (PartOf only);
# starting scoot-shutdown.target stops every session target.

cat >"$FAKES/systemctl" <<'EOF'
#!/bin/sh
# fake systemctl --user. Only the subcommands scoot-session uses.
set -u
S="$HARNESS_STATE"
log() {
    n=0
    if [ -f "$S/calls-seq" ]; then n=$(cat "$S/calls-seq"); fi
    n=$((n + 1)); printf '%s' "$n" >"$S/calls-seq"
    # One write per line: a bus waiter runs beside each `show`, and a
    # line built from several appends interleaves with its and hides the
    # call from the greps (show_count undercounts).
    line="$n: systemctl"
    for a in "$@"; do line="$line $a"; done
    printf '%s\n' "$line" >>"$S/calls.log"
}
[ "${1:-}" = "--user" ] && shift
log "$@"
# A manager mid-re-exec answers nothing: while $HARNESS_STATE/manager-down
# exists every manager call fails, the way `systemctl --user` exits 1 when
# the manager's socket is gone. The bus (fake busctl below) stays up
# through it, as the real user bus does through a daemon-reexec.
# Each refused ActiveState `show` (an unanswered liveness re-ask) adds
# a line to $HARNESS_STATE/shows-unanswered, one write each.
refuse() {
    case " $* " in
        *" show -p ActiveState "*) printf 'x\n' >>"$S/shows-unanswered" ;;
    esac
    exit 1
}
if [ -f "$S/manager-down" ]; then
    case "${1:-}" in
        list-units|show|show-environment|set-environment|unset-environment|import-environment|start|stop|reset-failed)
            refuse "$@" ;;
    esac
fi
# No manager at all (gh-462: a `user-light` login never starts
# `user@UID.service`): `list-units` fails and the launcher takes its
# bare-`scoot --tty` fallback. Only `list-units` needs to fail -- the
# fallback execs before any other manager call.
if [ -f "$S/no-manager" ] && [ "${1:-}" = "list-units" ]; then
    exit 1
fi
state_of() { f="$S/active/$1"; [ -f "$f" ] && cat "$f" || printf 'inactive'; }
set_state() { printf '%s' "$2" >"$S/active/$1"; }
env_upsert() {
    k="$1"; v="$2"
    grep -v "^$k=" "$S/env-manager" 2>/dev/null >"$S/env-manager.tmp" || true
    printf '%s=%s\n' "$k" "$v" >>"$S/env-manager.tmp"
    mv "$S/env-manager.tmp" "$S/env-manager"
}
env_unset() {
    k="$1"
    grep -v "^$k=" "$S/env-manager" 2>/dev/null >"$S/env-manager.tmp" || true
    mv "$S/env-manager.tmp" "$S/env-manager"
}
env_has() { grep -q "^$1=" "$S/env-manager" 2>/dev/null; }
case "${1:-}" in
    list-units) exit 0 ;;
    show)
        shift
        prop=""; value=0; unit=""
        for a in "$@"; do
            case "$a" in
                -p) prop_next=1 ;;
                ActiveState) [ "${prop_next:-0}" = 1 ] && prop="ActiveState"; prop_next=0 ;;
                ExecMainStatus) [ "${prop_next:-0}" = 1 ] && prop="ExecMainStatus"; prop_next=0 ;;
                --property) prop_next=1 ;;
                --value) value=1 ;;
                -*) ;;
                *) [ "$value" = 1 ] && [ -z "$unit" ] && unit="$a" ;;
            esac
        done
        case "$prop" in
            ActiveState) answer="$(state_of "$unit")" ;;
            ExecMainStatus) answer=0 ;;
            *) answer="" ;;
        esac
        # A call that spans the start of an outage fails too: the manager
        # must be up for the whole call, as a real call caught by a
        # re-exec gets no reply. Checking the flag only on entry lets a
        # `show` that straddles a driver's "down flag, then stop" read
        # the stop as a definite answer from a manager that is down.
        [ -f "$S/manager-down" ] && refuse show "$@"
        printf '%s\n' "$answer"
        exit 0 ;;
    show-environment) cat "$S/env-manager" 2>/dev/null; exit 0 ;;
    set-environment)
        kv="${2:-}"; k="${kv%%=*}"; v="${kv#*=}"
        env_upsert "$k" "$v"; exit 0 ;;
    unset-environment) env_unset "${2:-}"; exit 0 ;;
    import-environment)
        shift
        if [ "$#" -eq 0 ]; then
            while IFS='=' read -r k v; do
                case "$k" in ''|*[!A-Za-z0-9_]* ) continue ;; esac
                env_upsert "$k" "$v"
            done <<ALLENV
$(env)
ALLENV
        else
            for n in "$@"; do
                eval "v=\${$n:-__HARNESS_UNSET__}"
                [ "$v" = "__HARNESS_UNSET__" ] || env_upsert "$n" "$v"
            done
        fi
        exit 0 ;;
    start|stop)
        op="$1"; shift
        unit=""
        for a in "$@"; do case "$a" in -*) continue ;; *) unit="$a" ;; esac; done
        case "$unit" in
            scoot-session.target)
                if [ "$op" = start ]; then
                    set_state "$unit" active
                    # systemd activation semantics: Wants fire only on the
                    # inactive-to-active transition. An already-active
                    # graphical target does not re-run its bound units --
                    # which is the carried limitation T10 pins: a heal over
                    # a live foreign graphical target leaves its units on
                    # the old session's display.
                    if [ "$(state_of graphical-session.target)" != "active" ]; then
                        set_state graphical-session.target active
                        # The swayidle shape: WantedBy the graphical target,
                        # gated on the display being in the manager already.
                        if env_has WAYLAND_DISPLAY; then
                            printf 'active' >"$S/swayidle"
                            # Published last and atomically (tmp + mv): the
                            # call was logged before any of this ran, so a
                            # test waits on this file (wait_graphical) and
                            # then sees swayidle and the whole snapshot.
                            printf '%s' "$(cat "$S/env-manager")" >"$S/env-at-graphical.tmp"
                            mv "$S/env-at-graphical.tmp" "$S/env-at-graphical"
                        else
                            printf 'skipped' >"$S/swayidle"
                        fi
                    fi
                else
                    set_state "$unit" inactive
                    set_state scoot.service inactive
                fi ;;
            scoot-shutdown.target)
                if [ "$op" = start ]; then
                    set_state scoot-session.target inactive
                    set_state graphical-session.target inactive
                    set_state graphical-session-pre.target inactive
                    set_state scoot.service inactive
                fi ;;
            *) set_state "$unit" "$([ "$op" = start ] && printf active || printf inactive)" ;;
        esac
        exit 0 ;;
    reset-failed)
        [ "$(state_of "${2:-}")" = "failed" ] && set_state "${2:-}" inactive
        exit 0 ;;
    *) exit 0 ;;
esac
EOF

cat >"$FAKES/dbus-update-activation-environment" <<'EOF'
#!/bin/sh
set -u
S="$HARNESS_STATE"
n=0
if [ -f "$S/calls-seq" ]; then n=$(cat "$S/calls-seq"); fi
n=$((n + 1)); printf '%s' "$n" >"$S/calls-seq"
line="$n: dbus-update-activation-environment"
for a in "$@"; do line="$line $a"; done
printf '%s\n' "$line" >>"$S/calls.log"
if [ "${DBUS_FAIL:-0}" = 1 ]; then exit 1; fi
[ "${1:-}" = "--systemd" ] && shift
[ "${1:-}" = "--all" ] && shift && {
    while IFS='=' read -r k v; do
        case "$k" in ''|*[!A-Za-z0-9_]* ) continue ;; esac
        grep -v "^$k=" "$S/env-manager" 2>/dev/null >"$S/env-manager.tmp" || true
        printf '%s=%s\n' "$k" "$v" >>"$S/env-manager.tmp"
        mv "$S/env-manager.tmp" "$S/env-manager"
    done <<ALLENV
$(env)
ALLENV
    exit 0
}
for var in "$@"; do
    case "$var" in -*) continue ;; esac
    eval "v=\${$var:-__HARNESS_UNSET__}"
    [ "$v" = "__HARNESS_UNSET__" ] && continue
    grep -v "^$var=" "$S/env-manager" 2>/dev/null >"$S/env-manager.tmp" || true
    printf '%s=%s\n' "$var" "$v" >>"$S/env-manager.tmp"
    mv "$S/env-manager.tmp" "$S/env-manager"
done
exit 0
EOF

# Fake busctl --user: only the two calls scoot-session makes. `call ...
# GetUnit` prints the escaped object path; `wait ... PropertiesChanged`
# blocks until the watched unit's ActiveState file changes, then exits 0
# (like the real wait waking on the signal), or exits 1 after ~15 s so a
# broken launcher fails the suite instead of hanging it. The wait ignores
# $HARNESS_STATE/manager-down: the real user bus survives a manager
# re-exec (measured on systemd 261), so a re-exec must not wake it.
cat >"$FAKES/busctl" <<'EOF'
#!/bin/sh
set -u
S="$HARNESS_STATE"
n=0
if [ -f "$S/calls-seq" ]; then n=$(cat "$S/calls-seq"); fi
n=$((n + 1)); printf '%s' "$n" >"$S/calls-seq"
line="$n: busctl"
for a in "$@"; do line="$line $a"; done
printf '%s\n' "$line" >>"$S/calls.log"
args=""
for a in "$@"; do
    case "$a" in
        --user|-q|--quiet) continue ;;
        --timeout=*|--destination=*) continue ;;
        *) args="$args $a" ;;
    esac
done
# shellcheck disable=SC2086
set -- $args
op="${1:-}"
if [ "$op" = "call" ]; then
    [ -f "$S/manager-down" ] && exit 1
    # T13's transient resolve failure: GetUnit unanswerable while the
    # flag is present, the way a concurrent heal or a mid-re-exec
    # manager looks to a single resolve round.
    [ -f "$S/bus-call-fail" ] && exit 1
    # ... Manager GetUnit s <unit>: last word is the unit name.
    unit=""
    for a in "$@"; do
        case "$a" in -*) continue ;; esac
        unit="$a"
    done
    esc=$(printf '%s' "$unit" | sed 's/-/_2d/g; s/\./_2e/g')
    printf 'o "/org/freedesktop/systemd1/unit/%s"\n' "$esc"
    exit 0
fi
if [ "$op" = "wait" ]; then
    # wait <service> <object-path> <interface> <signal>
    path="${3:-}"
    name="${path##*/unit/}"
    unit=$(printf '%s' "$name" | sed 's/_2d/-/g; s/_2e/./g')
    before=""
    [ -f "$S/active/$unit" ] && before=$(cat "$S/active/$unit")
    # Baseline captured: stamping wait-ready AFTER it orders the
    # driver's flip strictly past the capture (the driver waits for
    # this file), so no flip can slip between capture and blocking.
    # The calls.log line alone cannot order that: it is written before
    # the capture, in a sibling process the scheduler may stall.
    printf 'ready' >"$S/wait-ready"
    i=0
    while [ "$i" -lt 300 ]; do
        after=""
        [ -f "$S/active/$unit" ] && after=$(cat "$S/active/$unit")
        [ "$after" != "$before" ] && exit 0
        "${REAL_SLEEP:-sleep}" 0.05
        i=$((i + 1))
    done
    exit 1
fi
exit 1
EOF

# logind: only the session-class probe the launcher's no-manager
# fallback makes (`show-session ID -p Class --value`). Answers
# $HARNESS_STATE/session-class, and fails without it -- an unanswerable
# query, like a session id logind never saw.
cat >"$FAKES/loginctl" <<'EOF'
#!/bin/sh
set -u
S="$HARNESS_STATE"
n=0
if [ -f "$S/calls-seq" ]; then n=$(cat "$S/calls-seq"); fi
n=$((n + 1)); printf '%s' "$n" >"$S/calls-seq"
line="$n: loginctl"
for a in "$@"; do line="$line $a"; done
printf '%s\n' "$line" >>"$S/calls.log"
if [ -f "$S/session-class" ]; then cat "$S/session-class"; exit 0; fi
exit 1
EOF

# The system journal: records stdin to $HARNESS_STATE/journal.log (the
# surviving copy of the launcher's user-light diagnosis).
cat >"$FAKES/systemd-cat" <<'EOF'
#!/bin/sh
set -u
S="$HARNESS_STATE"
n=0
if [ -f "$S/calls-seq" ]; then n=$(cat "$S/calls-seq"); fi
n=$((n + 1)); printf '%s' "$n" >"$S/calls-seq"
line="$n: systemd-cat"
for a in "$@"; do line="$line $a"; done
printf '%s\n' "$line" >>"$S/calls.log"
cat >>"$S/journal.log"
EOF

# The compositor: `scoot msg version` answers once $ANSWER_AFTER calls
# happened, creating the session's new socket as it comes up.
cat >"$FAKES/scoot" <<'EOF'
#!/bin/sh
set -u
S="$HARNESS_STATE"
[ "${1:-}" = "msg" ] && [ "${2:-}" = "version" ] || exit 1
n=0
[ -f "$S/version-calls" ] && n=$(cat "$S/version-calls")
n=$((n + 1)); printf '%s' "$n" >"$S/version-calls"
if [ "$n" -ge "${ANSWER_AFTER:-1}" ]; then
    if [ ! -e "$XDG_RUNTIME_DIR/wayland-100" ]; then
        python3 -c 'import socket; s = socket.socket(socket.AF_UNIX); s.bind("'"$XDG_RUNTIME_DIR"'/wayland-100")' \
            && printf 'socket' >"$S/socket-made"
    fi
    # A second socket a client created while the compositor came up
    # (FOREIGN_SOCKET names it): Firefox's Wayland proxy binds
    # `wayland-proxy-<pid>` in the runtime dir from its own startup.
    if [ -n "${FOREIGN_SOCKET:-}" ] && [ ! -e "$XDG_RUNTIME_DIR/$FOREIGN_SOCKET" ]; then
        python3 -c 'import socket,sys; s = socket.socket(socket.AF_UNIX); s.bind(sys.argv[1])' "$XDG_RUNTIME_DIR/$FOREIGN_SOCKET"
    fi
    exit 0
fi
exit 1
EOF

cat >"$FAKES/flock" <<'EOF'
#!/bin/sh
# mkdir-backed `flock -n FD`: the driver pre-holding the directory is
# "the lock held by another launcher".
if [ "${1:-}" = "-n" ]; then
    if mkdir "$XDG_RUNTIME_DIR/harness-flock" 2>/dev/null; then exit 0; else exit 1; fi
fi
exit 0
EOF

cat >"$FAKES/timeout" <<'EOF'
#!/bin/sh
# `timeout SECONDS cmd...`: drop the duration, run the command.
shift
exec "$@"
EOF

cat >"$FAKES/date" <<'EOF'
#!/bin/sh
# Fake clock for `date +%s` (+1 per call, so deadlines pass fast);
# everything else passes through.
if [ "${1:-}" = "+%s" ]; then
    n=1000000
    [ -f "$HARNESS_STATE/fake-now" ] && n=$(cat "$HARNESS_STATE/fake-now")
    n=$((n + 1)); printf '%s' "$n" >"$HARNESS_STATE/fake-now"
    printf '%s\n' "$n"
else
    exec DATE_BIN placeholder
fi
EOF
sed -i '' "s|exec DATE_BIN placeholder|exec $REAL_DATE \"\$@\"|" "$FAKES/date" 2>/dev/null \
    || sed -i "s|exec DATE_BIN placeholder|exec $REAL_DATE \"\$@\"|" "$FAKES/date"

cat >"$FAKES/sleep" <<'EOF'
#!/bin/sh
exit 0
EOF

chmod +x "$FAKES"/*
SCOOT_FAKE="$FAKES/scoot"

# A fake polkit agent: records each run (the display it saw, whether
# the launcher scrubbed the inherited session id) and exits at once,
# so the supervision loop respawns it every 2 s. An instant exit is
# the harshest supervision test: every respawn is a fresh run.
cat >"$FAKES/agent" <<'EOF'
#!/bin/sh
printf 'run DISPLAY=[%s] XDG_SESSION_ID=[%s]\n' "${WAYLAND_DISPLAY-unset}" "${XDG_SESSION_ID-unset}" >>"$HARNESS_STATE/agent-runs.log"
exit 0
EOF
chmod +x "$FAKES/agent"
# A long-lived agent, as the real ones are: records its pid, then waits.
cat >"$FAKES/agent-long" <<AGENT
#!/bin/sh
echo \$\$ >"\$HARNESS_STATE/agent-long.pid"
exec "$REAL_SLEEP" 600
AGENT
chmod +x "$FAKES/agent-long"

mksock() {
    # A real unix socket at $XDG_RUNTIME_DIR/$1.
    python3 -c 'import socket,sys; s = socket.socket(socket.AF_UNIX); s.bind(sys.argv[1])' "$XDG_RUNTIME_DIR/$1"
}

# Fresh per-test state: empty manager env, all units inactive.
new_test() {
    T="$ROOT/t$1"
    mkdir -p "$T/state/active" "$T/rt"
    export HARNESS_STATE="$T/state" XDG_RUNTIME_DIR="$T/rt"
    export PATH="$FAKES:$BASE_PATH"
    : >"$HARNESS_STATE/calls.log"
    printf 'inactive' >"$HARNESS_STATE/swayidle"
    : >"$HARNESS_STATE/env-manager"
    rm -f "$HARNESS_STATE/calls-seq" "$HARNESS_STATE/version-calls" \
        "$HARNESS_STATE/fake-now" "$HARNESS_STATE/socket-made" \
        "$HARNESS_STATE/env-at-graphical" "$HARNESS_STATE/manager-down" \
        "$HARNESS_STATE/bus-call-fail" "$HARNESS_STATE/wait-ready" \
        "$HARNESS_STATE/no-manager" "$HARNESS_STATE/session-class" \
        "$HARNESS_STATE/journal.log" "$HARNESS_STATE/shows-unanswered"
    unset XDG_SESSION_ID
    export ANSWER_AFTER=3 DBUS_FAIL=0
    unset FOREIGN_SOCKET
    mksock wayland-99
    export SCOOT_BIN="$SCOOT_FAKE"
}

state_of() { f="$HARNESS_STATE/active/$1"; [ -f "$f" ] && cat "$f" || printf 'inactive'; }
set_state() { printf '%s' "$2" >"$HARNESS_STATE/active/$1"; }
env_has() { grep -q "^$1=" "$HARNESS_STATE/env-manager" 2>/dev/null; }
call_index() { grep -n -F "$1" "$HARNESS_STATE/calls.log" | head -1 | cut -d: -f1; }
show_count() { grep -c -F "show -p ActiveState" "$HARNESS_STATE/calls.log" 2>/dev/null || printf '0'; }
# Liveness re-asks the fake manager refused (down at the start or the end
# of the call): the outage's own count, untouched by rounds answered
# before it.
unanswered_count() { grep -c . "$HARNESS_STATE/shows-unanswered" 2>/dev/null || printf '0'; }

# Run the launcher in the background; the caller drives the session
# (flips service state to end it) and waits. The exit status lands in
# $T/exit-code (read with wait_exit): this avoids `wait`, whose
# behavior on background children varies across shells.
start_launcher() {
    ( "$LAUNCHER" >"$T/stdout.log" 2>"$T/stderr.log"; printf '%s' "$?" >"$T/exit-code" ) &
    echo "$!" >"$T/pid"
}
wait_exit() {
    # wait_exit <pidfile-test-dir> : up to ~15 s, prints the exit code.
    i=0
    while [ "$i" -lt 150 ]; do
        [ -f "$T/exit-code" ] && { cat "$T/exit-code"; return 0; }
        "$REAL_SLEEP" 0.1
        i=$((i + 1))
    done
    return 1
}
wait_for() {
    # wait_for <file-content> <file> : up to ~10 s.
    i=0
    while [ "$i" -lt 100 ]; do
        [ -f "$2" ] && [ "$(cat "$2")" = "$1" ] && return 0
        "$REAL_SLEEP" 0.1
        i=$((i + 1))
    done
    return 1
}
wait_log() {
    # wait_log <fixed-string> : up to ~10 s.
    i=0
    while [ "$i" -lt 100 ]; do
        grep -q -F "$1" "$HARNESS_STATE/calls.log" 2>/dev/null && return 0
        "$REAL_SLEEP" 0.1
        i=$((i + 1))
    done
    return 1
}
wait_graphical() {
    # wait_graphical <tag> : the fake systemctl has finished the graphical
    # target's activation (swayidle state + env-at-graphical snapshot), up
    # to ~10 s. The calls.log line is written when the call STARTS, before
    # either lands, so reading them straight after a wait_log races.
    i=0
    while [ "$i" -lt 100 ]; do
        [ -f "$HARNESS_STATE/env-at-graphical" ] && return 0
        "$REAL_SLEEP" 0.1
        i=$((i + 1))
    done
    bad "$1: the graphical target never recorded its environment"
}
wait_stderr() {
    # wait_stderr <fixed-string> : the launcher's stderr says it, up to
    # ~10 s. Notes land after the call that triggers them, so asserting
    # them straight after a wait_log races; wait instead.
    i=0
    while [ "$i" -lt 100 ]; do
        grep -q -F "$1" "$T/stderr.log" 2>/dev/null && return 0
        "$REAL_SLEEP" 0.1
        i=$((i + 1))
    done
    return 1
}
end_session() {
    # The compositor exits: the watch loop sees it, runs cleanup.
    set_state scoot.service inactive
    wait_exit
}
wait_blocked() {
    # wait_blocked <tag>: the launcher has subscribed its blocking unit
    # wait AND captured its baseline (the fake stamps $HARNESS_STATE/
    # wait-ready after the capture, in the same process). Flipping the
    # service only past this point orders every flip strictly after the
    # capture, so the wait cannot miss it. Waiting on the calls.log line
    # alone is not enough: it is written before the capture, in a
    # sibling process the scheduler may stall. The poll fallback (T11)
    # needs no gate: a poll cannot miss a flip, it only delays it.
    i=0
    while [ "$i" -lt 100 ]; do
        [ -f "$HARNESS_STATE/wait-ready" ] && return 0
        "$REAL_SLEEP" 0.1
        i=$((i + 1))
    done
    bad "$1: launcher never entered the blocking unit wait"
}
# loop_rounds: "<waiters> <re-asks>" the launcher's blocking loop has
# logged since its last unit resolve (`busctl call ... GetUnit`). The
# resolve runs in the foreground right before the loop's first spawn, so
# every line past it is the loop's; each round spawns one waiter, then
# re-asks once (`show -p ActiveState`). Counted in calls.log line order,
# each line one append, not by the shared sequence counter.
loop_rounds() {
    awk '
        index($0, "GetUnit") { w = 0; s = 0; next }
        index($0, ": busctl ") && index($0, " wait org.freedesktop.systemd1 ") { w++ }
        index($0, "show -p ActiveState") { s++ }
        END { printf "%d %d\n", w, s }
    ' "$HARNESS_STATE/calls.log"
}
wait_settled() {
    # wait_settled [tries]: the loop has re-asked at least once and as
    # often as it subscribed (re-asks >= waiters since the resolve, and
    # >= 1: a waiter killed before it logs never counts), up to tries x 0.1 s
    # (default ~10 s). wait_blocked alone is not enough before counting
    # polls: the waiter is backgrounded and the re-ask runs beside it, so
    # the re-ask may be logged after wait-ready -- inside a sample taken
    # at once, where it reads as a poll. Returns 1, never bad(), so a test
    # can prove a launcher that never re-asks cannot settle; settled_why
    # says what was seen.
    i=0
    while [ "$i" -lt "${1:-100}" ]; do
        r="$(loop_rounds)"
        w="${r% *}"; s="${r#* }"
        [ "$s" -ge 1 ] && [ "$s" -ge "$w" ] && return 0
        "$REAL_SLEEP" 0.1
        i=$((i + 1))
    done
    settled_why="$w waiter(s) subscribed, $s re-ask(s) after them"
    return 1
}
idle_shows() {
    # idle_shows <tag>: once the launcher is blocked and its one re-ask is
    # logged, count its manager asks over 0.6 s into c1 -> c2. A blocked
    # launcher asks nothing; any change is polling.
    wait_settled || bad "$1: launcher never re-asked after subscribing ($settled_why)"
    c1="$(show_count)"
    "$REAL_SLEEP" 0.6
    c2="$(show_count)"
}

# --- T1: happy path ------------------------------------------------
new_test 1
start_launcher
wait_log "start scoot-session.target" || bad "T1: launcher never started scoot-session.target"
wait_graphical "T1"
i_scoped="$(call_index 'dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE')"
[ -n "$i_scoped" ] || bad "T1: no scoped session import before the session start"
i_session="$(call_index 'start scoot-session.target')"
[ "$i_session" -gt "$i_scoped" ] || bad "T1: session target started before the display import"
ok "T1: session target starts after the scoped display import"
i_service="$(call_index 'start scoot.service')"
[ -n "$i_service" ] && [ "$i_service" -lt "$i_session" ] || bad "T1: service not started before the session target"
ok "T1: service starts first, session target after the import"
[ "$(cat "$HARNESS_STATE/swayidle")" = "active" ] || bad "T1: ConditionEnvironment probe unit did not start (got $(cat "$HARNESS_STATE/swayidle"))"
grep -q '^WAYLAND_DISPLAY=wayland-100$' "$HARNESS_STATE/env-at-graphical" || bad "T1: display missing from the manager when the graphical target was reached"
ok "T1: ConditionEnvironment unit starts with the display in the manager"
grep -q '^XDG_CURRENT_DESKTOP=scoot$' "$HARNESS_STATE/env-at-graphical" || bad "T1: desktop name missing from the manager when the graphical target was reached"
grep -q '^XDG_SESSION_TYPE=wayland$' "$HARNESS_STATE/env-at-graphical" || bad "T1: session type missing from the manager when the graphical target was reached"
ok "T1: session identity (desktop scoot, type wayland) reaches the manager with the display"
if grep -q -F "start graphical-session.target" "$HARNESS_STATE/calls.log"; then
    bad "T1: launcher starts graphical-session.target directly (RefuseManualStart)"
fi
ok "T1: graphical target reached by dependency only, never started directly"
wait_blocked "T1"
RC="$(end_session)"
[ "$RC" = "0" ] || bad "T1: launcher exit $RC, expected 0"
[ "$(state_of scoot.service)" = "inactive" ] && [ "$(state_of scoot-session.target)" = "inactive" ] \
    && [ "$(state_of graphical-session.target)" = "inactive" ] \
    || bad "T1: units leak after quit (service=$(state_of scoot.service) session=$(state_of scoot-session.target) graphical=$(state_of graphical-session.target))"
ok "T1: quit stops service, session and graphical targets (nothing leaks)"
env_has WAYLAND_DISPLAY && bad "T1: display leaks into the manager after quit"
env_has XDG_CURRENT_DESKTOP && bad "T1: desktop name leaks into the manager after quit"
env_has XDG_SESSION_TYPE && bad "T1: session type leaks into the manager after quit"
ok "T1: manager environment restored on the way out"

# --- T2: readiness deadline leaves nothing active -------------------
new_test 2
export ANSWER_AFTER=999999
start_launcher
RC="$(wait_exit)" || bad "T2: launcher never exited past the deadline"
[ "$RC" != "0" ] || bad "T2: deadline run exited 0"
ok "T2: readiness deadline fails the login (exit $RC)"
grep -q -F "start scoot-session.target" "$HARNESS_STATE/calls.log" \
    && bad "T2: session target started on a failed login"
ok "T2: session target never started on a failed login"
[ "$(state_of scoot.service)" = "inactive" ] || bad "T2: service left active after the deadline"
ok "T2: deadline stops the service (nothing active)"
env_has WAYLAND_DISPLAY && bad "T2: display leaks into the manager after the deadline"
env_has XDG_CURRENT_DESKTOP && bad "T2: desktop name leaks into the manager after the deadline"
env_has XDG_SESSION_TYPE && bad "T2: session type leaks into the manager after the deadline"
ok "T2: manager environment restored after the deadline"

# --- T3: stale session is healed, login proceeds --------------------
new_test 3
set_state scoot.service active
set_state scoot-session.target active
start_launcher
wait_log "start scoot-session.target" || bad "T3: healed login never reached the session target"
wait_graphical "T3"
grep -q -F "stop scoot-session.target" "$HARNESS_STATE/calls.log" \
    || bad "T3: stale clear did not stop the session target"
i_stop="$(call_index 'stop scoot-session.target')"
i_restart="$(call_index 'start scoot.service')"
[ "$i_stop" -lt "$i_restart" ] || bad "T3: stale stop not before the fresh service start"
ok "T3: stale units cleared (session target stopped) and the login proceeds"
[ "$(cat "$HARNESS_STATE/swayidle")" = "active" ] || bad "T3: healed login has no display-gated units"
ok "T3: healed login reaches the graphical target with the display"
wait_blocked "T3"
RC="$(end_session)"
[ "$RC" = "0" ] || bad "T3: healed launcher exit $RC"
ok "T3: healed session quits cleanly"

# --- T4: another launcher holds the lock: refuse at once ------------
new_test 4
mkdir "$XDG_RUNTIME_DIR/harness-flock"
start_launcher
RC="$(wait_exit)" || bad "T4: refusing launcher never exited"
[ "$RC" != "0" ] || bad "T4: second launcher exited 0"
if grep -q -F "start scoot.service" "$HARNESS_STATE/calls.log" \
    || grep -q -F "start scoot-session.target" "$HARNESS_STATE/calls.log"; then
    bad "T4: refusing launcher touched units"
fi
ok "T4: lock held elsewhere refuses without touching units (exit $RC)"

# --- T5: another desktop's graphical target: refuse -----------------
new_test 5
set_state graphical-session.target active
export ANSWER_AFTER=999999
start_launcher
RC="$(wait_exit)" || bad "T5: refusing launcher never exited"
[ "$RC" != "0" ] || bad "T5: login over another desktop exited 0"
[ "$(state_of graphical-session.target)" = "active" ] || bad "T5: refusing login stopped another session's target"
if grep -q -F "stop " "$HARNESS_STATE/calls.log"; then bad "T5: refusing login stopped units"; fi
ok "T5: foreign graphical target refuses, nothing stopped (exit $RC)"

# --- T6: no dbus tool: manager half still imported ------------------
# A closed PATH: the fakes minus the dbus tool, plus the bare system
# tools the launcher and driver call -- so `command -v
# dbus-update-activation-environment` fails even where the host has
# one, while nothing else breaks.
new_test 6
mkdir -p "$T/nodbus"
for f in "$FAKES"/*; do
    [ "${f##*/}" = "dbus-update-activation-environment" ] || ln -s "$f" "$T/nodbus/${f##*/}"
done
for t in cat cp cut date dirname env grep head mkdir mv python3 rm sed sleep stat; do
    [ -e "$T/nodbus/$t" ] || {
        p="$(PATH="$BASE_PATH" command -v "$t")" && ln -s "$p" "$T/nodbus/$t"
    }
done
export PATH="$T/nodbus"
start_launcher
wait_log "start scoot-session.target" || bad "T6: launcher without the dbus tool never reached the session target"
grep -q -F "import-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE" "$HARNESS_STATE/calls.log" \
    || bad "T6: no manager-half import without the dbus tool"
env_has WAYLAND_DISPLAY || bad "T6: display missing from the manager without the dbus tool"
env_has XDG_CURRENT_DESKTOP || bad "T6: desktop name missing from the manager without the dbus tool"
env_has XDG_SESSION_TYPE || bad "T6: session type missing from the manager without the dbus tool"
ok "T6: without the dbus tool the session identity still reaches the manager"
wait_blocked "T6"
RC="$(end_session)"
[ "$RC" = "0" ] || bad "T6: launcher exit $RC"
ok "T6: dbus-less session quits cleanly"

# --- T7: the session wait blocks instead of polling ------------------
new_test 7
start_launcher
wait_blocked "T7"
grep -q -F "scoot_2eservice" "$HARNESS_STATE/calls.log" \
    || bad "T7: blocking wait watches the wrong object (no scoot_2eservice path)"
ok "T7: session wait blocks in busctl wait on scoot.service's PropertiesChanged"
# (No structural assert on subscribe-before-check is possible here: the
# waiter runs in the background, so its log line races the foreground
# re-ask by design. The ordering lives in the launcher -- spawn first,
# ask after, `timeout 300` bounding the residual sliver -- and T9
# proves the wait still ends at once. The same race is why idle_shows
# waits for that re-ask before it counts: T26 proves real polling still
# fails here.)
idle_shows "T7"
[ "$c1" = "$c2" ] || bad "T7: idle session polled the manager $((c2 - c1)) times in 0.6 s (shows $c1 -> $c2)"
ok "T7: idle session asks the manager nothing while blocked (shows steady at $c1)"
RC="$(end_session)"
[ "$RC" = "0" ] || bad "T7: launcher exit $RC"
ok "T7: blocked session quits cleanly"

# --- T8: a re-exec storm neither exits nor costs a poll --------------
new_test 8
start_launcher
wait_blocked "T8"
wait_settled || bad "T8: launcher never re-asked after subscribing ($settled_why)"
c1="$(show_count)"
i=0
while [ "$i" -lt 50 ]; do
    : >"$HARNESS_STATE/manager-down"
    "$REAL_SLEEP" 0.02
    rm -f "$HARNESS_STATE/manager-down"
    "$REAL_SLEEP" 0.02
    i=$((i + 1))
done
[ -f "$T/exit-code" ] && bad "T8: launcher exited during the 50-re-exec storm (the #425 shape)"
ok "T8: launcher survives 50 re-execs without reading one as the session ending"
c2="$(show_count)"
[ "$c1" = "$c2" ] || bad "T8: storm cost $((c2 - c1)) manager polls (shows $c1 -> $c2)"
ok "T8: the storm costs zero polls (shows steady at $c1)"
RC="$(end_session)"
[ "$RC" = "0" ] || bad "T8: launcher exit $RC after the storm"
ok "T8: post-storm session quits cleanly"

# --- T9: logout ends the blocked wait at once ------------------------
new_test 9
start_launcher
wait_blocked "T9"
t0="$("$REAL_DATE" +%s)"
set_state scoot.service inactive
RC="$(wait_exit)" || bad "T9: launcher never exited after logout"
t1="$("$REAL_DATE" +%s)"
[ "$RC" = "0" ] || bad "T9: launcher exit $RC, expected 0"
dt=$((t1 - t0))
[ "$dt" -le 5 ] || bad "T9: logout took ${dt}s to end the session"
ok "T9: logout ends the session in ${dt}s (exit $RC)"

# --- T10: the carried limitation: a live foreign graphical target ----
# keeps its units' old display past a heal
new_test 10
printf 'WAYLAND_DISPLAY=wayland-99\n' >"$HARNESS_STATE/env-manager"
printf 'WAYLAND_DISPLAY=wayland-99\n' >"$HARNESS_STATE/env-at-graphical"
printf 'active' >"$HARNESS_STATE/swayidle"
set_state graphical-session.target active
set_state scoot.service active
set_state scoot-session.target active
start_launcher
wait_log "start scoot-session.target" || bad "T10: healed login never reached the session target"
[ "$(state_of graphical-session.target)" = "active" ] \
    || bad "T10: heal stopped another session's graphical target"
ok "T10: heal leaves the shared graphical target alone"
grep -q '^WAYLAND_DISPLAY=wayland-100$' "$HARNESS_STATE/env-manager" \
    || bad "T10: healed login did not import its own display"
[ "$(cat "$HARNESS_STATE/swayidle")" = "active" ] \
    || bad "T10: healed login re-ran the graphical-bound probe (got $(cat "$HARNESS_STATE/swayidle"))"
grep -q '^WAYLAND_DISPLAY=wayland-99$' "$HARNESS_STATE/env-at-graphical" \
    || bad "T10: graphical-bound units unexpectedly re-ran with the new display"
ok "T10: graphical-bound units keep the old display until logout (carried limitation, pinned)"
wait_blocked "T10"
RC="$(end_session)"
[ "$RC" = "0" ] || bad "T10: launcher exit $RC"
ok "T10: session over a foreign target quits cleanly"

# --- T11: no busctl: the 1 s poll fallback, loudly -------------------
new_test 11
mkdir -p "$T/nobusctl"
for f in "$FAKES"/*; do
    [ "${f##*/}" = "busctl" ] || ln -s "$f" "$T/nobusctl/${f##*/}"
done
for t in cat cp cut date dirname env grep head mkdir mv python3 rm sed sleep stat; do
    [ -e "$T/nobusctl/$t" ] || {
        p="$(PATH="$BASE_PATH" command -v "$t")" && ln -s "$p" "$T/nobusctl/$t"
    }
done
export PATH="$T/nobusctl"
start_launcher
wait_log "start scoot-session.target" || bad "T11: launcher without busctl never reached the session target"
ok "T11: without busctl the session still reaches its target"
RC="$(end_session)"
[ "$RC" = "0" ] || bad "T11: launcher exit $RC"
ok "T11: bus-less session quits cleanly"
# After exit the logs are complete: the fallback note must be there, and
# no bus call anywhere in the run.
grep -q -F "1 s poll" "$T/stderr.log" \
    || bad "T11: poll fallback ran silently (no '1 s poll' note on stderr)"
ok "T11: without busctl the session still works, saying it polls"
if grep -q -F "busctl" "$HARNESS_STATE/calls.log"; then bad "T11: launcher called busctl with none on PATH"; fi
ok "T11: fallback calls no bus at all"

# --- T12: no timeout(1): the bare blocking wait still works -----------
new_test 12
mkdir -p "$T/notimeout"
for f in "$FAKES"/*; do
    [ "${f##*/}" = "timeout" ] || ln -s "$f" "$T/notimeout/${f##*/}"
done
for t in cat cp cut date dirname env grep head mkdir mv python3 rm sed sleep stat; do
    [ -e "$T/notimeout/$t" ] || {
        p="$(PATH="$BASE_PATH" command -v "$t")" && ln -s "$p" "$T/notimeout/$t"
    }
done
export PATH="$T/notimeout"
start_launcher
wait_log "start scoot-session.target" || bad "T12: launcher without timeout never reached the session target"
wait_blocked "T12"
ok "T12: without timeout the session still blocks in the wait"
RC="$(end_session)"
[ "$RC" = "0" ] || bad "T12: launcher exit $RC"
ok "T12: timeout-less session quits cleanly"

# --- T13: a transient resolve failure costs a second, not the session --
new_test 13
: >"$HARNESS_STATE/bus-call-fail"
start_launcher
wait_log "start scoot-session.target" || bad "T13: launcher never reached the session target"
wait_stderr "1 s poll" || bad "T13: resolve failure did not fall back loudly"
ok "T13: an unresolvable unit wait falls back to the poll, saying so"
rm -f "$HARNESS_STATE/bus-call-fail"
wait_blocked "T13"
wait_stderr "available after all" || bad "T13: recovered resolve did not re-engage loudly"
ok "T13: the wait re-engages the moment the resolve succeeds"
idle_shows "T13"
[ "$c1" = "$c2" ] || bad "T13: re-engaged session polled $((c2 - c1)) times in 0.6 s (shows $c1 -> $c2)"
ok "T13: re-engaged session asks nothing while blocked (shows steady at $c1)"
RC="$(end_session)"
[ "$RC" = "0" ] || bad "T13: launcher exit $RC"
ok "T13: recovered session quits cleanly"

# --- T14: a wake consumed by an outage still ends the session -------
# The N1 shape: the terminal stop wakes the waiter (its signal
# consumed), the next re-asks land in a manager-down window (rc 2),
# then the manager answers "down". Polling through the outage ends the
# session at once; blocking on the fresh waiter -- whose baseline
# already includes the stop, so nothing will ever wake it -- stalls to
# the wait's timeout. Driver order: down flag first, then the stop.
# Every re-ask from the flag on is refused (the fake also refuses a
# `show` the flag catches mid-call), so the wake's re-ask is always
# unanswered, and a round still in flight at the flip can only add
# refusals, never a definite answer. The gate counts refusals, not
# shows: on the unfixed loop at most two ever land (that in-flight
# round's, then the wake's) before it blocks on a waiter that saw the
# stop, so it fails here or, at the latest, below.
new_test 14
start_launcher
wait_blocked "T14"
: >"$HARNESS_STATE/manager-down"
set_state scoot.service inactive
# The launcher must keep re-asking through the outage: three refused
# re-asks within 5 s. The fixed loop lands them in milliseconds (its
# `sleep 1` is instant under the fake); the unfixed loop blocks on the
# fresh waiter after at most two and the count sticks.
i=0
while [ "$i" -lt 50 ]; do
    [ "$(unanswered_count)" -ge 3 ] && break
    "$REAL_SLEEP" 0.1
    i=$((i + 1))
done
[ "$(unanswered_count)" -ge 3 ] \
    || bad "T14: launcher stopped asking while the manager was down ($(unanswered_count) re-asks refused, want 3)"
ok "T14: unanswered re-asks poll through the outage instead of blocking on a fresh waiter"
# The outage over and the service down, the session must end at once:
# gone within ~2 s, not at the wait's timeout.
t0="$("$REAL_DATE" +%s)"
rm -f "$HARNESS_STATE/manager-down"
i=0
while [ "$i" -lt 20 ]; do
    [ -f "$T/exit-code" ] && break
    "$REAL_SLEEP" 0.1
    i=$((i + 1))
done
[ -f "$T/exit-code" ] || bad "T14: session still hanging past the outage (the N1 stall: fresh waiter, consumed wake)"
RC="$(cat "$T/exit-code")"
t1="$("$REAL_DATE" +%s)"
[ "$RC" = "0" ] || bad "T14: launcher exit $RC, expected 0"
dt=$((t1 - t0))
[ "$dt" -le 2 ] || bad "T14: session took ${dt}s to end past the outage"
ok "T14: session ends in ${dt}s once the manager answers down (exit $RC)"

# --- T15: a console login still exports a Wayland session -------------
# The Chrome shape: `scoot-session` by hand from a VT (or over ssh)
# inherits `XDG_SESSION_TYPE=tty` -- describing the terminal it was run
# from, not the session being started -- and no desktop name. The
# launcher must still export `wayland`/`scoot` to the manager and the
# bus (the scoped import overwrites whatever the login sweep carried),
# and on exit restore the manager's own prior value rather than
# unsetting it. Fail-before: without the forced export the manager
# keeps `tty` and Chrome captures through X11 even on Wayland.
new_test 15
printf 'XDG_SESSION_TYPE=tty\n' >"$HARNESS_STATE/env-manager"
export XDG_SESSION_TYPE=tty
start_launcher
wait_log "start scoot-session.target" || { unset XDG_SESSION_TYPE; bad "T15: console login never reached the session target"; }
unset XDG_SESSION_TYPE
grep -q '^XDG_SESSION_TYPE=wayland$' "$HARNESS_STATE/env-manager" \
    || bad "T15: console login kept the terminal's tty session type (got $(grep '^XDG_SESSION_TYPE=' "$HARNESS_STATE/env-manager" || printf 'nothing'))"
ok "T15: console login exports XDG_SESSION_TYPE=wayland past an inherited tty"
grep -q '^XDG_CURRENT_DESKTOP=scoot$' "$HARNESS_STATE/env-manager" \
    || bad "T15: console login has no desktop name in the manager"
ok "T15: console login defaults the desktop name to scoot"
wait_blocked "T15"
RC="$(end_session)"
[ "$RC" = "0" ] || bad "T15: launcher exit $RC"
grep -q '^XDG_SESSION_TYPE=tty$' "$HARNESS_STATE/env-manager" \
    || bad "T15: prior session type not restored on exit"
env_has XDG_CURRENT_DESKTOP && bad "T15: defaulted desktop name leaks into the manager after quit"
ok "T15: exit restores the prior session type and drops the defaulted desktop name"

# --- T16: a configured agent spawns in the session, scrubbed --------
# `SCOOT_POLKIT_AGENT` names the agent (a bare path, the NixOS module
# renders the store path into the session entry): the launcher starts
# it once the display is known -- a polkit agent registers against
# its own logind session, and only the session scope has one -- with
# the inherited `XDG_SESSION_ID` (the greeter's, or the console's)
# scrubbed, so it can only register against its own scope.
# Fail-before: without the spawn nothing answers prompts; with the id
# inherited the agent registers against the wrong session.
new_test 16
export SCOOT_POLKIT_AGENT="$FAKES/agent"
export XDG_SESSION_ID=greeter-session-id
start_launcher
wait_log "start scoot-session.target" || { unset SCOOT_POLKIT_AGENT XDG_SESSION_ID; bad "T16: agent login never reached the session target"; }
i=0
while [ "$i" -lt 100 ] && [ ! -f "$HARNESS_STATE/agent-runs.log" ]; do "$REAL_SLEEP" 0.1; i=$((i + 1)); done
[ -f "$HARNESS_STATE/agent-runs.log" ] || { unset SCOOT_POLKIT_AGENT XDG_SESSION_ID; bad "T16: configured agent never ran"; }
ok "T16: configured agent spawns once the session is up"
grep -q '^run DISPLAY=\[wayland-100\]' "$HARNESS_STATE/agent-runs.log" \
    || { unset SCOOT_POLKIT_AGENT XDG_SESSION_ID; bad "T16: agent ran before the display was known (got $(head -1 "$HARNESS_STATE/agent-runs.log"))"; }
ok "T16: agent spawns after the display import, seeing the session display"
grep -q 'XDG_SESSION_ID=\[unset\]$' "$HARNESS_STATE/agent-runs.log" \
    || { unset SCOOT_POLKIT_AGENT XDG_SESSION_ID; bad "T16: agent inherited XDG_SESSION_ID (got $(head -1 "$HARNESS_STATE/agent-runs.log"))"; }
ok "T16: agent runs with the inherited session id scrubbed"
wait_blocked "T16"
RC="$(end_session)"
unset SCOOT_POLKIT_AGENT XDG_SESSION_ID
[ "$RC" = "0" ] || bad "T16: launcher exit $RC"
if grep -q -F "scoot-shutdown.target" "$HARNESS_STATE/calls.log"; then
    ok "T16: agent login tears the session down on exit"
else
    bad "T16: agent login never reached the shutdown target"
fi

# --- T17: a dead agent restarts --------------------------------------
# The fake exits at once, so the run count must grow while the
# session stands (the harness fakes `sleep`, so this proves restart,
# not the 2 s backoff -- that is in the loop above, by reading).
# Fail-before: a bare `&` leaves one run and never restarts, failing
# every later prompt silently until re-login.
new_test 17
export SCOOT_POLKIT_AGENT="$FAKES/agent"
start_launcher
wait_log "start scoot-session.target" || { unset SCOOT_POLKIT_AGENT; bad "T17: agent login never reached the session target"; }
i=0
while [ "$i" -lt 100 ] && [ ! -f "$HARNESS_STATE/agent-runs.log" ]; do "$REAL_SLEEP" 0.1; i=$((i + 1)); done
[ -f "$HARNESS_STATE/agent-runs.log" ] || { unset SCOOT_POLKIT_AGENT; bad "T17: configured agent never ran"; }
before="$(wc -l <"$HARNESS_STATE/agent-runs.log")"
"$REAL_SLEEP" 2.5
after="$(wc -l <"$HARNESS_STATE/agent-runs.log")"
[ "$after" -gt "$before" ] || { unset SCOOT_POLKIT_AGENT; bad "T17: dead agent never restarted (runs stayed at $before)"; }
ok "T17: dead agent restarts ($before -> $after runs)"
wait_blocked "T17"
RC="$(end_session)"
unset SCOOT_POLKIT_AGENT
[ "$RC" = "0" ] || bad "T17: launcher exit $RC"

# --- T19: ending the session stops a running agent ------------------
# A real agent lives for the whole session. Stopping the watcher alone
# would orphan it into the scope, still answering prompts for a session
# that is gone (and on the `die` path, for one that never started).
# Fail-before: the agent's pid outlives the launcher.
new_test 19
export SCOOT_POLKIT_AGENT="$FAKES/agent-long"
start_launcher
wait_log "start scoot-session.target" || { unset SCOOT_POLKIT_AGENT; bad "T19: agent login never reached the session target"; }
i=0
while [ "$i" -lt 100 ] && [ ! -s "$HARNESS_STATE/agent-long.pid" ]; do "$REAL_SLEEP" 0.1; i=$((i + 1)); done
[ -s "$HARNESS_STATE/agent-long.pid" ] || { unset SCOOT_POLKIT_AGENT; bad "T19: long-lived agent never ran"; }
agent_long_pid="$(cat "$HARNESS_STATE/agent-long.pid")"
kill -0 "$agent_long_pid" 2>/dev/null || { unset SCOOT_POLKIT_AGENT; bad "T19: long-lived agent is not running"; }
wait_blocked "T19"
RC="$(end_session)"
unset SCOOT_POLKIT_AGENT
[ "$RC" = "0" ] || bad "T19: launcher exit $RC"
i=0
while [ "$i" -lt 30 ] && kill -0 "$agent_long_pid" 2>/dev/null; do "$REAL_SLEEP" 0.1; i=$((i + 1)); done
if kill -0 "$agent_long_pid" 2>/dev/null; then
    kill "$agent_long_pid" 2>/dev/null
    bad "T19: the agent outlived the session (pid $agent_long_pid)"
fi
ok "T19: ending the session stops the running agent"

# --- T18: a missing agent binary is loud, not a wedge ----------------
# A set-but-not-executable path notes once on stderr and the login
# proceeds without prompts (polkit's own no-agent refusal covers
# privileged actions from there). Fail-before: blindly executing it
# loops a failing spawn every 2 s, spamming the greeter log.
new_test 18
export SCOOT_POLKIT_AGENT="$FAKES/no-such-agent"
start_launcher
wait_stderr "SCOOT_POLKIT_AGENT names nothing executable" || { unset SCOOT_POLKIT_AGENT; bad "T18: missing agent binary noted nothing"; }
ok "T18: missing agent binary notes once on stderr"
wait_log "start scoot-session.target" || { unset SCOOT_POLKIT_AGENT; bad "T18: login without an agent never reached the session target"; }
ok "T18: login proceeds without prompts when the agent is missing"
[ ! -f "$HARNESS_STATE/agent-runs.log" ] || { unset SCOOT_POLKIT_AGENT; bad "T18: missing agent binary ran anyway"; }
wait_blocked "T18"
RC="$(end_session)"
unset SCOOT_POLKIT_AGENT
[ "$RC" = "0" ] || bad "T18: launcher exit $RC"

# --- T20: no manager under a user-light login names the fix ---------
# The gh-462 shape: a getty autologin never starts `user@UID.service`,
# so `list-units` fails while logind reports the session `user-light`.
# The launcher still execs bare `scoot --tty` (the fake compositor
# refuses it, hence the nonzero exit), but first it names the cause
# and the one-line linger fix, mirrored into the journal past the tty
# takeover. Fail-before: only the generic note, no cause, no journal.
new_test 20
: >"$HARNESS_STATE/no-manager"
printf 'user-light\n' >"$HARNESS_STATE/session-class"
export XDG_SESSION_ID=test-session-20
"$LAUNCHER" >"$T/stdout.log" 2>"$T/stderr.log"
RC="$?"
unset XDG_SESSION_ID
[ "$RC" != "0" ] || bad "T20: fallback launcher exited 0 (the fake compositor refuses --tty)"
grep -q -F "no systemd user manager" "$T/stderr.log" \
    || bad "T20: fallback lost its generic note"
ok "T20: no manager still notes the bare fallback first"
grep -q -F "user-light" "$T/stderr.log" \
    || bad "T20: user-light login names no cause"
grep -q -F "linger = true" "$T/stderr.log" \
    || bad "T20: user-light login names no fix"
ok "T20: user-light login names the cause and the one-line linger fix"
grep -q -F "journalctl -b -t scoot-session" "$T/stderr.log" \
    || bad "T20: user-light login names no surviving copy"
grep -q -F "user-light" "$HARNESS_STATE/journal.log" \
    || bad "T20: diagnosis never reached the journal"
ok "T20: the diagnosis is mirrored into the journal past the tty takeover"

# --- T21: no manager outside user-light keeps the generic note ------
# Class `user` with no manager (s6, a seat with no manager, the webtop
# target): lingering would fix nothing, so no cause, no fix, and no
# journal write -- the generic note alone. Fail-before: identical
# output, so this pins the negative (no advice where none applies).
new_test 21
: >"$HARNESS_STATE/no-manager"
printf 'user\n' >"$HARNESS_STATE/session-class"
export XDG_SESSION_ID=test-session-21
"$LAUNCHER" >"$T/stdout.log" 2>"$T/stderr.log"
unset XDG_SESSION_ID
grep -q -F "no systemd user manager" "$T/stderr.log" \
    || bad "T21: fallback lost its generic note"
if grep -q -F "user-light" "$T/stderr.log"; then bad "T21: class user diagnosed as user-light"; fi
ok "T21: class user keeps the generic note (no linger advice)"
[ ! -f "$HARNESS_STATE/journal.log" ] || bad "T21: generic fallback wrote to the journal"
ok "T21: generic fallback touches no journal"

# --- T22: no loginctl to ask keeps the generic note -----------------
# A closed PATH without `loginctl` (nothing to report the class):
# best-effort means the generic note alone, never a loud failure.
# Fail-before: identical output, pinning the graceful degradation.
new_test 22
mkdir -p "$T/nologinctl"
for f in "$FAKES"/*; do
    [ "${f##*/}" = "loginctl" ] || ln -s "$f" "$T/nologinctl/${f##*/}"
done
for t in cat cp cut date dirname env grep head id mkdir mv python3 rm sed sleep stat; do
    [ -e "$T/nologinctl/$t" ] || {
        p="$(PATH="$BASE_PATH" command -v "$t")" && ln -s "$p" "$T/nologinctl/$t"
    }
done
export PATH="$T/nologinctl"
: >"$HARNESS_STATE/no-manager"
export XDG_SESSION_ID=test-session-22
"$LAUNCHER" >"$T/stdout.log" 2>"$T/stderr.log"
unset XDG_SESSION_ID
grep -q -F "no systemd user manager" "$T/stderr.log" \
    || bad "T22: fallback lost its generic note"
if grep -q -F "user-light" "$T/stderr.log"; then bad "T22: unasked session diagnosed as user-light"; fi
ok "T22: without loginctl the fallback stays generic, never loud"
[ ! -f "$HARNESS_STATE/journal.log" ] || bad "T22: generic fallback wrote to the journal"
ok "T22: generic fallback touches no journal"

# --- T23: a client's own socket is not the compositor's -------------
# An autostarted Firefox binds `$XDG_RUNTIME_DIR/wayland-proxy-<pid>`
# within the second the launcher's readiness poll sleeps, so the
# "exactly one new socket" discovery counted two and refused the login
# (the scoot-iso qemu-test LIVE-BAR-PROC-FAIL flake: the compositor was
# stopped ~1 s in, the greeter took the seat, and the reason went to a
# stderr nobody reads). Only `wayland-<number>` names are the
# compositor's: the login must complete on wayland-100.
# Fail-before: "found 2 new Wayland sockets", no session target.
new_test 23
export FOREIGN_SOCKET=wayland-proxy-4242
start_launcher
wait_log "start scoot-session.target" || bad "T23: a foreign socket stopped the login"
wait_graphical "T23"
grep -q -F "found 2 new Wayland sockets" "$T/stderr.log" && bad "T23: the foreign socket counted as the compositor's"
grep -q '^WAYLAND_DISPLAY=wayland-100$' "$HARNESS_STATE/env-at-graphical" \
    || bad "T23: the display was not the compositor's wayland-100"
ok "T23: a client's wayland-proxy-<pid> socket does not stop the login"
wait_blocked "T23"
RC="$(end_session)"
[ "$RC" = "0" ] || bad "T23: launcher exit $RC, expected 0"
ok "T23: the login ends clean"

# --- T24: a second compositor socket still refuses, and says why ----
# The guard stays for what it was written for: two `wayland-<number>`
# sockets mean concurrent sessions, so nothing is imported. The refusal
# also goes to the system journal: greetd gives the session's stderr to
# the tty the compositor is about to own, so a login that bounced back
# to the greeter left no trace anywhere.
new_test 24
export FOREIGN_SOCKET=wayland-101
start_launcher
RC="$(wait_exit)" || bad "T24: launcher never exited"
[ "$RC" != "0" ] || bad "T24: two compositor sockets exited 0"
grep -q -F "found 2 new Wayland sockets" "$T/stderr.log" || bad "T24: refusal reason missing from stderr"
grep -q -F "start scoot-session.target" "$HARNESS_STATE/calls.log" && bad "T24: session target started over two sockets"
[ "$(state_of scoot.service)" = "inactive" ] || bad "T24: service left active"
ok "T24: two compositor sockets refuse the login and stop the service"
grep -q -F "found 2 new Wayland sockets" "$HARNESS_STATE/journal.log" 2>/dev/null \
    || bad "T24: the refusal never reached the system journal"
grep -q -F -e "-t scoot-session" "$HARNESS_STATE/calls.log" || bad "T24: journal entry not tagged scoot-session"
ok "T24: a refused login leaves its reason in the journal (tag scoot-session)"

# --- T25: a reap's TERM kills a freshly forked child ----------------
# A child inherits the launcher's HUP/INT/TERM trap handlers until its
# shell resets them, a moment after the fork. On dash a TERM landing in
# that moment is dropped (marked pending, then the trap is cleared: the
# child lives on and the reap's `wait` blocks until it exits -- up to
# the waiter's 300 s bound) or runs the launcher's own `cleanup; exit
# 143` in the child. A TERM sent straight after the spawn lands there
# almost every time (measured on dash: 40/40 idle, 99/100 loaded), so
# the check below is deterministic in practice: it runs the launcher's
# real `arm_traps` and `spawn_untrapped` (extracted, `cleanup` stubbed
# to leave a mark), with the traps armed as in the session, spawns a
# child and TERMs it at once, 50 times. Every child must die of that
# TERM (status 143) and none may run the launcher's trap. A trapped
# spawn, or one that re-arms before the fork, fails here. It first
# checks that `arm_traps` armed a TERM trap at all (with none, every
# child dies of TERM and the check would pass for nothing). Runs under
# this harness's `sh` (dash on CI); bash resets traps before a child
# can take a signal, so there it passes either way, and the harness
# says so in a `warn:` line.
fns="$(awk '/^arm_traps\(\) \{/,/^}/; /^spawn_untrapped\(\) \{/,/^}/' "$LAUNCHER")"
printf '%s\n' "$fns" | grep -q '^spawn_untrapped() {' || bad "T25: launcher has no spawn_untrapped"
printf '%s\n' "$fns" | grep -q '^arm_traps() {' || bad "T25: launcher has no arm_traps"
T="$ROOT/t25"
mkdir -p "$T"
: >"$T/child-ran-trap"
[ -z "$(sh -c 'printf %s "${BASH_VERSION:-}"')" ] \
    || echo "warn: T25: sh is bash here, which resets traps before a child can take a signal: the 50/50 below cannot fail on the trap race (it can on dash)"
# `trap` goes to a file: dash prints nothing for `$(trap)`.
verdict="$(sh -c "$fns"'
cleanup() { printf "x\n" >>"$2"; }
arm_traps
trap >"$3"
grep -q "[[:space:]]\(SIG\)\{0,1\}TERM$" "$3" || { echo "arm_traps armed no TERM trap"; exit 0; }
i=0
while [ "$i" -lt 50 ]; do
    i=$((i + 1))
    spawn_untrapped "$1" 5
    p=$_scoot_bg
    kill "$p" 2>/dev/null
    # A survivor would sleep its 5 s out: a watchdog ends it after 2 s
    # (status 137) so a failure costs seconds, not minutes.
    ( "$1" 2; kill -KILL "$p" 2>/dev/null ) &
    dog=$!
    wait "$p"
    rc=$?
    kill -KILL "$dog" 2>/dev/null
    wait "$dog" 2>/dev/null
    if [ "$rc" -ne 143 ]; then echo "child $i survived its TERM (status $rc)"; exit 0; fi
done
echo clean
' t25 "$REAL_SLEEP" "$T/child-ran-trap" "$T/traps" 2>"$T/inner.err")"
inner_rc=$?
[ -n "$verdict" ] || verdict="inner shell failed (status $inner_rc): $(cat "$T/inner.err")"
case "$verdict" in
    clean) ;;
    child*) bad "T25: a TERM straight after spawn_untrapped did not kill the child: $verdict" ;;
    *) bad "T25: $verdict" ;;
esac
[ ! -s "$T/child-ran-trap" ] \
    || bad "T25: a child ran the launcher's signal trap ($(grep -c . "$T/child-ran-trap") times)"
ok "T25: a TERM straight after spawn_untrapped kills the child, which never runs the launcher's trap (50/50)"
# And every background child the launcher forks goes through it.
# Spawns inside `supervise_agent` run in its child, under its own
# traps, and are exempt.
spawns="$(awk '
    /^[A-Za-z_][A-Za-z0-9_]*\(\) *\{/ { fn = $1; sub(/\(\).*/, "", fn) }
    /^}/ { fn = "" }
    /^[[:space:]]*#/ { next }
    /[^&]&[[:space:]]*$/ {
        if (fn != "spawn_untrapped" && fn != "supervise_agent") print NR ": " $0
    }
' "$LAUNCHER")"
[ -z "$spawns" ] || bad "T25: background spawn under the launcher's traps (use spawn_untrapped): $spawns"
ok "T25: every background child is forked through spawn_untrapped"

# --- T26: the idle check still catches a launcher that really polls --
# T7, T8 and T13 count asks only once the loop's one re-ask is logged
# (wait_settled). That gate must not hide polling: the real launcher,
# edited to reap its waiter and re-ask every 0.2 s instead of blocking,
# must fail T7's check. No wait_blocked here: the edit reaps each
# waiter as soon as its re-ask returns, so on a loaded runner every
# waiter can die before it stamps wait-ready. The gate is the poller's
# own activity instead: its resolve, then wait_settled's re-ask.
new_test 26
POLLER="$T/scoot-session-polling"
# shellcheck disable=SC2016 # literal launcher text, expanded by the launcher
sed 's|^        wait "\$_scoot_waiter"$|        reap_waiter; "$REAL_SLEEP" 0.2; continue|' "$LAUNCHER" >"$POLLER"
chmod +x "$POLLER"
# shellcheck disable=SC2016 # literal launcher text
[ "$(grep -c -F '"$REAL_SLEEP" 0.2; continue' "$POLLER")" = 1 ] \
    || bad "T26: could not turn the launcher's blocking wait into a 0.2 s poll"
REAL_LAUNCHER="$LAUNCHER"
LAUNCHER="$POLLER"
start_launcher
wait_log "GetUnit" || bad "T26: polling launcher never resolved its unit wait"
idle_shows "T26"
[ "$c2" -gt "$c1" ] || bad "T26: a launcher polling every 0.2 s passed the idle check (shows steady at $c1)"
ok "T26: a launcher polling every 0.2 s fails the idle check (shows $c1 -> $c2 in 0.6 s)"
RC="$(end_session)"
[ "$RC" = "0" ] || bad "T26: polling launcher exit $RC"
LAUNCHER="$REAL_LAUNCHER"

# --- T27: a launcher that never re-asks cannot settle -----------------
# The gate waits for the re-ask that follows each subscribe; one that
# subscribes and blocks without asking (check-free, missing a stop that
# lands before the subscribe) must never settle, so T7 fails on it
# instead of counting zero.
new_test 27
SILENT="$T/scoot-session-no-reask"
awk '
    /_scoot_waiter=\$_scoot_bg/ { armed = 1 }
    armed && $0 == "    service_up \"$SERVICE\"" { print "    :"; armed = 0; edited++; next }
    { print }
    END { if (edited != 1) exit 1 }
' "$LAUNCHER" >"$SILENT" || bad "T27: could not drop the launcher's re-ask after subscribing"
chmod +x "$SILENT"
LAUNCHER="$SILENT"
start_launcher
wait_blocked "T27"
if wait_settled 20; then bad "T27: a launcher that never re-asks settled ($(loop_rounds))"; fi
ok "T27: a launcher that subscribes without re-asking never settles ($settled_why)"
pkill -TERM -P "$(cat "$T/pid")" 2>/dev/null
wait_exit >/dev/null || bad "T27: no-re-ask launcher ignored TERM"
LAUNCHER="$REAL_LAUNCHER"

echo "---"
echo "$PASS/$TOTAL asserts passed"
[ -n "$KEEP" ] || rm -rf "$ROOT"
