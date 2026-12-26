// Plays libseat, libinput, libudev and the kernel's side of a card for one
// program, by asking the machine that machine.py pretends to be. It is
// preloaded, and stands in the libraries' places too.
//
// Written from the headers and the documentation of libseat 0.9, libinput 1.31,
// libudev and the kernel's DRM. What a real one refuses is refused here; what
// a real one would answer with a crash or nonsense is told to the machine
// as "wrong".
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/uio.h>
#include <sys/un.h>
#include <poll.h>
#include <unistd.h>
#include <signal.h>
#include <stddef.h>
#include <sys/prctl.h>
#include <sys/sysmacros.h>
#include <ucontext.h>
#include <linux/audit.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <libinput.h>
#include <libseat.h>
#include <libudev.h>

enum { OPEN_SEAT = 1, CLOSE_SEAT, DISABLE, SWITCH, OPEN_DEVICE, CLOSE_DEVICE, IOCTL, MMAP, ASSIGN, WRONG, LED, INPUT_GONE, DELIVERED, UEVENTS, LISTEN };

struct ask { uint32_t op, a; uint64_t b, c; };
struct answer { int32_t kind, ret, err; uint32_t n; uint64_t at; };
enum { DONE, WRITE, READ };

static int line = -1;
static pthread_mutex_t one = PTHREAD_MUTEX_INITIALIZER;

static long raw_close(int fd) { return syscall(SYS_close, fd); }

static int connected(void) {
    if (line >= 0) return 1;
    const char *path = getenv("STANDIN_SOCKET");
    if (!path) return 0;
    struct sockaddr_un to = { .sun_family = AF_UNIX };
    snprintf(to.sun_path, sizeof to.sun_path, "%s", path);
    int fd = syscall(SYS_socket, AF_UNIX, SOCK_SEQPACKET | SOCK_CLOEXEC, 0);
    if (fd < 0 || connect(fd, (void *)&to, sizeof to) < 0) { if (fd >= 0) raw_close(fd); return 0; }
    line = fd;
    return 1;
}

// One question, with what the machine reads from and writes to our memory for
// it, as the kernel does: a bad address is EFAULT there and no crash.
static int ask(struct ask q, const void *more, size_t n, int *got) {
    static char room[1 << 18];
    if (!connected()) { errno = ENOENT; return -1; }
    pthread_mutex_lock(&one);
    struct iovec out[2] = { { &q, sizeof q }, { (void *)more, n } };
    struct msghdr m = { .msg_iov = out, .msg_iovlen = 2 };
    int ret = -1, err = EIO;
    if (sendmsg(line, &m, MSG_NOSIGNAL) < 0) goto end;
    for (;;) {
        struct answer a;
        char control[CMSG_SPACE(sizeof(int))];
        struct iovec in[2] = { { &a, sizeof a }, { room, sizeof room } };
        struct msghdr r = { .msg_iov = in, .msg_iovlen = 2, .msg_control = control, .msg_controllen = sizeof control };
        ssize_t have;
        do have = recvmsg(line, &r, MSG_CMSG_CLOEXEC); while (have < 0 && errno == EINTR);
        if (have < (ssize_t)sizeof a) goto end;
        struct cmsghdr *c = CMSG_FIRSTHDR(&r);
        if (c && got) memcpy(got, CMSG_DATA(c), sizeof(int));
        if (a.kind == DONE) { ret = a.ret; err = a.err; break; }
        struct iovec here = { room, a.n }, there = { (void *)(uintptr_t)a.at, a.n };
        ssize_t did = a.kind == WRITE ? process_vm_writev(getpid(), &here, 1, &there, 1, 0) : process_vm_readv(getpid(), &here, 1, &there, 1, 0);
        int ok = did == (ssize_t)a.n;
        struct iovec back[2] = { { &ok, sizeof ok }, { room, a.kind == READ && ok ? a.n : 0 } };
        struct msghdr s = { .msg_iov = back, .msg_iovlen = 2 };
        if (sendmsg(line, &s, MSG_NOSIGNAL) < 0) goto end;
    }
end:
    pthread_mutex_unlock(&one);
    if (ret < 0) errno = err;
    return ret;
}

static void wrong(const char *f, ...) {
    char text[300];
    va_list l;
    va_start(l, f);
    int n = vsnprintf(text, sizeof text, f, l);
    va_end(l);
    int keep = errno;
    ask((struct ask){ .op = WRONG }, text, n, NULL);
    errno = keep;
}

// Descriptors that stand for something, by what they are: copies count too.
struct known { ino_t ino; int what; uint32_t device; };
enum { CARD = 1, EVDEV, NETLINK };
static struct known known[64];

