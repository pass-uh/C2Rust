#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdlib.h>
#include <string.h>

static char saved[32];
static int have;
static char *(*real_getenv)(const char *);

__attribute__((constructor)) static void keep_init(void)
{
    real_getenv = dlsym(RTLD_NEXT, "getenv");
    const char *v = real_getenv ? real_getenv("RUST_BACKTRACE") : 0;
    if (v) { strncpy(saved, v, sizeof saved - 1); have = 1; }
}

char *getenv(const char *name)
{
    if (!real_getenv) real_getenv = dlsym(RTLD_NEXT, "getenv");
    char *r = real_getenv(name);
    if (!r && have && name && !strcmp(name, "RUST_BACKTRACE")) return saved;
    return r;
}
