#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>

#ifndef GEOFENCE_H
typedef struct point { double x; double y; } point;
bool is_point_in_polygon(point *p_ptr, const point *vertices, size_t number_of_vertices);
bool is_position_in_geofence(point *p_ptr, const point *vertices, size_t number_of_vertices);
#endif

static double rd_f64(const unsigned char *buf, size_t n, size_t *pos) {
    unsigned char b[8] = {0};
    size_t avail = (*pos < n) ? n - *pos : 0;
    size_t take = avail < 8 ? avail : 8;
    if (take) memcpy(b, buf + *pos, take);
    *pos += take;
    double d;
    memcpy(&d, b, 8);
    return d;
}

int main(void) {
    size_t cap = 4096, n = 0, r;
    unsigned char *buf = malloc(cap);
    if (!buf) return 1;
    while ((r = fread(buf + n, 1, cap - n, stdin)) > 0) {
        n += r;
        if (n == cap) {
            unsigned char *nb = realloc(buf, cap * 2);
            if (!nb) { free(buf); return 1; }
            buf = nb; cap *= 2;
        }
    }
    size_t pos = 0;
    unsigned mode = 0;
    if (n > 0) { mode = buf[0]; pos = 1; }
    point p;
    p.x = rd_f64(buf, n, &pos);
    p.y = rd_f64(buf, n, &pos);
    size_t nv = (n - pos) / 16;
    point *verts = malloc(nv * sizeof(point) + sizeof(point));
    if (!verts) { free(buf); return 1; }
    for (size_t i = 0; i < nv; i++) {
        verts[i].x = rd_f64(buf, n, &pos);
        verts[i].y = rd_f64(buf, n, &pos);
    }
    bool res;
    if (mode & 1) res = is_position_in_geofence(&p, verts, nv);
    else res = is_point_in_polygon(&p, verts, nv);
    printf("%d\n", res ? 1 : 0);
    fflush(stdout);
    free(verts);
    free(buf);
    return 0;
}