static ino_t ino_of(int fd) { struct stat s; return fstat(fd, &s) < 0 ? 0 : s.st_ino; }
static struct known *what(int fd) {
    if (line < 0) return NULL;
    ino_t i = ino_of(fd);
    for (int k = 0; i && k < 64; k++) if (known[k].ino == i) return &known[k];
    return NULL;
}
static void know(int fd, int w, uint32_t device) {
    static int next;
    struct known *k = what(fd);
    // The oldest device makes room, but never the card: over days they come and go by the hundred.
    for (int tries = 0; !k && tries < 64; tries++) { struct known *old = &known[next++ % 64]; if (old->what != CARD && old->what != NETLINK) k = old; }
    if (!k) k = &known[next++ % 64];
    *k = (struct known){ ino_of(fd), w, device };
}

// The kernel.

int ioctl(int fd, unsigned long request, ...) {
    va_list l;
    va_start(l, request);
    void *arg = va_arg(l, void *);
    va_end(l);
    if ((request >> 8 & 0xff) != 'd' || line < 0) return syscall(SYS_ioctl, fd, request, arg);
    struct known *k = what(fd);
    // Mesa's own business with the render node, which the box has on request.
    if ((!k || k->what != CARD) && getenv("GPU_NODE")) return syscall(SYS_ioctl, fd, request, arg);
    if (!k || k->what != CARD) { wrong("a card's ioctl %#lx on descriptor %d, which is none", request, fd); errno = ENOTTY; return -1; }
    return ask((struct ask){ IOCTL, k->device, request, (uintptr_t)arg }, NULL, 0, NULL);
}

void *mmap(void *at, size_t size, int prot, int flags, int fd, off_t offset) {
    struct known *k = fd >= 0 && line >= 0 ? what(fd) : NULL;
    if (!k || k->what != CARD) return (void *)syscall(SYS_mmap, at, size, prot, flags, fd, offset);
    if (!(flags & 1)) { errno = EINVAL; return (void *)-1; }
    int file = -1;
    if (ask((struct ask){ MMAP, k->device, offset, size }, NULL, 0, &file) < 0) return (void *)-1;
    void *p = (void *)syscall(SYS_mmap, at, size, prot, flags, file, 0);
    raw_close(file);
    return p;
}
void *mmap64(void *at, size_t size, int prot, int flags, int fd, off_t offset) { return mmap(at, size, prot, flags, fd, offset); }

// Rust's libraries ask the kernel without going through libc. The kernel hands
// such a request for a card back to us as a signal, and the program finds our
// answer where the kernel's would be.
#ifdef __aarch64__
#define NUMBER(u) (u)->uc_mcontext.regs[8]
#define ARG(u, n) (u)->uc_mcontext.regs[n]
#define RESULT(u) (u)->uc_mcontext.regs[0]
#else
static const int places[] = { REG_RDI, REG_RSI, REG_RDX, REG_R10, REG_R8, REG_R9 };
#define NUMBER(u) (u)->uc_mcontext.gregs[REG_RAX]
#define ARG(u, n) (u)->uc_mcontext.gregs[places[n]]
#define RESULT(u) (u)->uc_mcontext.gregs[REG_RAX]
#endif
static void trapped(int n, siginfo_t *i, void *context) {
    (void)n;
    ucontext_t *u = context;
    int keep = errno;
    long r = i->si_syscall == SYS_ioctl ? (long)ioctl(ARG(u, 0), ARG(u, 1), (void *)ARG(u, 2))
        : (long)mmap((void *)ARG(u, 0), ARG(u, 1), ARG(u, 2), ARG(u, 3), ARG(u, 4), ARG(u, 5));
    RESULT(u) = r == -1 ? -errno : r;
    errno = keep;
}
__attribute__((constructor)) static void expect(void) {
    struct sigaction a = { .sa_sigaction = trapped, .sa_flags = SA_SIGINFO | SA_RESTART | SA_NODEFER };
    sigaction(SIGSYS, &a, NULL);
}
static void trap(void) {
    static int did;
    // Mesa's own ioctls would come back here for ever, and we go through libc.
    if (did++ || getenv("GPU_NODE")) return;
    struct sock_filter all[] = {
        BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, nr)),
        BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_ioctl, 0, 3),
        BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, args[1])),
        BPF_STMT(BPF_ALU | BPF_AND | BPF_K, 0xff00),
        BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, 'd' << 8, 3, 4),
        BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_mmap, 0, 3),
        // The machine's offsets are beyond 32 bits, and no file here is.
        BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, args[5]) + 4),
        BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, 0, 1, 0),
        BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_TRAP),
        BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW),
    };
    struct sock_fprog p = { sizeof all / sizeof *all, all };
    prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
    if (prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &p) < 0) wrong("no filter for what goes past libc: %s", strerror(errno));
}

