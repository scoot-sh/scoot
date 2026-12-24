// Lets a real card and GPU say no on demand: loaded before a compositor
// (LD_PRELOAD), it passes every call on but those that the table in the file
// $REFUSE names. vkms-screens.py writes the table while the compositor runs.
// It also stops the program at a call, before or after it, so that something can
// happen just there (vkms-storm.py), and hands the card a fence that stays open.
// TRACE=1 writes every call to stderr. CTM=1 gives every controller a color
// matrix, and CTM=only takes its gamma table away as well, as on Apple's; what
// the matrix is set to goes to stderr.
//   cc -shared -fPIC -O1 -o refuse.so vkms-refuse.c -ldl -lpthread
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <signal.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

// Call `what` fails with `code`: `times` times, after `skip` that pass. With
// `plane` only a change that shows something there: any framebuffer, or with
// `from` one that was the `from`th made, or later.
struct rule { uint32_t what, code, skip, times, plane, from, seen, hit; };
static struct rule *table;
static uint32_t made[4096], n_made;
enum { RULES = 16, ADDFB2 = 0xb8, ATOMIC = 0xbc, GL = 1 };
// In place of an error: stop before the call, stop after it, or wait for a fence
// that ends when the last word of the table's page is set.
enum { BEFORE = 1000, AFTER = 1001, OPEN = 1002, OVER = 1023 };

