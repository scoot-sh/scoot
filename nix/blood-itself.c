// Loaded into the Blood compiler where it is started through the loader
// (./blood.nix). It asks which file it is, to read itself and find the standard
// library beside it, and the kernel would name the loader.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <fcntl.h>
#include <string.h>
#include <sys/types.h>

ssize_t readlinkat(int folder, const char *path, char *buffer, size_t size) {
  static ssize_t (*next)(int, const char *, char *, size_t);
  if (strcmp(path, "/proc/self/exe") == 0) {
    size_t length = strlen(BLOOD);
    if (length > size)
      length = size;
    memcpy(buffer, BLOOD, length);
    return length;
  }
  if (!next)
    next = dlsym(RTLD_NEXT, "readlinkat");
  return next(folder, path, buffer, size);
}

ssize_t readlink(const char *path, char *buffer, size_t size) {
  return readlinkat(AT_FDCWD, path, buffer, size);
}