int socket(int domain, int type, int protocol) {
    if (domain != AF_NETLINK || protocol != 15 || line < 0) return syscall(SYS_socket, domain, type, protocol);
    int fd = -1;
    if (ask((struct ask){ UEVENTS, !!(type & SOCK_NONBLOCK) }, NULL, 0, &fd) < 0) return -1;
    know(fd, NETLINK, 0);
    return fd;
}

int bind(int fd, const struct sockaddr *to, socklen_t n) {
    struct known *k = what(fd);
    if (!k || k->what != NETLINK) return syscall(SYS_bind, fd, to, n);
    uint32_t words[3];
    if (n < 12 || to->sa_family != AF_NETLINK) { errno = EINVAL; return -1; }
    memcpy(words, to, 12);
    // Group 1 is the kernel's own; udev's is 2.
    return ask((struct ask){ LISTEN, words[2] }, NULL, 0, NULL);
}

// libseat.

struct libseat { const struct libseat_seat_listener *listener; void *data; int fd; int asked; int active; };
static struct libseat *the_seat;

static int is_seat(struct libseat *s, const char *f) {
    if (s && s == the_seat) return 1;
    wrong("%s on a seat that is not open", f);
    errno = EINVAL;
    return 0;
}

struct libseat *libseat_open_seat(const struct libseat_seat_listener *listener, void *data) {
    if (!listener || !listener->enable_seat || !listener->disable_seat) { errno = EINVAL; return NULL; }
    int fd = -1;
    if (ask((struct ask){ OPEN_SEAT }, NULL, 0, &fd) < 0) return NULL;
    struct libseat *s = calloc(1, sizeof *s);
    *s = (struct libseat){ listener, data, fd };
    trap();
    return the_seat = s;
}
int libseat_disable_seat(struct libseat *s) {
    if (!is_seat(s, "libseat_disable_seat")) return -1;
    if (!s->asked) wrong("libseat_disable_seat, though nobody asked for the seat");
    s->asked = 0;
    return ask((struct ask){ DISABLE }, NULL, 0, NULL);
}
int libseat_close_seat(struct libseat *s) {
    if (!is_seat(s, "libseat_close_seat")) return -1;
    int r = ask((struct ask){ CLOSE_SEAT }, NULL, 0, NULL);
    raw_close(s->fd);
    the_seat = NULL;
    free(s);
    return r;
}
int libseat_open_device(struct libseat *s, const char *path, int *fd) {
    if (!is_seat(s, "libseat_open_device")) return -1;
    int got = -1;
    int id = ask((struct ask){ OPEN_DEVICE }, path, strlen(path), &got);
    if (id < 0) return -1;
    know(got, strstr(path, "/dri/") ? CARD : EVDEV, id);
    *fd = got;
    return id;
}
int libseat_close_device(struct libseat *s, int id) {
    if (!is_seat(s, "libseat_close_device")) return -1;
    return ask((struct ask){ CLOSE_DEVICE, id }, NULL, 0, NULL);
}
const char *libseat_seat_name(struct libseat *s) {
    if (!is_seat(s, "libseat_seat_name")) return NULL;
    return "seat0";
}
int libseat_switch_session(struct libseat *s, int n) { return is_seat(s, "libseat_switch_session") ? ask((struct ask){ SWITCH, n }, NULL, 0, NULL) : -1; }
int libseat_get_fd(struct libseat *s) { return is_seat(s, "libseat_get_fd") ? s->fd : -1; }
int libseat_dispatch(struct libseat *s, int timeout) {
    if (!is_seat(s, "libseat_dispatch")) return -1;
    struct pollfd p = { s->fd, POLLIN };
    int n = poll(&p, 1, timeout);
    if (n <= 0) return n < 0 && errno != EINTR ? -1 : 0;
    n = 0;
    char what;
    ssize_t r;
    while ((r = read(s->fd, &what, 1)) == 1) {
        n++;
        s->active = what == 'e';
        s->asked = what == 'd';
        ask((struct ask){ DELIVERED, what }, NULL, 0, NULL);
        if (what == 'e') s->listener->enable_seat(s, s->data); else s->listener->disable_seat(s, s->data);
    }
    // The daemon is gone.
    if (r == 0) { errno = EPIPE; return -1; }
    return n;
}
void libseat_set_log_handler(libseat_log_func h) { (void)h; }
void libseat_set_log_level(enum libseat_log_level l) { (void)l; }

