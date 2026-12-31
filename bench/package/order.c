// order PROGRAM ARGS: becomes PROGRAM, while a helper beside it notes which of its
// functions run, each once, in the order of their first call; also in processes of the same
// program that it starts, such as those that read pictures. ORDER_FNS lists where in the
// program they start (hex, one a line); each that ran is added to ORDER_OUT, with 1 if the
// program itself ran it and 2 if a helper did. For bench/package/order.py.
// On 64-bit ARM and x86: nearly all names are the same on both.
#define _GNU_SOURCE
#include <elf.h>
#include <errno.h>
#include <limits.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/ptrace.h>
#include <sys/uio.h>
#include <sys/wait.h>
#include <unistd.h>

#define MOST 100000
#ifdef __x86_64__
#include <sys/user.h>
// int3 is one byte, and the program then stands behind it.
#define BRK 0xccu
#define WIDE 0xfful
#define PAST 1
typedef struct user_regs_struct regs;
#define PC(r) (r).rip
#else
#include <asm/ptrace.h>
#define BRK 0xd4200000u
#define WIDE 0xfffffffful
#define PAST 0
typedef struct user_pt_regs regs;
#define PC(r) (r).pc
#endif
static unsigned long fn[MOST];
static unsigned was[MOST];
static char met[MOST];
static int n;

static void die(const char *why) { perror(why); _exit(9); }
static int less(const void *a, const void *b) {
    unsigned long x = *(const unsigned long *)a, y = *(const unsigned long *)b;
    return x < y ? -1 : x > y;
}
// Writes one instruction and returns the one that was there.
static unsigned swap(pid_t who, unsigned long at, unsigned now) {
    errno = 0;
    unsigned long both = ptrace(PTRACE_PEEKTEXT, who, at & ~7ul, 0);
    if (errno) die("order: read");
    int shift = (at & 7) * 8;
    unsigned old = both >> shift & WIDE;
    both = (both & ~(WIDE << shift)) | (unsigned long)now << shift;
    if (ptrace(PTRACE_POKETEXT, who, at & ~7ul, both)) die("order: write");
    return old;
}
// Where the program lies in each process or thread met so far.
static struct { pid_t who; unsigned long base; int kind; } in[MOST];
static int ins;
static unsigned long *base_in(pid_t who) {
    int i = 0; while (i < ins && in[i].who != who) i++;
    if (i == ins) { if (ins == MOST) die("order: too many processes"); in[ins++].who = who; in[i].base = 0; in[i].kind = 0; }
    return &in[i].base;
}
// 1 for the program itself and its threads, 2 for a helper that it starts.
static int kind_of(pid_t who, pid_t main_one) {
    int i = 0; while (i < ins && in[i].who != who) i++;
    if (i == ins || !in[i].kind) {
        char at[64], line[200]; int of = who; snprintf(at, sizeof at, "/proc/%d/status", who);
        FILE *f = fopen(at, "r"); while (f && fgets(line, sizeof line, f)) if (sscanf(line, "Tgid: %d", &of) == 1) break;
        if (f) fclose(f);
        base_in(who); in[i].kind = of == main_one ? 1 : 2;
    }
    return in[i].kind;
}
static int runs(pid_t who, const char *path) {
    char at[64], is[PATH_MAX]; snprintf(at, sizeof at, "/proc/%d/exe", who);
    ssize_t l = readlink(at, is, sizeof is - 1); if (l < 0) return 0;
    is[l] = 0; return !strcmp(is, path);
}
static unsigned long base_of(pid_t who, const char *path) {
    char at[64], line[PATH_MAX + 200]; unsigned long base = 0;
    snprintf(at, sizeof at, "/proc/%d/maps", who);
    FILE *f = fopen(at, "r"); if (!f) die(at);
    // The first mapping of the file is its start.
    while (!base && fgets(line, sizeof line, f)) if (strstr(line, path)) sscanf(line, "%lx", &base);
    fclose(f); if (!base) die("order: not mapped");
    return base;
}

static void watch(pid_t main_one, const char *path, int ready) {
    char real[PATH_MAX]; if (!realpath(path, real)) die(path);
    FILE *f = fopen(getenv("ORDER_FNS"), "r"), *out = fopen(getenv("ORDER_OUT"), "a");
    if (!f || !out) die("order: ORDER_FNS or ORDER_OUT");
    while (n < MOST && fscanf(f, "%lx", &fn[n]) == 1) n++;
    fclose(f); qsort(fn, n, sizeof *fn, less);
    if (ptrace(PTRACE_SEIZE, main_one, 0, PTRACE_O_TRACEEXEC | PTRACE_O_TRACECLONE | PTRACE_O_TRACEFORK | PTRACE_O_TRACEVFORK)) die("order: seize");
    if (write(ready, "", 1) != 1) die("order: pipe");
    close(ready);
    int begun = 0;
    for (;;) {
        int st; pid_t who = waitpid(-1, &st, __WALL);
        if (who < 0) _exit(0);
        if (!WIFSTOPPED(st)) { *base_in(who) = 0; for (int i = 0; i < ins; i++) if (in[i].who == who) in[i].kind = 0; continue; }
        int kind = kind_of(who, main_one);
        int sig = WSTOPSIG(st), event = st >> 16;
        if (event == PTRACE_EVENT_EXEC) {
            // Another program is none of this one's.
            if (!runs(who, real)) { *base_in(who) = 0; ptrace(PTRACE_DETACH, who, 0, 0); continue; }
            unsigned long base = *base_in(who) = base_of(who, real);
            for (int i = 0; i < n; i++) if (!(met[i] & kind)) { unsigned is = swap(who, base + fn[i], BRK); if (!begun) was[i] = is; }
            begun = 1;
        }
        if (event) sig = 0;
        else if (sig == SIGTRAP && begun) {
            unsigned long base = *base_in(who);
            if (!base) base = *base_in(who) = base_of(who, real);
            regs g; struct iovec io = { &g, sizeof g };
            if (ptrace(PTRACE_GETREGSET, who, NT_PRSTATUS, &io) == 0) {
                unsigned long pc = PC(g) - PAST, at = pc - base, *k = bsearch(&at, fn, n, sizeof *fn, less);
                if (k) {
                    sig = 0;
                    // Each process has its own text; another thread may have come to it at the same time.
                    swap(who, pc, was[k - fn]);
                    if (PAST) { PC(g) = pc; if (ptrace(PTRACE_SETREGSET, who, NT_PRSTATUS, &io)) die("order: back"); }
                    if (!(met[k - fn] & kind)) { met[k - fn] |= kind; fprintf(out, "%lx %d\n", at, kind); fflush(out); }
                }
            }
        }
        ptrace(PTRACE_CONT, who, 0, sig);
    }
}

int main(int c, char **v) {
    int both[2]; char go;
    if (c < 2 || pipe(both)) die("order: usage");
    pid_t me = getpid(), kid = fork();
    if (kid == 0) {
        // Nobody's child, so that the program never hears of it.
        pid_t helper = fork();
        if (helper) _exit(0);
        close(both[0]); watch(me, v[1], both[1]); _exit(0);
    }
    waitpid(kid, 0, 0); prctl(PR_SET_PTRACER, PR_SET_PTRACER_ANY); close(both[1]);
    if (read(both[0], &go, 1) != 1) die("order: helper");
    close(both[0]); unsetenv("ORDER_FNS"); unsetenv("ORDER_OUT");
    execv(v[1], v + 1); die(v[1]);
}
