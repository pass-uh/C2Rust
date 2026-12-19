#define _GNU_SOURCE
#include <dirent.h>
#include <dlfcn.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>
extern char **environ;

#define WORK "/tmp/fuzzwork"

static void rm_tree(const char *path) {
    struct stat st;
    if (lstat(path, &st) != 0) return;
    if (S_ISDIR(st.st_mode)) {
        DIR *d = opendir(path);
        struct dirent *e;
        char sub[4096];
        chmod(path, 0700);
        while (d && (e = readdir(d))) {
            if (!strcmp(e->d_name, ".") || !strcmp(e->d_name, "..")) continue;
            snprintf(sub, sizeof sub, "%s/%s", path, e->d_name);
            rm_tree(sub);
        }
        if (d) closedir(d);
        rmdir(path);
    } else {
        unlink(path);
    }
}

static void copy_tree(const char *from, const char *to) {
    struct stat st;
    if (lstat(from, &st) != 0) return;
    if (S_ISDIR(st.st_mode)) {
        DIR *d = opendir(from);
        struct dirent *e;
        char a[4096], b[4096];
        mkdir(to, 0755);
        while (d && (e = readdir(d))) {
            if (!strcmp(e->d_name, ".") || !strcmp(e->d_name, "..")) continue;
            snprintf(a, sizeof a, "%s/%s", from, e->d_name);
            snprintf(b, sizeof b, "%s/%s", to, e->d_name);
            copy_tree(a, b);
        }
        if (d) closedir(d);
    } else if (S_ISREG(st.st_mode)) {
        int in = open(from, O_RDONLY), out = open(to, O_WRONLY | O_CREAT | O_TRUNC, 0644);
        char buf[65536];
        ssize_t n;
        while (in >= 0 && out >= 0 && (n = read(in, buf, sizeof buf)) > 0) (void)!write(out, buf, n);
        if (in >= 0) close(in);
        if (out >= 0) close(out);
    }
}

typedef int (*main_t)(int, char **, char **);
static main_t real_main_fn;

static int fresh_main(int argc, char **argv, char **envp) {
    const char *tmpl = getenv("FRESH_DIR_TEMPLATE");

    const char *work = getenv("FRESH_DIR_WORK");
    if (!work || !*work) work = WORK;
    if (tmpl && *tmpl) {
        rm_tree(work);
        copy_tree(tmpl, work);
        mkdir(work, 0755);
        if (chdir(work) != 0) _exit(111);

        unsetenv("FRESH_DIR_TEMPLATE");
    }
    return real_main_fn(argc, argv, environ);
}

int __libc_start_main(main_t main, int argc, char **argv, void (*init)(void), void (*fini)(void),
                      void (*rtld_fini)(void), void *stack_end) {
    int (*real)(main_t, int, char **, void (*)(void), void (*)(void), void (*)(void), void *) =
        dlsym(RTLD_NEXT, "__libc_start_main");
    real_main_fn = main;
    return real(fresh_main, argc, argv, init, fini, rtld_fini, stack_end);
}