// udev.

struct udev { int refs; };
struct udev *udev_new(void) { struct udev *u = calloc(1, sizeof *u); u->refs = 1; return u; }
struct udev *udev_ref(struct udev *u) { u->refs++; return u; }
struct udev *udev_unref(struct udev *u) { if (u->refs-- == 1) free(u); return NULL; }

struct udev_list_entry { char name[128]; struct udev_list_entry *next; };
struct udev_enumerate { struct udev_list_entry card; int cards, found; };
#define CARD_PATH "/sys/devices/platform/standin/drm/card0"
struct udev_enumerate *udev_enumerate_new(struct udev *u) { (void)u; return calloc(1, sizeof(struct udev_enumerate)); }
int udev_enumerate_add_match_subsystem(struct udev_enumerate *e, const char *s) { e->cards = !strcmp(s, "drm"); return 0; }
int udev_enumerate_add_match_sysname(struct udev_enumerate *e, const char *s) { if (strncmp(s, "card", 4)) e->cards = 0; return 0; }
int udev_enumerate_scan_devices(struct udev_enumerate *e) { e->found = e->cards; strcpy(e->card.name, CARD_PATH); return 0; }
struct udev_list_entry *udev_enumerate_get_list_entry(struct udev_enumerate *e) { return e->found ? &e->card : NULL; }
struct udev_enumerate *udev_enumerate_unref(struct udev_enumerate *e) { free(e); return NULL; }
struct udev_list_entry *udev_list_entry_get_next(struct udev_list_entry *e) { return e->next; }
const char *udev_list_entry_get_name(struct udev_list_entry *e) { return e->name; }

struct udev_device { int refs; struct udev *udev; char action[16], path[128], node[64]; };
static struct udev_device *device_at(struct udev *u, const char *path) {
    struct udev_device *d = calloc(1, sizeof *d);
    d->refs = 1;
    d->udev = u;
    snprintf(d->path, sizeof d->path, "%s", path);
    const char *last = strrchr(path, '/');
    if (last && strstr(path, "/drm/")) snprintf(d->node, sizeof d->node, "/dev/dri/%s", last + 1);
    return d;
}
struct udev_device *udev_device_new_from_syspath(struct udev *u, const char *p) { return device_at(u, p); }
struct udev_device *udev_device_ref(struct udev_device *d) { d->refs++; return d; }
struct udev_device *udev_device_unref(struct udev_device *d) { if (d->refs-- == 1) free(d); return NULL; }
struct udev *udev_device_get_udev(struct udev_device *d) { return d->udev; }
const char *udev_device_get_syspath(struct udev_device *d) { return d->path; }
const char *udev_device_get_devnode(struct udev_device *d) { return d->node[0] ? d->node : NULL; }
const char *udev_device_get_sysattr_value(struct udev_device *d, const char *k) { (void)d; (void)k; return NULL; }
const char *udev_device_get_property_value(struct udev_device *d, const char *k) { return !strcmp(k, "ACTION") && d->action[0] ? d->action : NULL; }
const char *udev_device_get_action(struct udev_device *d) { return d->action[0] ? d->action : NULL; }
struct udev_device *udev_device_get_parent_with_subsystem_devtype(struct udev_device *d, const char *a, const char *b) { (void)d; (void)a; (void)b; return NULL; }
// What the card's descriptor says it is: see open_device in machine.py.
dev_t udev_device_get_devnum(struct udev_device *d) { return d->node[0] ? makedev(5, 2) : 0; }

struct udev_monitor { struct udev *udev; int fd; };
struct udev_monitor *udev_monitor_new_from_netlink(struct udev *u, const char *name) {
    (void)name;
    struct udev_monitor *m = calloc(1, sizeof *m);
    m->udev = u;
    m->fd = socket(AF_NETLINK, SOCK_RAW | SOCK_CLOEXEC | SOCK_NONBLOCK, 15);
    return m;
}
int udev_monitor_filter_add_match_subsystem_devtype(struct udev_monitor *m, const char *a, const char *b) { (void)m; (void)a; (void)b; return 0; }
int udev_monitor_enable_receiving(struct udev_monitor *m) { (void)m; return ask((struct ask){ LISTEN, 2 }, NULL, 0, NULL); }
int udev_monitor_get_fd(struct udev_monitor *m) { return m->fd; }
struct udev_device *udev_monitor_receive_device(struct udev_monitor *m) {
    char text[4096];
    ssize_t n = recv(m->fd, text, sizeof text - 1, MSG_DONTWAIT);
    if (n <= 0) return NULL;
    text[n] = 0;
    char *at = strchr(text, '@');
    if (!at) return NULL;
    char path[128];
    snprintf(path, sizeof path, "/sys%s", at + 1);
    struct udev_device *d = device_at(m->udev, path);
    snprintf(d->action, sizeof d->action, "%.*s", (int)(at - text), text);
    return d;
}
struct udev_monitor *udev_monitor_unref(struct udev_monitor *m) { raw_close(m->fd); free(m); return NULL; }

