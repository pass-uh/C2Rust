#include <stdio.h>
#include <stdlib.h>

#ifndef MORTON_H_
#define MORTON_H_
struct Morton {
    unsigned lo;
    unsigned hi;
};
struct Morton unmorton(unsigned long long);
unsigned long long morton(unsigned, unsigned);
#endif

static unsigned rd32(const unsigned char *p) {
    return (unsigned)p[0] | ((unsigned)p[1] << 8) | ((unsigned)p[2] << 16) | ((unsigned)p[3] << 24);
}

static unsigned long long rd64(const unsigned char *p) {
    return (unsigned long long)rd32(p) | ((unsigned long long)rd32(p + 4) << 32);
}

int main(void) {
    unsigned char *b = NULL;
    size_t n = 0, cap = 0, r;
    for (;;) {
        if (n == cap) {
            size_t nc = cap ? cap * 2 : 4096;
            unsigned char *t = (unsigned char *)realloc(b, nc);
            if (!t) { free(b); return 1; }
            b = t;
            cap = nc;
        }
        r = fread(b + n, 1, cap - n, stdin);
        if (r == 0) break;
        n += r;
    }
    size_t p = 0;
    while (p < n) {
        unsigned char op = b[p++];
        if (n - p < 8) break;
        if (!(op & 1)) {
            unsigned hi = rd32(b + p), lo = rd32(b + p + 4);
            p += 8;
            unsigned long long z = morton(hi, lo);
            printf("%llu\n", z);
        } else {
            unsigned long long z = rd64(b + p);
            p += 8;
            struct Morton m = unmorton(z);
            printf("%u\n%u\n", m.lo, m.hi);
        }
    }
    free(b);
    return 0;
}
