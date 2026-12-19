#include <stdio.h>
#include <stdlib.h>

unsigned char add_u4(unsigned char a, unsigned char b);
unsigned char sub_u4(unsigned char a, unsigned char b);

int main(void) {
    size_t cap = 4096, n = 0, r;
    unsigned char *buf = malloc(cap);
    if (!buf) return 1;
    while ((r = fread(buf + n, 1, cap - n, stdin)) > 0) {
        n += r;
        if (n == cap) {
            unsigned char *t = realloc(buf, cap * 2);
            if (!t) { free(buf); return 1; }
            buf = t;
            cap *= 2;
        }
    }
    for (size_t i = 0; i + 3 <= n; i += 3) {
        unsigned char op = buf[i], a = buf[i + 1], b = buf[i + 2];
        unsigned v = (op & 1) ? (unsigned)sub_u4(a, b) : (unsigned)add_u4(a, b);
        printf("%u\n", v);
    }
    free(buf);
    return 0;
}
