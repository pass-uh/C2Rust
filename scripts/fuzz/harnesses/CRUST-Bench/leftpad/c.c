#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stddef.h>

size_t leftpad(const char *str, const char *padding, size_t min_len, char *dest, size_t dest_sz);

static unsigned char *in;
static size_t n, pos;

static unsigned rd(void) { return pos < n ? in[pos++] : 0; }

/* length of the longest valid UTF-8 prefix (same rule as Rust's str::from_utf8) */
static size_t utf8_prefix(const unsigned char *s, size_t len) {
    size_t i = 0;
    while (i < len) {
        unsigned c = s[i], lo = 0x80, hi = 0xBF;
        size_t k, j;
        if (c < 0x80) { i++; continue; }
        else if (c >= 0xC2 && c <= 0xDF) k = 1;
        else if (c >= 0xE0 && c <= 0xEF) { k = 2; if (c == 0xE0) lo = 0xA0; if (c == 0xED) hi = 0x9F; }
        else if (c >= 0xF0 && c <= 0xF4) { k = 3; if (c == 0xF0) lo = 0x90; if (c == 0xF4) hi = 0x8F; }
        else return i;
        if (i + k >= len) return i;
        if (s[i + 1] < lo || s[i + 1] > hi) return i;
        for (j = 2; j <= k; j++)
            if (s[i + j] < 0x80 || s[i + j] > 0xBF) return i;
        i += k + 1;
    }
    return i;
}

static char *rdstr(void) {
    size_t len = rd(), m = 0;
    const unsigned char *p;
    char *s;
    if (len > n - pos) len = n - pos;
    p = in + pos;
    pos += len;
    while (m < len && p[m]) m++;
    m = utf8_prefix(p, m);
    s = malloc(m + 1);
    memcpy(s, p, m);
    s[m] = 0;
    return s;
}

int main(void) {
    size_t cap = 4096, got, i, r, dest_sz;
    unsigned flags;
    unsigned long long min_len = 0;
    char *str, *pad, *dest;
    in = malloc(cap);
    while ((got = fread(in + n, 1, cap - n, stdin)) > 0) {
        n += got;
        if (n == cap) { cap *= 2; in = realloc(in, cap); }
    }
    flags = rd();
    for (i = 0; i < 4; i++) { unsigned long long b = rd(); min_len |= b << (8 * i); }
    dest_sz = rd();
    dest_sz |= (size_t)rd() << 8;
    str = rdstr();
    pad = rdstr();
    dest = calloc(dest_sz ? dest_sz : 1, 1);
    r = leftpad((flags & 1) ? NULL : str, (flags & 2) ? NULL : pad, (size_t)min_len,
                (flags & 4) ? NULL : dest, dest_sz);
    printf("%zu\n", r);
    if (!(flags & 4) && dest_sz) {
        size_t k = 0;
        while (k < dest_sz && dest[k]) printf("%02x", (unsigned char)dest[k++]);
        printf("\n");
    }
    fflush(stdout);
    free(dest); free(pad); free(str); free(in);
    return 0;
}
