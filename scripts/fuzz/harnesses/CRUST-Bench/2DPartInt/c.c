#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <stddef.h>

typedef struct Particle Particle;
struct Particle { double x_coordinate; double y_coordinate; double radius; Particle *next; int idx; };
typedef struct { double mass; double kn; double ks; } ParticleProperties;
typedef struct { double x_component; double y_component; } Vector;
typedef struct { size_t p1_idx; size_t p2_idx; double overlap; } Contact;

void compute_forces(const double dt, const size_t particles_size, const size_t contacts_size, const Particle *particles, const ParticleProperties *properties, const Contact *contacts, const Vector *velocities, double *normal_forces, double *tangent_forces, Vector *forces);
void compute_acceleration(const size_t particle_index, const ParticleProperties *particles_properties, const Vector *forces, Vector *accelerations);
void compute_velocity(const double dt, const size_t particle_index, const Vector *accelerations, Vector *velocities);
void displace_particle(const size_t particle_index, const Vector *displacements, Particle *particles);

static unsigned char *buf;
static size_t len, pos;
static size_t rd8(void) { return pos < len ? buf[pos++] : 0; }
static double rdf(void) {
  uint64_t b = 0;
  for (int i = 0; i < 8; i++) b |= (uint64_t)rd8() << (8 * i);
  double d; memcpy(&d, &b, 8); return d;
}
static void pr(double d) { uint64_t b; memcpy(&b, &d, 8); printf("%016llx\n", (unsigned long long)b); }

int main(void) {
  size_t cap = 4096, r;
  buf = malloc(cap);
  while ((r = fread(buf + len, 1, cap - len, stdin)) > 0) {
    len += r;
    if (len == cap) { cap *= 2; buf = realloc(buf, cap); }
  }
  size_t op = rd8() % 4;
  double dt = rdf();
  size_t n = rd8(), k = rd8(), L = n;
  size_t a[256], b[256]; double ov[256];
  for (size_t i = 0; i < k; i++) {
    a[i] = rd8(); b[i] = a[i]; ov[i] = 0.0;
    if (op == 3) { b[i] = rd8(); ov[i] = rdf(); }
    if (a[i] >= L) L = a[i] + 1;
    if (b[i] >= L) L = b[i] + 1;
  }
  static const size_t W[4] = {3, 4, 4, 8};
  size_t w = W[op];
  double *rec = calloc(L * w + 1, sizeof(double));
  for (size_t i = 0; i < L * w; i++) rec[i] = rdf();
  Particle *P = calloc(L + 1, sizeof *P);
  Vector *V1 = calloc(L + 1, sizeof *V1), *V2 = calloc(L + 1, sizeof *V2), *F = calloc(L + 1, sizeof *F);
  ParticleProperties *PP = calloc(L + 1, sizeof *PP);
  double *NF = calloc(L * L + 1, sizeof(double)), *TF = calloc(L * L + 1, sizeof(double));
  Contact *C = calloc(k + 1, sizeof *C);
  for (size_t i = 0; i < L; i++) {
    double *q = rec + i * w;
    P[i].idx = (int)i; P[i].next = NULL;
    if (op == 0) { V1[i].x_component = q[0]; V1[i].y_component = q[1]; PP[i].mass = q[2]; }
    else if (op == 1) { V1[i].x_component = q[0]; V1[i].y_component = q[1]; V2[i].x_component = q[2]; V2[i].y_component = q[3]; }
    else if (op == 2) { P[i].x_coordinate = q[0]; P[i].y_coordinate = q[1]; V1[i].x_component = q[2]; V1[i].y_component = q[3]; }
    else {
      P[i].x_coordinate = q[0]; P[i].y_coordinate = q[1]; P[i].radius = q[2];
      V1[i].x_component = q[3]; V1[i].y_component = q[4];
      PP[i].mass = q[5]; PP[i].kn = q[6]; PP[i].ks = q[7];
    }
  }
  if (op == 3) {
    for (size_t i = 0; i < L * L; i++) NF[i] = rdf();
    for (size_t i = 0; i < L * L; i++) TF[i] = rdf();
    for (size_t i = 0; i < k; i++) { C[i].p1_idx = a[i]; C[i].p2_idx = b[i]; C[i].overlap = ov[i]; }
    compute_forces(dt, L, k, P, PP, C, V1, NF, TF, F);
    for (size_t i = 0; i < L; i++) { pr(F[i].x_component); pr(F[i].y_component); }
    for (size_t i = 0; i < L * L; i++) pr(NF[i]);
    for (size_t i = 0; i < L * L; i++) pr(TF[i]);
  } else {
    for (size_t j = 0; j < k; j++) {
      if (op == 0) compute_acceleration(a[j], PP, V1, V2);
      else if (op == 1) compute_velocity(dt, a[j], V1, V2);
      else displace_particle(a[j], V1, P);
    }
    for (size_t i = 0; i < L; i++) {
      if (op == 2) { pr(P[i].x_coordinate); pr(P[i].y_coordinate); }
      else { pr(V2[i].x_component); pr(V2[i].y_component); }
    }
  }
  free(buf); free(rec); free(P); free(V1); free(V2); free(F); free(PP); free(NF); free(TF); free(C);
  return 0;
}
