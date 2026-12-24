// Lets a real card and GPU say no on demand: loaded before a compositor
// (LD_PRELOAD), it passes every call on but those that the table in the file
// $REFUSE names. vkms-screens.py writes the table while the compositor runs.
//   cc -shared -fPIC -O1 -o refuse.so vkms-refuse.c -ldl
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>

// Call `what` fails with `code`: `times` times, after `skip` that pass. With
// `plane` only a change that shows something there: any framebuffer, or with
// `from` one that was the `from`th made, or later.
struct rule { uint32_t what, code, skip, times, plane, from, seen, hit; };
static struct rule *table;
static uint32_t made[4096], n_made;
enum { RULES = 16, ADDFB2 = 0xb8, ATOMIC = 0xbc, GL = 1 };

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

static uint32_t no(uint32_t what, const void *arg) {
    struct rule *r = rules();
    for (int i = 0; i < RULES; i++, r++) {
        if (r->what != what || r->plane && !shows(arg, r)) continue;
        uint32_t nth = r->seen++;
        if (nth < r->skip || nth - r->skip >= r->times) continue;
        r->hit++;
        return r->code;
    }
    return 0;
}

int ioctl(int fd, unsigned long request, ...) {
    static int (*real)(int, unsigned long, ...);
    if (!real) real = dlvsym(RTLD_NEXT, "ioctl", "GLIBC_2.17");
    va_list l; va_start(l, request); void *arg = va_arg(l, void *); va_end(l);
    uint32_t what = (request >> 8 & 255) == 'd' ? request & 255 : 0, code = what > 1 ? no(what, arg) : 0;
    if (code) { errno = code; return -1; }
    int r = real(fd, request, arg);
    if (!r && what == ADDFB2 && n_made < 4096) made[n_made++] = *(uint32_t *)arg;
    return r;
}

static uint32_t (*gl_error)(void);
static uint32_t my_error(void) { uint32_t code = no(GL, 0); return code ? code : gl_error(); }

void *dlsym(void *lib, const char *name) {
    static void *(*real)(void *, const char *);
    if (!real) real = dlvsym(RTLD_NEXT, "dlsym", "GLIBC_2.17");
    void *f = real(lib, name);
    if (f && !strcmp(name, "glGetError")) { gl_error = f; return my_error; }
    return f;
}