// libinput.

// As machine.py packs it.
struct wired { uint32_t type, device; uint64_t time; double v[16]; int32_t i[8]; };
struct libinput_tablet_tool { int refs; uint32_t type; uint64_t serial, id; int has; };
struct libinput_device { int refs, id, fd, there, natural, caps, leds; char name[48], path[64]; uint32_t down[32]; struct libinput *in; };
struct libinput_event { struct wired w; struct libinput_device *device; struct libinput_tablet_tool *tool; struct libinput_event *next; struct libinput *in; };
struct libinput {
    int refs, fd, suspended, out;
    const struct libinput_interface *calls;
    void *data;
    struct libinput_device *devices[16];
    struct libinput_tablet_tool *tools[8];
    struct libinput_event *first, **last;
};

static void queue(struct libinput *l, struct wired w, struct libinput_device *d) {
    struct libinput_event *e = calloc(1, sizeof *e);
    e->w = w;
    e->device = d;
    e->in = l;
    if (d) d->refs++;
    if (w.type >= 600 && w.type < 700) {
        for (int k = 0; k < 8; k++) {
            if (!l->tools[k]) { l->tools[k] = calloc(1, sizeof **l->tools); *l->tools[k] = (struct libinput_tablet_tool){ 1, w.i[4], (uint32_t)w.i[5], 0x802, w.i[6] }; }
            if (l->tools[k]->serial == (uint32_t)w.i[5] && l->tools[k]->type == (uint32_t)w.i[4]) { e->tool = l->tools[k]; break; }
        }
    }
    *l->last = e;
    l->last = &e->next;
}

