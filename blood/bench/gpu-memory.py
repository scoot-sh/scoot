#!/usr/bin/env python3
"""What a compositor's memory is when a GPU draws: the driver's or ours.
    gpu-memory.py SCOOT [MORE_SCOOTS]
    TTY=1 gpu-memory.py ...       on vkms, with what vkms-room.sh needs
Headless, two windows, PSS in MB by what is mapped. The control is a program of
a page of C that does nothing but draw one triangle with the same driver. Needs
cc; run it under no-card.sh or where a GPU's driver is found."""
import importlib.util, os, re, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
spec = importlib.util.spec_from_file_location('talk', HERE + '/compositor-talk.py'); talk = importlib.util.module_from_spec(spec); spec.loader.exec_module(talk)
C = r'''
#include <dlfcn.h>
#include <stdio.h>
#include <stdint.h>
#include <unistd.h>
#define F(name) ((uint64_t (*)())dlsym(l, name))
int main(void) {
    void *l = dlopen("libEGL.so.1", 2), *g = dlopen("libGLESv2.so.2", 2);
    void *(*display)(int, void *, void *) = dlsym(l, "eglGetPlatformDisplay"), *(*context)(void *, void *, void *, int *) = dlsym(l, "eglCreateContext");
    int (*begin)(void *, void *, void *) = dlsym(l, "eglInitialize"), (*current)(void *, void *, void *, void *) = dlsym(l, "eglMakeCurrent"), (*api)(int) = dlsym(l, "eglBindAPI");
    void *d = display(0x31dd, 0, 0); begin(d, 0, 0); api(0x30a0);
    int want[] = { 0x3098, 3, 0x3038 }; void *c = context(d, 0, 0, want);
    if (!c) return 1;
    if (!current(d, 0, 0, c)) return 2;
    if (!g) return 3;
    l = g;
    const char *v = "#version 300 es\nvoid main() { gl_Position = vec4(gl_VertexID & 1, gl_VertexID >> 1, 0, 1); }", *f = "#version 300 es\nprecision highp float; out vec4 o; void main() { o = vec4(1); }";
    int p = F("glCreateProgram")(), a = F("glCreateShader")(0x8b31), b = F("glCreateShader")(0x8b30);
    F("glShaderSource")(a, 1, &v, 0); F("glShaderSource")(b, 1, &f, 0); F("glCompileShader")(a); F("glCompileShader")(b);
    F("glAttachShader")(p, a); F("glAttachShader")(p, b); F("glLinkProgram")(p); F("glUseProgram")(p);
    uint32_t t, o; F("glGenTextures")(1, &t); F("glBindTexture")(0xde1, t); F("glTexImage2D")(0xde1, 0, 0x8058, 1280, 800, 0, 0x1908, 0x1401, (void *)0);
    F("glGenFramebuffers")(1, &o); F("glBindFramebuffer")(0x8d40, o); F("glFramebufferTexture2D")(0x8d40, 0x8ce0, 0xde1, t, 0);
    F("glViewport")(0, 0, 1280, 800); F("glDrawArrays")(5, 0, 4); F("glFinish")();
    puts("up"); fflush(stdout); pause();
}
'''


def look(pid):
    """PSS by kind, in kB."""
    got, kind = {}, ''
    for l in open(f'/proc/{pid}/smaps'):
        head = re.match(r'[0-9a-f]+-[0-9a-f]+ (\S+) \S+ \S+ \S+ *(.*)', l)
        if head:
            path = head[2]; kind = 'the driver\'s files' if re.search(r'LLVM|gallium|mesa|EGL|GLES|glapi|libdrm|stdc|libz|zstd|xml|ffi|elf|libX|xcb|gbm|sensors|udev|expat|spirv|SPIRV|ncurses|tinfo|libedit|bsd|lzma', path) else 'its own program' if 'scoot' in path or 'control' in path else 'shared buffers' if '/dev' in path or 'memfd' in path or 'dmabuf' in path else 'other files' if path.startswith('/') else 'memory taken'
        elif l.startswith('Pss:'): got[kind] = got.get(kind, 0) + int(l.split()[1])
    return got


def row(name, got): print(f"{name:28} {sum(got.values()) / 1024:6.1f} | " + ', '.join(f'{k} {v / 1024:.1f}' for k, v in sorted(got.items(), key=lambda x: -x[1]) if v > 50), flush=True)


def stage(scoot, how):
    if not os.environ.get('TTY'): w = talk.World(scoot, '[animation]\nenabled = false\n', ['--renderer', how]); w.scoot = scoot; return w
    spec = importlib.util.spec_from_file_location('screens', HERE + '/vkms-screens.py'); v = importlib.util.module_from_spec(spec); spec.loader.exec_module(v); return v.Screen(scoot, '--renderer', how)


with tempfile.TemporaryDirectory() as t:
    open(t + '/c.c', 'w').write(C); subprocess.run(['cc', '-std=gnu11', '-w', '-O1', '-o', t + '/control', t + '/c.c', '-ldl'], check=True)
    p = subprocess.Popen([t + '/control'], stdout=subprocess.PIPE, text=True)
    try: assert p.stdout.readline() == 'up\n', f'no GL here: {p.wait(5)}'; row('one triangle, no more', look(p.pid))
    finally: p.kill(); p.wait()
for scoot in sys.argv[1:]:
    for how in ('cpu', 'gpu'):
        w = stage(scoot, how); pid = getattr(w, 'pid', 0) or w.proc.pid
        try:
            c = w.client('a'); a = c.window('a'); b = c.window('b', 0xff806040)
            for i in range(20): a.attach(c.buffer(600, 700, 0xff000000 | i * 70001), 0, 0); a.damage_buffer(0, 0, 999, 999); a.commit(); w.still(5)
            row(f'{os.path.basename(scoot)}, {how}', look(pid)); w.pixels(); row('  after a screenshot', look(pid)); talk.time.sleep(3.5); a.attach(c.buffer(600, 700, 0xff112233), 0, 0); a.damage_buffer(0, 0, 999, 999); a.commit(); w.still(); row('  a while later', look(pid))
        finally: w.end()
