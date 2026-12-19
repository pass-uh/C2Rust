#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>

uint64_t extract(const uint8_t *frame, const uint16_t startbit, const uint8_t len, uint8_t signedness, uint8_t endianness);
void insert(uint8_t *frame, uint16_t startbit, uint8_t len, uint64_t can_value, uint8_t endianness);
void encode_uint64_t(uint8_t *frame, uint64_t phy_value, uint16_t startbit, uint8_t len, uint8_t endianness, double factor, double offset);
void encode_int64_t(uint8_t *frame, int64_t phy_value, uint16_t startbit, uint8_t len, uint8_t endianness, double factor, double offset);
void encode_double(uint8_t *frame, double phy_value, uint16_t startbit, uint8_t len, uint8_t endianness, double factor, double offset);
void encode_float(uint8_t *frame, float phy_value, uint16_t startbit, uint8_t len, uint8_t endianness, double factor, double offset);
uint64_t decode_uint64_t(uint8_t *frame, uint16_t startbit, uint8_t len, uint8_t endianness, double factor, double offset);
int64_t decode_int64_t(uint8_t *frame, uint16_t startbit, uint8_t len, uint8_t endianness, double factor, double offset);
double decode_double(uint8_t *frame, uint16_t startbit, uint8_t len, uint8_t endianness, double factor, double offset);
float decode_float(uint8_t *frame, uint16_t startbit, uint8_t len, uint8_t endianness, double factor, double offset);

#define FRAME_SIZE 8224
#define REC 30

static uint8_t frame[FRAME_SIZE];
static uint8_t *d;
static size_t n, p, dump_len;

static uint64_t rd(size_t k)
{
    uint64_t v = 0;
    size_t i;
    if (n - p < k) return 0;
    for (i = 0; i < k; i++) v |= (uint64_t)d[p + i] << (8 * i);
    p += k;
    return v;
}

static void dump(void)
{
    size_t i;
    for (i = 0; i < dump_len; i++) printf("%02x", frame[i]);
    printf("\n");
}

int main(void)
{
    size_t cap = 4096, r, k;
    setvbuf(stdout, NULL, _IOLBF, 0);
    d = malloc(cap);
    if (!d) return 1;
    while ((r = fread(d + n, 1, cap - n, stdin)) > 0) {
        n += r;
        if (n == cap) {
            uint8_t *t = realloc(d, cap * 2);
            if (!t) { free(d); return 1; }
            d = t;
            cap *= 2;
        }
    }
    k = (size_t)rd(2);
    if (k > n - p) k = n - p;
    if (k > FRAME_SIZE) k = FRAME_SIZE;
    memcpy(frame, d + p, k);
    p += k;
    dump_len = (size_t)rd(2);
    if (dump_len > FRAME_SIZE) dump_len = FRAME_SIZE;
    while (n - p >= REC) {
        uint8_t op = (uint8_t)rd(1);
        uint16_t sb = (uint16_t)rd(2);
        uint8_t len = (uint8_t)rd(1);
        uint8_t sg = (uint8_t)rd(1);
        uint8_t en = (uint8_t)rd(1);
        uint64_t v = rd(8);
        uint64_t fab = rd(8);
        uint64_t ofb = rd(8);
        uint32_t fb = (uint32_t)v;
        double fa, of, dv;
        float fv;
        int64_t sv;
        memcpy(&fa, &fab, 8);
        memcpy(&of, &ofb, 8);
        memcpy(&dv, &v, 8);
        memcpy(&fv, &fb, 4);
        memcpy(&sv, &v, 8);
        switch (op % 10) {
        case 0: printf("%llu\n", (unsigned long long)extract(frame, sb, len, sg, en)); break;
        case 1: insert(frame, sb, len, v, en); dump(); break;
        case 2: encode_uint64_t(frame, v, sb, len, en, fa, of); dump(); break;
        case 3: encode_int64_t(frame, sv, sb, len, en, fa, of); dump(); break;
        case 4: encode_double(frame, dv, sb, len, en, fa, of); dump(); break;
        case 5: encode_float(frame, fv, sb, len, en, fa, of); dump(); break;
        case 6: printf("%llu\n", (unsigned long long)decode_uint64_t(frame, sb, len, en, fa, of)); break;
        case 7: printf("%lld\n", (long long)decode_int64_t(frame, sb, len, en, fa, of)); break;
        case 8: {
            double x = decode_double(frame, sb, len, en, fa, of);
            uint64_t b;
            memcpy(&b, &x, 8);
            printf("%016llx\n", (unsigned long long)b);
            break;
        }
        default: {
            float x = decode_float(frame, sb, len, en, fa, of);
            uint32_t b;
            memcpy(&b, &x, 4);
            printf("%08x\n", (unsigned)b);
            break;
        }
        }
    }
    free(d);
    return 0;
}