static struct rule *rules(void) {
    if (table) return table;
    const char *path = getenv("REFUSE");
    int fd = path ? open(path, O_RDWR | O_CLOEXEC) : -1;
    void *at = fd < 0 ? MAP_FAILED : mmap(0, 4096, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    static struct rule none[RULES];
    return table = at == MAP_FAILED ? none : at;
}

struct atomic { uint32_t flags, objects; uint64_t object, counts, props, values, reserved, data; };

static int shows(const struct atomic *a, const struct rule *r) {
    const uint32_t *object = (void *)a->object, *counts = (void *)a->counts, *props = (void *)a->props;
    const uint64_t *values = (void *)a->values;
    static uint32_t fb_id; // The first property set on a plane is its framebuffer.
    for (uint32_t i = 0, k = 0; i < a->objects; k += counts[i++]) {
        if (object[i] != r->plane || !counts[i]) continue;
        fb_id = props[k];
        for (uint32_t j = k; j < k + counts[i]; j++) {
            if (props[j] != fb_id || !values[j]) continue;
            if (!r->from) return 1;
            for (uint32_t m = r->from - 1; m < n_made && m < 4096; m++) if (made[m] == values[j]) return 1;
        }
    }
    return 0;
}

static uint32_t no(uint32_t what, const void *arg, uint32_t *also) {
    struct rule *r = rules();
    for (int i = 0; i < RULES; i++, r++) {
        if (r->what != what || r->plane && !shows(arg, r)) continue;
        uint32_t nth = r->seen++;
        if (nth < r->skip || nth - r->skip >= r->times) continue;
        r->hit++;
        if (r->code < BEFORE || r->code > OPEN) return r->code; // GL has its own numbers.
        *also |= 1u << (r->code - BEFORE);
    }
    return 0;
}

// As Apple's driver does with $APPLE: no change that shows less than 32 by 32
// of a plane above the first, whose number that is.
static int too_little(const struct atomic *a, uint32_t first) {
    const uint32_t *object = (void *)a->object, *counts = (void *)a->counts;
    const uint64_t *values = (void *)a->values;
    for (uint32_t i = 0, k = 0; i < a->objects; k += counts[i++]) {
        if (object[i] == first || counts[i] < 10 || counts[i] > 11 || !values[k]) continue;
        int64_t x = values[k + 6], y = values[k + 7], r = x + (int64_t)values[k + 8], b = y + (int64_t)values[k + 9];
        if ((r > 1024 ? 1024 : r) - (x < 0 ? 0 : x) < 32 || (b > 768 ? 768 : b) - (y < 0 ? 0 : y) < 32) return 1;
    }
    return 0;
}

static int (*real)(int, unsigned long, ...);

// And its planes above the first read nothing that has no alpha.
static void no_solid(void *arg) {
    static uint32_t first;
    struct { uint32_t id, length; uint64_t data; } *b = arg;
    uint32_t *w = (void *)b->data;
    if (!w || b->length < 32 || w[0] != 1 || w[3] != 24 || w[2] > 64) return; // No IN_FORMATS.
    if (!first) first = b->id;
    for (uint32_t i = 0; b->id != first && i < w[2]; i++) if (w[6 + i] == 0x34325258) w[6 + i] = 0;
}

struct open { int card; uint32_t fence; };

static void *close_it(void *arg) {
    struct open *o = arg;
    while (!((volatile uint32_t *)table)[OVER]) usleep(500);
    uint32_t done[2] = { o->fence, 0 };
    real(o->card, 0x40086442, done); // vgem's fence is signaled.
    close(o->card);
    free(o);
    return 0;
}

// A fence that nothing has passed yet, from vgem at $ALSO; -1 without it.
static int open_fence(void) {
    struct open *o = calloc(1, sizeof *o);
    o->card = open(getenv("ALSO") ? getenv("ALSO") : "", O_RDWR | O_CLOEXEC);
    uint32_t dumb[8] = { 1, 1, 32 };
    if (o->card < 0 || real(o->card, 0xc02064b2, dumb)) return -1;
    uint32_t attach[4] = { dumb[4], 1 }, share[3] = { dumb[4], O_CLOEXEC }, file[2] = { 3 };
    if (real(o->card, 0xc0106441, attach) || real(o->card, 0xc00c642d, share) || real(share[2], 0xc0086202, file)) return -1;
    close(share[2]);
    o->fence = attach[2];
    pthread_t t;
    pthread_create(&t, 0, close_it, o);
    pthread_detach(t);
    return file[1];
}

// Puts `fence` where the change has one of its own: a plane with a fence has
// one property more than others, the last.
static void hold(struct atomic *a, int fence) {
    const uint32_t *counts = (void *)a->counts;
    uint64_t *values = (void *)a->values;
    for (uint32_t i = 0, k = 0; i < a->objects; k += counts[i++]) if (counts[i] == 11) { values[k + 10] = fence; return; }
}

enum { MATRIX = 0x7c7c7c, GET_CONTROLLER = 0xa1, SET_GAMMA = 0xa5, GET_PROPERTY = 0xaa, GET_PROPERTIES = 0xb9, NEW_BLOB = 0xbd, OLD_BLOB = 0xbe };
struct properties { uint64_t ids, values; uint32_t n, object, type; };
struct property { uint64_t values, more; uint32_t id, flags; char name[32]; uint32_t n_values, n_more; };
struct blob { uint64_t data; uint32_t length, id; };
static struct { uint32_t id; uint64_t m[9]; } blobs[64];

// Takes the matrix out of a change, which the card would not know, and tells it.
static void unmix(struct atomic *a) {
    uint32_t *counts = (void *)a->counts, *props = (void *)a->props, n = 0;
    uint64_t *values = (void *)a->values;
    for (uint32_t i = 0; i < a->objects; i++) n += counts[i];
    for (uint32_t i = 0, k = 0; i < a->objects; k += counts[i++]) for (uint32_t j = k; j < k + counts[i]; j++) {
        if (props[j] != MATRIX) continue;
        const uint64_t *m = 0;
        for (int b = 0; b < 64; b++) if (values[j] && blobs[b].id == values[j]) m = blobs[b].m;
        if (m) dprintf(2, "  matrix %llx %llx %llx, beside it %d\n", (long long)m[0], (long long)m[4], (long long)m[8], !!(m[1] | m[2] | m[3] | m[5] | m[6] | m[7]));
        else dprintf(2, "  matrix %s\n", values[j] ? "of nobody" : "none");
        int kept = 0;
        for (int b = 0; b < 64; b++) kept += blobs[b].id != 0;
        dprintf(2, "  matrices kept: %d\n", kept);
        memmove(props + j, props + j + 1, (n - j - 1) * 4); memmove(values + j, values + j + 1, (n - j - 1) * 8);
        counts[i]--; n--; j--;
    }
}

static uint32_t controllers[32];
static int is_controller(uint32_t id) { for (int i = 0; i < 32; i++) if (id && controllers[i] == id) return 1; return 0; }

static int mixed(int fd, unsigned long request, uint32_t what, void *arg) {
    const char *how = getenv("CTM");
    int only = !strcmp(how, "only");
    if (what == GET_PROPERTY && ((struct property *)arg)->id == MATRIX) {
        struct property *p = arg;
        p->flags = 16; p->n_values = p->n_more = 0; memset(p->name, 0, 32); strcpy(p->name, "CTM");
        return 0;
    }
    if (what == SET_GAMMA && only) { errno = EINVAL; return -1; }
    uint32_t room = what == GET_PROPERTIES ? ((struct properties *)arg)->n : 0;
    if (what == ATOMIC) unmix(arg);
    int r = real(fd, request, arg);
    if (r) return r;
    struct properties *p = arg;
    if (what == GET_CONTROLLER) {
        uint32_t *c = arg;
        for (int i = 0; i < 32 && !is_controller(c[3]); i++) if (!controllers[i]) controllers[i] = c[3];
        if (only) c[7] = 0;
    }
    if (what == SET_GAMMA) dprintf(2, "  table\n");
    if (what == GET_PROPERTIES && is_controller(p->object)) {
        if (room > p->n) { ((uint32_t *)p->ids)[p->n] = MATRIX; ((uint64_t *)p->values)[p->n] = 0; }
        p->n++;
    }
    struct blob *b = arg;
    static int next;
    if (what == NEW_BLOB && b->length == 72) { blobs[next % 64].id = b->id; memcpy(blobs[next++ % 64].m, (void *)b->data, 72); }
    for (int i = 0; i < 64; i++) if (what == OLD_BLOB && blobs[i].id == *(uint32_t *)arg) blobs[i].id = 0;
    return 0;
}

int ioctl(int fd, unsigned long request, ...) {
    if (!real) real = dlvsym(RTLD_NEXT, "ioctl", "GLIBC_2.17");
    va_list l; va_start(l, request); void *arg = va_arg(l, void *); va_end(l);
    uint32_t what = (request >> 8 & 255) == 'd' ? request & 255 : 0, also = 0, code = what > 1 ? no(what, arg, &also) : 0;
    if (!code && what == ATOMIC && getenv("APPLE") && too_little(arg, atoi(getenv("APPLE")))) { dprintf(2, "  too little of a plane\n"); code = EINVAL; }
    if (code) { errno = code; return -1; }
    int fence = also >> (OPEN - BEFORE) & 1 ? open_fence() : -1;
    if (fence >= 0) hold(arg, fence);
    if (also & 1) raise(SIGSTOP);
    int r = what && getenv("CTM") ? mixed(fd, request, what, arg) : real(fd, request, arg), e = errno;
    if (!r && what == 0xac && getenv("APPLE")) no_solid(arg);
    if (fence >= 0) close(fence);
    if (also >> (AFTER - BEFORE) & 1) raise(SIGSTOP);
    errno = e;
    if (what && getenv("TRACE")) dprintf(2, "  %x on %d: %d\n", what, fd, r ? e : 0);
    if (!r && what == ADDFB2 && n_made < 4096) made[n_made++] = *(uint32_t *)arg;
    return r;
}

// With $COUNT, at the end: how often pixels were copied to the GPU, how many
// bytes, and how often that was after a drawing not sent off yet, which makes a
// real driver end that one first; for each change of the screen.
static struct { uint64_t calls, bytes, breaks, draws, changes; int drew; } count;
static void told(void);
static void (*gl_part)(uint32_t, int, int, int, int, int, uint32_t, uint32_t, const void *);
static void my_part(uint32_t a, int b, int c, int d, int w, int h, uint32_t e, uint32_t f, const void *p) {
    if (++count.calls % 40 == 0) told();
    count.bytes += (uint64_t)w * h * 4; count.breaks += count.drew; count.drew = 0;
    gl_part(a, b, c, d, w, h, e, f, p);
}
static void (*gl_draw)(uint32_t, int, int), (*gl_draws)(uint32_t, int, int, int), (*gl_flush)(void);
static void my_draw(uint32_t a, int b, int c) { count.draws++; count.drew = 1; gl_draw(a, b, c); }
static void my_draws(uint32_t a, int b, int c, int d) { count.draws++; count.drew = 1; gl_draws(a, b, c, d); }
static void my_flush(void) { count.drew = 0; count.changes++; gl_flush(); if (count.changes % 40 == 0) told(); }
static void *counted(const char *name, void *f) {
    if (!f || !getenv("COUNT")) return f;
    if (!strcmp(name, "glTexSubImage2D")) { gl_part = f; return my_part; }
    if (!strcmp(name, "glDrawArrays")) { gl_draw = f; return my_draw; }
    if (!strcmp(name, "glDrawArraysInstanced")) { gl_draws = f; return my_draws; }
    if (!strcmp(name, "glFlush")) { gl_flush = f; return my_flush; }
    return f;
}
static void *(*egl_address)(const char *);
static void *my_address(const char *name) { return counted(name, egl_address(name)); }
// Now and then, as not every program ends in order.
__attribute__((destructor)) static void told(void) {
    if (!getenv("COUNT") || !count.calls) return;
    dprintf(2, "  count: %llu flushes, %llu copies, %llu bytes, %llu after a drawing, %llu drawings\n", (unsigned long long)count.changes, (unsigned long long)count.calls, (unsigned long long)count.bytes, (unsigned long long)count.breaks, (unsigned long long)count.draws);
}

static uint32_t (*gl_error)(void);
static uint32_t my_error(void) {
    uint32_t also = 0, code = no(GL, 0, &also);
    if (also) raise(SIGSTOP);
    return code ? code : gl_error();
}

void *dlsym(void *lib, const char *name) {
    static void *(*real)(void *, const char *);
    if (!real) real = dlvsym(RTLD_NEXT, "dlsym", "GLIBC_2.17");
    void *f = counted(name, real(lib, name));
    if (f && getenv("COUNT") && !strcmp(name, "eglGetProcAddress")) { egl_address = f; return my_address; }
    if (f && !strcmp(name, "glGetError")) { gl_error = f; return my_error; }
    return f;
}
