// LD_PRELOAD shim for the nested Host's sway (scripts/nested-host/check.sh).
//
// The nested sway reads input through libinput and libseat's noop backend, which open()s each
// /dev/input/event* itself. This shim lets it open only the input devices that the nested Sunshine
// made, and grabs each of them (EVIOCGRAB), so their key presses reach the nested sway alone and never
// the person's own desktop session, which sees the same kernel devices. Every other input device
// (the person's keyboard and mouse, and the devices of the person's own Sunshine) fails to open with
// EACCES, so the nested sway never reads or changes them.
//
// NESTED_HOST_GRAB_SKIP: colon-separated event nodes (/dev/input/eventN) that existed before the
// nested Sunshine started; they are refused even when their name matches.
// NESTED_HOST_GRAB_NAME: the name prefix of the nested Sunshine's devices (default "libvirtualhid").
//
// Build: cc -shared -fPIC -O2 -o grab-only.so grab-only.c -ldl
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <linux/input.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <unistd.h>

static int is_event_node(const char *path) {
    return path && strncmp(path, "/dev/input/event", 16) == 0;
}

static int skipped(const char *path) {
    const char *list = getenv("NESTED_HOST_GRAB_SKIP");
    size_t n = strlen(path);
    while (list && *list) {
        const char *end = strchr(list, ':');
        size_t len = end ? (size_t)(end - list) : strlen(list);
        if (len == n && strncmp(list, path, n) == 0) return 1;
        list = end ? end + 1 : NULL;
    }
    return 0;
}

// The descriptors of the grabbed devices, for read() below.
#define MAX_FDS 4096
static volatile char grabbed[MAX_FDS];

// Keep fd only when it is one of the nested Sunshine's devices, grabbed; else close it and fail.
static int filter(const char *path, int fd) {
    if (fd < 0 || !is_event_node(path)) return fd;
    const char *want = getenv("NESTED_HOST_GRAB_NAME");
    if (!want || !*want) want = "libvirtualhid";
    char name[256] = {0};
    int ok = !skipped(path) && ioctl(fd, EVIOCGNAME(sizeof(name) - 1), name) >= 0 &&
             strncmp(name, want, strlen(want)) == 0 && ioctl(fd, EVIOCGRAB, (void *)1) == 0;
    if (ok) {
        fprintf(stderr, "grab-only: grabbed %s (%s)\n", path, name);
        if (fd < MAX_FDS) grabbed[fd] = 1;
        return fd;
    }
    close(fd);
    errno = EACCES;
    return -1;
}

static mode_t mode_arg(int flags, va_list ap) {
    // O_TMPFILE holds the O_DIRECTORY bit, so it is tested whole.
    return ((flags & O_CREAT) || (flags & O_TMPFILE) == O_TMPFILE) ? (mode_t)va_arg(ap, int) : 0;
}

#define WRAP_OPEN(fn)                                                         \
    int fn(const char *path, int flags, ...) {                               \
        static int (*real)(const char *, int, ...);                           \
        if (!real) real = dlsym(RTLD_NEXT, #fn);                              \
        va_list ap;                                                           \
        va_start(ap, flags);                                                  \
        mode_t mode = mode_arg(flags, ap);                                    \
        va_end(ap);                                                           \
        return filter(path, real(path, flags, mode));                         \
    }

#define WRAP_OPENAT(fn)                                                       \
    int fn(int dirfd, const char *path, int flags, ...) {                    \
        static int (*real)(int, const char *, int, ...);                      \
        if (!real) real = dlsym(RTLD_NEXT, #fn);                              \
        va_list ap;                                                           \
        va_start(ap, flags);                                                  \
        mode_t mode = mode_arg(flags, ap);                                    \
        va_end(ap);                                                           \
        return filter(path, real(dirfd, path, flags, mode));                  \
    }

WRAP_OPEN(open)
WRAP_OPEN(open64)
WRAP_OPENAT(openat)
WRAP_OPENAT(openat64)

// The _FORTIFY_SOURCE entry points.
#define WRAP_OPEN2(fn)                                                        \
    int fn(const char *path, int flags) {                                    \
        static int (*real)(const char *, int);                                \
        if (!real) real = dlsym(RTLD_NEXT, #fn);                              \
        return filter(path, real(path, flags));                               \
    }

WRAP_OPEN2(__open_2)
WRAP_OPEN2(__open64_2)

// Says when the kernel dropped events of a grabbed device (T118): its evdev buffer filled up before sway
// read it, so the key presses in it are gone (SYN_DROPPED). The events themselves go to sway unchanged.
ssize_t read(int fd, void *buf, size_t count) {
    static ssize_t (*real)(int, void *, size_t);
    if (!real) real = dlsym(RTLD_NEXT, "read");
    ssize_t n = real(fd, buf, count);
    if (n > 0 && fd >= 0 && fd < MAX_FDS && grabbed[fd]) {
        const struct input_event *ev = buf;
        for (ssize_t i = 0; i < n / (ssize_t)sizeof(*ev); i++) {
            if (ev[i].type == EV_SYN && ev[i].code == SYN_DROPPED)
                fprintf(stderr, "grab-only: SYN_DROPPED on fd %d: the kernel dropped input events\n", fd);
        }
    }
    return n;
}

// A closed descriptor's number is used again for other files, which read() must not take for a device.
int close(int fd) {
    static int (*real)(int);
    if (!real) real = dlsym(RTLD_NEXT, "close");
    if (fd >= 0 && fd < MAX_FDS) grabbed[fd] = 0;
    return real(fd);
}