struct libinput *libinput_udev_create_context(const struct libinput_interface *i, void *data, struct udev *u) {
    if (!i || !u) return NULL;
    struct libinput *l = calloc(1, sizeof *l);
    l->refs = 1;
    l->fd = -1;
    l->calls = i;
    l->data = data;
    l->last = &l->first;
    return l;
}
// A device is opened by the caller's function, which has to ask the seat.
static void open_device(struct libinput *l, struct libinput_device *d) {
    int fd = l->calls->open_restricted(d->path, O_RDWR | O_NONBLOCK | O_CLOEXEC, l->data);
    if (fd < 0) return;
    struct known *k = what(fd);
    if (!k || k->what != EVDEV) wrong("%s was opened without the seat", d->path);
    d->fd = fd;
    d->there = 1;
    queue(l, (struct wired){ LIBINPUT_EVENT_DEVICE_ADDED, d->id }, d);
}
static void close_device(struct libinput *l, struct libinput_device *d, int tell) {
    if (!d->there) return;
    // Nothing stays pressed on a device that is gone.
    for (int k = 0; k < 32; k++) if (d->down[k] && tell) queue(l, (struct wired){ .type = LIBINPUT_EVENT_KEYBOARD_KEY, .device = d->id, .i = { d->down[k], 0 } }, d);
    memset(d->down, 0, sizeof d->down);
    l->calls->close_restricted(d->fd, l->data);
    if (fcntl(d->fd, F_GETFD) >= 0 && what(d->fd)) wrong("%s was closed for libinput and is still open", d->path);
    d->there = 0;
    if (tell) queue(l, (struct wired){ LIBINPUT_EVENT_DEVICE_REMOVED, d->id }, d);
}
int libinput_udev_assign_seat(struct libinput *l, const char *seat) {
    if (l->fd >= 0) return -1;
    char list[2048] = "";
    int fd = -1;
    int n = ask((struct ask){ ASSIGN, 0, sizeof list, (uintptr_t)list }, seat, strlen(seat), &fd);
    if (n < 0) return -1;
    l->fd = fd;
    // "path|name|capabilities|natural" a line.
    char *save, *at = strtok_r(list, "\n", &save);
    for (int k = 0; at && k < 16; k++, at = strtok_r(NULL, "\n", &save)) {
        struct libinput_device *d = l->devices[k] = calloc(1, sizeof *d);
        d->refs = 1;
        d->id = k;
        d->in = l;
        if (sscanf(at, "%63[^|]|%47[^|]|%d|%d", d->path, d->name, &d->caps, &d->natural) != 4) abort();
        open_device(l, d);
    }
    return 0;
}
int libinput_get_fd(struct libinput *l) { return l->fd; }
int libinput_dispatch(struct libinput *l) {
    struct wired w;
    while (read(l->fd, &w, sizeof w) == sizeof w) {
        struct libinput_device *d = w.device < 16 ? l->devices[w.device] : NULL;
        if (!d) continue;
        if (w.type == LIBINPUT_EVENT_DEVICE_REMOVED) { close_device(l, d, 1); continue; }
        if (w.type == LIBINPUT_EVENT_DEVICE_ADDED) { if (!d->there && !l->suspended) open_device(l, d); continue; }
        if (!d->there) continue;
        if (w.type == LIBINPUT_EVENT_KEYBOARD_KEY) {
            int k = 0;
            while (k < 31 && d->down[k] != (w.i[1] ? 0 : (uint32_t)w.i[0])) k++;
            d->down[k] = w.i[1] ? w.i[0] : 0;
        }
        queue(l, w, d);
    }
    return 0;
}
struct libinput_event *libinput_get_event(struct libinput *l) {
    struct libinput_event *e = l->first;
    if (!e) return NULL;
    l->first = e->next;
    if (!l->first) l->last = &l->first;
    e->next = NULL;
    l->out++;
    return e;
}
enum libinput_event_type libinput_next_event_type(struct libinput *l) { return l->first ? l->first->w.type : LIBINPUT_EVENT_NONE; }
struct libinput_device *libinput_device_ref(struct libinput_device *d) { d->refs++; return d; }
struct libinput_device *libinput_device_unref(struct libinput_device *d) {
    if (d->refs <= 0) wrong("a libinput device was let go of too often");
    d->refs--;
    return NULL;
}
void libinput_event_destroy(struct libinput_event *e) {
    if (!e) return;
    e->in->out--;
    if (e->device) e->device->refs--;
    free(e);
}
void libinput_suspend(struct libinput *l) {
    if (l->suspended) return;
    l->suspended = 1;
    for (int k = 0; k < 16; k++) if (l->devices[k]) close_device(l, l->devices[k], 1);
}
int libinput_resume(struct libinput *l) {
    if (!l->suspended) return 0;
    l->suspended = 0;
    for (int k = 0; k < 16; k++) if (l->devices[k] && !l->devices[k]->there) open_device(l, l->devices[k]);
    return 0;
}
struct libinput *libinput_ref(struct libinput *l) { l->refs++; return l; }
struct libinput *libinput_unref(struct libinput *l) {
    if (!l || --l->refs) return l;
    if (l->out) wrong("%d events of libinput were never destroyed", l->out);
    for (int k = 0; k < 16; k++) if (l->devices[k]) close_device(l, l->devices[k], 0);
    ask((struct ask){ INPUT_GONE }, NULL, 0, NULL);
    raw_close(l->fd);
    free(l);
    return NULL;
}

enum libinput_event_type libinput_event_get_type(struct libinput_event *e) { return e->w.type; }
struct libinput *libinput_event_get_context(struct libinput_event *e) { return e->in; }
struct libinput_device *libinput_event_get_device(struct libinput_event *e) { return e->device; }

const char *libinput_device_get_name(struct libinput_device *d) { return d->name; }
const char *libinput_device_get_sysname(struct libinput_device *d) { return strrchr(d->path, '/') + 1; }
unsigned libinput_device_get_id_product(struct libinput_device *d) { return 0x10 + d->id; }
unsigned libinput_device_get_id_vendor(struct libinput_device *d) { (void)d; return 0x56a; }
struct udev_device *libinput_device_get_udev_device(struct libinput_device *d) { (void)d; return NULL; }
int libinput_device_has_capability(struct libinput_device *d, enum libinput_device_capability c) { return d->caps >> c & 1; }
int libinput_device_config_scroll_get_natural_scroll_enabled(struct libinput_device *d) { return d->natural; }
void libinput_device_led_update(struct libinput_device *d, enum libinput_led leds) {
    if (!d->there) { wrong("lights of a keyboard that is gone"); return; }
    if (d->caps & 1) ask((struct ask){ LED, d->id, leds }, NULL, 0, NULL);
}

