/* Loaded into the server with LD_PRELOAD. Counts what each thread asks of the disk, and makes the
 * disk faster or slower than it is:
 *   TRIAL_SYNC_US=<n>  every sync takes n microseconds instead of what the disk takes; without it the
 *                      real one runs
 * trial_disk() gives the calling thread's own numbers to the plugin. */
#define _GNU_SOURCE
#include <dirent.h>
#include <dlfcn.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdlib.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

struct numbers { uint64_t syncs, sync_ns, opens, writes, renames, removes, other_ns, all_syncs; };
static __thread struct numbers mine;
static long sync_us = -2;
/* Of all threads. */
static uint64_t syncs_of_all;

void trial_disk(struct numbers *out) { *out = mine; out->all_syncs = __atomic_load_n(&syncs_of_all, __ATOMIC_RELAXED); }

static uint64_t now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint64_t)t.tv_sec * 1000000000u + (uint64_t)t.tv_nsec;
}

#define REAL(name) static __typeof__(name) *real; if (!real) real = (__typeof__(name) *)dlsym(RTLD_NEXT, #name)
#define TIMED(field, call) \
    uint64_t start = now(); \
    __typeof__(call) result = call; \
    mine.other_ns += now() - start; mine.field++; \
    return result

static int synced(int fd, int (*real)(int)) {
    if (sync_us == -2) {
        const char *given = getenv("TRIAL_SYNC_US");
        sync_us = given ? atol(given) : -1;
    }
    uint64_t start = now();
    int result = 0;
    if (sync_us < 0) {
        result = real(fd);
    } else {
        struct timespec t = {sync_us / 1000000, sync_us % 1000000 * 1000};
        nanosleep(&t, NULL);
    }
    mine.sync_ns += now() - start;
    mine.syncs++;
    __atomic_fetch_add(&syncs_of_all, 1, __ATOMIC_RELAXED);
    return result;
}
int fsync(int fd) { REAL(fsync); return synced(fd, real); }
int fdatasync(int fd) { REAL(fdatasync); return synced(fd, real); }

int open64(const char *path, int flags, ...) {
    REAL(open64);
    va_list more; va_start(more, flags);
    mode_t mode = flags & (O_CREAT | O_TMPFILE) ? va_arg(more, mode_t) : 0;
    va_end(more);
    TIMED(opens, real(path, flags, mode));
}
int open(const char *path, int flags, ...) {
    REAL(open);
    va_list more; va_start(more, flags);
    mode_t mode = flags & (O_CREAT | O_TMPFILE) ? va_arg(more, mode_t) : 0;
    va_end(more);
    TIMED(opens, real(path, flags, mode));
}
DIR *opendir(const char *path) { REAL(opendir); TIMED(opens, real(path)); }
ssize_t write(int fd, const void *from, size_t n) { REAL(write); TIMED(writes, real(fd, from, n)); }
ssize_t pwrite64(int fd, const void *from, size_t n, off64_t at) { REAL(pwrite64); TIMED(writes, real(fd, from, n, at)); }
int rename(const char *from, const char *to) { REAL(rename); TIMED(renames, real(from, to)); }
int unlink(const char *path) { REAL(unlink); TIMED(removes, real(path)); }
int unlinkat(int dir, const char *path, int flags) { REAL(unlinkat); TIMED(removes, real(dir, path, flags)); }
int mkdir(const char *path, mode_t mode) { REAL(mkdir); TIMED(removes, real(path, mode)); }
