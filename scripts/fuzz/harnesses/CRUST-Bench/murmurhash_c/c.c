#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>

uint32_t murmurhash(const char *, uint32_t, uint32_t);

int main(void) {
  size_t cap = 4096, n = 0, r;
  unsigned char *buf = malloc(cap);
  if (!buf) return 1;
  while ((r = fread(buf + n, 1, cap - n, stdin)) > 0) {
    n += r;
    if (n == cap) {
      unsigned char *nb = realloc(buf, cap * 2);
      if (!nb) { free(buf); return 1; }
      buf = nb;
      cap *= 2;
    }
  }
  uint32_t seed = 0;
  size_t i;
  for (i = 0; i < 4 && i < n; i++) seed |= (uint32_t)buf[i] << (8 * i);
  size_t klen = n > 4 ? n - 4 : 0;
  char *key = malloc(klen + 1);
  if (!key) { free(buf); return 1; }
  if (klen) memcpy(key, buf + 4, klen);
  uint32_t h = murmurhash(key, (uint32_t)klen, seed);
  printf("%u\n", (unsigned)h);
  free(key);
  free(buf);
  return 0;
}