// For machine.py's own use: a PNG's rows as they were before each was filtered.
int standin_unfilter(const uint8_t *from, uint8_t *to, int line, int rows, int step) {
    for (int y = 0; y < rows; y++, from += line + 1, to += line) {
        const uint8_t *up = y ? to - line : NULL;
        for (int x = 0; x < line; x++) {
            int a = x >= step ? to[x - step] : 0, b = up ? up[x] : 0, c = up && x >= step ? up[x - step] : 0, p = 0;
            if (from[0] == 1) p = a;
            if (from[0] == 2) p = b;
            if (from[0] == 3) p = (a + b) / 2;
            if (from[0] == 4) {
                int pa = abs(b - c), pb = abs(a - c), pc = abs(a + b - 2 * c);
                p = pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
            }
            to[x] = from[1 + x] + p;
        }
    }
    return 0;
}

// Asking an event for what it is not gives nothing, and libinput calls it a bug
// of the caller's.
static int is(void *p, const char *f, int from, int to) {
    struct libinput_event *e = p;
    if (e && (int)e->w.type >= from && (int)e->w.type <= to) return 1;
    wrong("%s of an event of type %d", f, e ? (int)e->w.type : -1);
    return 0;
}
#define E(p) ((struct libinput_event *)(p))
#define AS(kind, from, to) struct libinput_event_##kind *libinput_event_get_##kind##_event(struct libinput_event *e) { return is(e, "a " #kind " event", from, to) ? (void *)e : NULL; } \
    struct libinput_event *libinput_event_##kind##_get_base_event(struct libinput_event_##kind *e) { return E(e); }
AS(keyboard, 300, 300)
AS(pointer, 400, 406)
AS(touch, 500, 504)
AS(tablet_tool, 600, 603)
AS(tablet_pad, 700, 704)
AS(gesture, 800, 807)
AS(switch, 900, 900)
struct libinput_event_device_notify *libinput_event_get_device_notify_event(struct libinput_event *e) { return is(e, "a device event", 1, 2) ? (void *)e : NULL; }
struct libinput_event *libinput_event_device_notify_get_base_event(struct libinput_event_device_notify *e) { return E(e); }

#define GET(type, name, kind, from, to, value) type libinput_event_##name(struct libinput_event_##kind *p) { return is(p, #name, from, to) ? (value) : 0; }
#define V(n) E(p)->w.v[n]
#define I(n) E(p)->w.i[n]
GET(uint32_t, keyboard_get_key, keyboard, 300, 300, I(0))
GET(enum libinput_key_state, keyboard_get_key_state, keyboard, 300, 300, I(1))
GET(uint64_t, keyboard_get_time_usec, keyboard, 300, 300, E(p)->w.time)
GET(uint64_t, pointer_get_time_usec, pointer, 400, 406, E(p)->w.time)
GET(uint64_t, gesture_get_time_usec, gesture, 800, 807, E(p)->w.time)
GET(uint64_t, tablet_tool_get_time_usec, tablet_tool, 600, 603, E(p)->w.time)
GET(uint32_t, pointer_get_time, pointer, 400, 406, E(p)->w.time / 1000)
GET(double, pointer_get_dx, pointer, 400, 400, V(0))
GET(double, pointer_get_dy, pointer, 400, 400, V(1))
GET(double, pointer_get_dx_unaccelerated, pointer, 400, 400, V(2))
GET(double, pointer_get_dy_unaccelerated, pointer, 400, 400, V(3))
double libinput_event_pointer_get_absolute_x_transformed(struct libinput_event_pointer *p, uint32_t w) { return is(p, "absolute_x", 401, 401) ? V(0) * w : 0; }
double libinput_event_pointer_get_absolute_y_transformed(struct libinput_event_pointer *p, uint32_t h) { return is(p, "absolute_y", 401, 401) ? V(1) * h : 0; }
GET(uint32_t, pointer_get_button, pointer, 402, 402, I(0))
GET(enum libinput_button_state, pointer_get_button_state, pointer, 402, 402, I(1))
int libinput_event_pointer_has_axis(struct libinput_event_pointer *p, enum libinput_pointer_axis a) { return is(p, "has_axis", 403, 406) ? I(a) : 0; }
double libinput_event_pointer_get_scroll_value(struct libinput_event_pointer *p, enum libinput_pointer_axis a) {
    if (!is(p, "scroll_value", 404, 406)) return 0;
    if (!I(a)) { wrong("the scroll value of an axis the event does not have"); return 0; }
    return V(a);
}
double libinput_event_pointer_get_scroll_value_v120(struct libinput_event_pointer *p, enum libinput_pointer_axis a) {
    if (!is(p, "scroll_value_v120", 404, 404)) return 0;
    if (!I(a)) { wrong("the clicks of an axis the event does not have"); return 0; }
    return V(2 + a);
}
GET(int, gesture_get_finger_count, gesture, 800, 807, I(0))
GET(int, gesture_get_cancelled, gesture, 802, 807, E(p)->w.type == 802 || E(p)->w.type == 805 || E(p)->w.type == 807 ? I(1) : 0)
GET(double, gesture_get_dx, gesture, 801, 804, V(0))
GET(double, gesture_get_dy, gesture, 801, 804, V(1))
GET(double, gesture_get_scale, gesture, 803, 805, V(2))
GET(double, gesture_get_angle_delta, gesture, 804, 804, V(3))

