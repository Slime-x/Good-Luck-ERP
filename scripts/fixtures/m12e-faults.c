/* Linux-only I/O fault injection for the isolated M12e native runner. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <unistd.h>

static const char *root(void) {
    const char *path = getenv("GLF_M12E_FAULT_ROOT");
    return path && strncmp(path, "/tmp/glf-m02-native.", sizeof("/tmp/glf-m02-native.") - 1) == 0 ? path : NULL;
}

static int mode(const char *expected) {
    const char *path = root();
    if (!path) return 0;
    char name[4096], marker[64] = {0};
    if (snprintf(name, sizeof(name), "%s/fault-mode", path) >= (int)sizeof(name)) return 0;
    int file = open(name, O_RDONLY | O_CLOEXEC);
    if (file < 0) return 0;
    ssize_t count = read(file, marker, sizeof(marker) - 1);
    close(file);
    if (count <= 0) return 0;
    marker[strcspn(marker, "\n")] = 0;
    return strcmp(marker, expected) == 0;
}

static void hit(const char *label) {
    char name[4096];
    if (snprintf(name, sizeof(name), "%s/fault-hits", root()) >= (int)sizeof(name)) return;
    int file = open(name, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0600);
    if (file >= 0) {
        const ssize_t ignored = write(file, label, strlen(label));
        (void)ignored;
        close(file);
    }
}

static int descriptor_path(int fd, char *path, size_t size) {
    char link[64];
    snprintf(link, sizeof(link), "/proc/self/fd/%d", fd);
    ssize_t count = readlink(link, path, size - 1);
    if (count <= 0) return 0;
    path[count] = 0;
    return 1;
}

static int scoped_path(const char *path, const char *suffix) {
    const char *prefix = root();
    if (!prefix) return 0;
    size_t n = strlen(prefix);
    return strncmp(path, prefix, n) == 0 && strncmp(path + n, suffix, strlen(suffix)) == 0;
}

int fsync(int fd) {
    char path[4096];
    if (root() && descriptor_path(fd, path, sizeof(path))) {
        if (scoped_path(path, "/selected-export/.tmp")) {
            if (mode("export-crash")) {
                hit("export-crash\n");
                kill(getpid(), SIGKILL);
            }
            if (mode("export-full")) {
                hit("export-full\n");
                errno = ENOSPC;
                return -1;
            }
        }
        if (scoped_path(path, "/external-fault/") &&
            strstr(path, "/database.sqlite3") != NULL && mode("external-full")) {
            hit("external-full\n");
            errno = ENOSPC;
            return -1;
        }
    }
    int (*real_fsync)(int) = dlsym(RTLD_NEXT, "fsync");
    return real_fsync(fd);
}

static void interrupt_restore(int fd) {
    if (!root()) return;
    char path[4096];
    if (descriptor_path(fd, path, sizeof(path)) &&
        scoped_path(path, "/m12a/data/com.goodluckfootwear.erp/database/erp.sqlite3-wal") &&
        mode("restore-crash")) {
        static atomic_uint prior_writes;
        if (atomic_fetch_add(&prior_writes, 1) < 3) {
            hit("restore-wal-write\n");
            return;
        }
        hit("restore-crash\n");
        kill(getpid(), SIGKILL);
    }
}

ssize_t pwrite(int fd, const void *bytes, size_t length, off_t offset) {
    interrupt_restore(fd);
    ssize_t (*real_pwrite)(int, const void *, size_t, off_t) = dlsym(RTLD_NEXT, "pwrite");
    return real_pwrite(fd, bytes, length, offset);
}

ssize_t pwrite64(int fd, const void *bytes, size_t length, off64_t offset) {
    interrupt_restore(fd);
    ssize_t (*real_pwrite64)(int, const void *, size_t, off64_t) = dlsym(RTLD_NEXT, "pwrite64");
    return real_pwrite64(fd, bytes, length, offset);
}