GET(struct libinput_tablet_tool *, tablet_tool_get_tool, tablet_tool, 600, 603, E(p)->tool)
double libinput_event_tablet_tool_get_x_transformed(struct libinput_event_tablet_tool *p, uint32_t w) { return is(p, "tablet x", 600, 603) ? V(0) * w : 0; }
double libinput_event_tablet_tool_get_y_transformed(struct libinput_event_tablet_tool *p, uint32_t h) { return is(p, "tablet y", 600, 603) ? V(1) * h : 0; }
GET(double, tablet_tool_get_pressure, tablet_tool, 600, 603, V(2))
GET(double, tablet_tool_get_distance, tablet_tool, 600, 603, V(3))
GET(double, tablet_tool_get_tilt_x, tablet_tool, 600, 603, V(4))
GET(double, tablet_tool_get_tilt_y, tablet_tool, 600, 603, V(5))
GET(double, tablet_tool_get_rotation, tablet_tool, 600, 603, V(6))
GET(double, tablet_tool_get_slider_position, tablet_tool, 600, 603, V(7))
GET(double, tablet_tool_get_wheel_delta, tablet_tool, 600, 603, V(8))
GET(int, tablet_tool_get_wheel_delta_discrete, tablet_tool, 600, 603, V(9))
GET(int, tablet_tool_pressure_has_changed, tablet_tool, 600, 603, I(7) >> 2 & 1)
GET(int, tablet_tool_distance_has_changed, tablet_tool, 600, 603, I(7) >> 3 & 1)
GET(int, tablet_tool_tilt_x_has_changed, tablet_tool, 600, 603, I(7) >> 4 & 1)
GET(int, tablet_tool_tilt_y_has_changed, tablet_tool, 600, 603, I(7) >> 5 & 1)
GET(int, tablet_tool_rotation_has_changed, tablet_tool, 600, 603, I(7) >> 6 & 1)
GET(int, tablet_tool_slider_has_changed, tablet_tool, 600, 603, I(7) >> 7 & 1)
GET(int, tablet_tool_wheel_has_changed, tablet_tool, 600, 603, I(7) >> 8 & 1)
GET(enum libinput_tablet_tool_proximity_state, tablet_tool_get_proximity_state, tablet_tool, 600, 603, I(0))
GET(enum libinput_tablet_tool_tip_state, tablet_tool_get_tip_state, tablet_tool, 600, 603, I(1))
GET(uint32_t, tablet_tool_get_button, tablet_tool, 603, 603, I(2))
GET(enum libinput_button_state, tablet_tool_get_button_state, tablet_tool, 603, 603, I(3))
uint64_t libinput_tablet_tool_get_serial(struct libinput_tablet_tool *t) { return t->serial; }
uint64_t libinput_tablet_tool_get_tool_id(struct libinput_tablet_tool *t) { return t->id; }
enum libinput_tablet_tool_type libinput_tablet_tool_get_type(struct libinput_tablet_tool *t) { return t->type; }
int libinput_tablet_tool_has_pressure(struct libinput_tablet_tool *t) { return t->has >> 2 & 1; }
int libinput_tablet_tool_has_distance(struct libinput_tablet_tool *t) { return t->has >> 3 & 1; }
int libinput_tablet_tool_has_tilt(struct libinput_tablet_tool *t) { return t->has >> 4 & 1; }
int libinput_tablet_tool_has_rotation(struct libinput_tablet_tool *t) { return t->has >> 6 & 1; }
int libinput_tablet_tool_has_slider(struct libinput_tablet_tool *t) { return t->has >> 7 & 1; }
int libinput_tablet_tool_has_wheel(struct libinput_tablet_tool *t) { return t->has >> 8 & 1; }
struct libinput_tablet_tool *libinput_tablet_tool_ref(struct libinput_tablet_tool *t) { t->refs++; return t; }
struct libinput_tablet_tool *libinput_tablet_tool_unref(struct libinput_tablet_tool *t) { t->refs--; return NULL; }
