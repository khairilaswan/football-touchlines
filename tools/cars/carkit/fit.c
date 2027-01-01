// Fewer triangles for the same picture: an edge goes when neither the shape, nor the way it faces, nor the light on it
// would change enough to be seen. Points never move. Borders between surfaces stay whole on both sides.
// Built by fit.py with: cc -O3 -march=native -fopenmp -shared -fPIC
#include <math.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#define WIDE 10                      // place 3, facing 3, light 4
#define CELLS (WIDE * (WIDE + 1) / 2 + WIDE + 2)
typedef struct { double a[CELLS]; } Sum;   // the upper half of a matrix, a vector, a number, and the weight
typedef struct { float cost; int from, to, stamp; } Item;
typedef struct { int *at; int n, cap; } List;

static void push(List *l, int v) {
  if (l->n == l->cap) { l->cap = l->cap ? l->cap * 2 : 8; l->at = realloc(l->at, l->cap * sizeof(int)); }
  l->at[l->n++] = v;
}
static Item *heap; static long size, room;
static void rise(Item it) {
  if (size == room) { room = room ? room * 2 : 4096; heap = realloc(heap, room * sizeof(Item)); }
  long i = size++;
  while (i) { long p = (i - 1) / 2; if (heap[p].cost <= it.cost) break; heap[i] = heap[p]; i = p; }
  heap[i] = it;
}
static Item sink(void) {
  Item top = heap[0], last = heap[--size]; long i = 0;
  for (;;) { long c = 2*i + 1; if (c >= size) break; if (c + 1 < size && heap[c+1].cost < heap[c].cost) c++;
    if (heap[c].cost >= last.cost) break; heap[i] = heap[c]; i = c; }
  if (size) heap[i] = last;
  return top;
}
/** Distance to the flat through a triangle, in all ten numbers at once. */
static void flat(Sum *q, const double *p, const double *r, const double *s, double w) {
  double e[WIDE], f[WIDE], l = 0, d = 0;
  for (int i = 0; i < WIDE; i++) { e[i] = r[i] - p[i]; l += e[i]*e[i]; }
  if (l < 1e-20) return;
  l = 1 / sqrt(l); for (int i = 0; i < WIDE; i++) { e[i] *= l; f[i] = s[i] - p[i]; d += f[i]*e[i]; }
  l = 0; for (int i = 0; i < WIDE; i++) { f[i] -= d*e[i]; l += f[i]*f[i]; }
  if (l < 1e-20) return;
  l = 1 / sqrt(l); double pe = 0, pf = 0, pp = 0;
  for (int i = 0; i < WIDE; i++) { f[i] *= l; pe += p[i]*e[i]; pf += p[i]*f[i]; pp += p[i]*p[i]; }
  int k = 0;
  for (int i = 0; i < WIDE; i++) for (int j = i; j < WIDE; j++) q->a[k++] += w * ((i == j) - e[i]*e[j] - f[i]*f[j]);
  for (int i = 0; i < WIDE; i++) q->a[k++] += w * (pe*e[i] + pf*f[i] - p[i]);
  q->a[k++] += w * (pp - pe*pe - pf*pf);
  q->a[k] += w;
}
/** A plane that stands on a border. */
static void fence(Sum *q, const double *n, double d, double w) {
  int k = 0;
  for (int i = 0; i < WIDE; i++) for (int j = i; j < WIDE; j++) { if (i < 3 && j < 3) q->a[k] += w * n[i]*n[j]; k++; }
  for (int i = 0; i < WIDE; i++) { if (i < 3) q->a[k] += w * n[i]*d; k++; }
  q->a[k] += w * d*d;
}
static double cost(const Sum *p, const Sum *r, const double *v) {
  double s = 0; int k = 0;
  for (int i = 0; i < WIDE; i++) for (int j = i; j < WIDE; j++, k++) s += (i == j ? 1 : 2) * (p->a[k] + r->a[k]) * v[i]*v[j];
  for (int i = 0; i < WIDE; i++, k++) s += 2 * (p->a[k] + r->a[k]) * v[i];
  s += p->a[k] + r->a[k]; k++;
  double w = p->a[k] + r->a[k];
  return w > 0 ? (s > 0 ? s / w : 0) : 0;
}
static void normal(const double *a, const double *b, const double *c, double *n) {
  double u[3], v[3];
  for (int i = 0; i < 3; i++) { u[i] = b[i] - a[i]; v[i] = c[i] - a[i]; }
  n[0] = u[1]*v[2] - u[2]*v[1]; n[1] = u[2]*v[0] - u[0]*v[2]; n[2] = u[0]*v[1] - u[1]*v[0];
}
#define P(v) (x + WIDE*(long)(v))

/** `x` holds ten numbers for each point, scaled so that an error of `most` in any of them is as bad. `name` is the surface of
 * each triangle, `reach` its longest edge in metres. Returns how many triangles are left at the front of `tri` and `name`. */
int slim(int nv, const double *x, int nt, int32_t *tri, int32_t *name, double most, const double *reach) {
  Sum *q = calloc(nv, sizeof *q); List *of = calloc(nv, sizeof *of);
  int *stamp = calloc(nv, sizeof(int)); char *dead = calloc(nt, 1), *edge = calloc(nv, 1);
  for (int t = 0; t < nt; t++) for (int k = 0; k < 3; k++) push(&of[tri[3*t+k]], t);
  for (int t = 0; t < nt; t++) {
    double n[3]; normal(P(tri[3*t]), P(tri[3*t+1]), P(tri[3*t+2]), n);
    double l = sqrt(n[0]*n[0] + n[1]*n[1] + n[2]*n[2]); if (l < 1e-16) continue;
    Sum s; memset(&s, 0, sizeof s); flat(&s, P(tri[3*t]), P(tri[3*t+1]), P(tri[3*t+2]), l);
    for (int k = 0; k < 3; k++) for (int i = 0; i < CELLS; i++) q[tri[3*t+k]].a[i] += s.a[i];
    for (int i = 0; i < 3; i++) n[i] /= l;
    for (int k = 0; k < 3; k++) {
      int u = tri[3*t+k], v = tri[3*t+(k+1)%3], shared = 0;
      for (int i = 0; i < of[u].n; i++) { int o = of[u].at[i]; if (o != t && name[o] == name[t] && (tri[3*o] == v || tri[3*o+1] == v || tri[3*o+2] == v)) shared = 1; }
      if (shared) continue;
      double e[3], m[3]; for (int i = 0; i < 3; i++) e[i] = P(v)[i] - P(u)[i];
      m[0] = e[1]*n[2] - e[2]*n[1]; m[1] = e[2]*n[0] - e[0]*n[2]; m[2] = e[0]*n[1] - e[1]*n[0];
      double s_ = sqrt(m[0]*m[0] + m[1]*m[1] + m[2]*m[2]); if (s_ < 1e-16) continue;
      for (int i = 0; i < 3; i++) m[i] /= s_;
      double d = -(m[0]*P(u)[0] + m[1]*P(u)[1] + m[2]*P(u)[2]), w = 6 * (e[0]*e[0] + e[1]*e[1] + e[2]*e[2]);
      fence(&q[u], m, d, w); fence(&q[v], m, d, w);
      edge[u] = edge[v] = 1;
    }
  }
  double limit = most * most; size = 0;
#define OFFER(u, v) do { if (!(edge[u] && !edge[v])) { \
    double c_ = cost(&q[u], &q[v], P(v)); \
    if (c_ < limit) { double l_ = 0; for (int i_ = 0; i_ < 3; i_++) l_ += (P(u)[i_]-P(v)[i_])*(P(u)[i_]-P(v)[i_]); \
      rise((Item){(float)(c_ + 1e-7*l_), u, v, stamp[u] + stamp[v]}); } } } while (0)
  for (int t = 0; t < nt; t++) for (int k = 0; k < 3; k++) { int u = tri[3*t+k], v = tri[3*t+(k+1)%3]; OFFER(u, v); OFFER(v, u); }
  while (size) {
    Item it = sink(); int u = it.from, v = it.to;
    if (!of[u].n || !of[v].n || it.stamp != stamp[u] + stamp[v]) continue;
    int common = 0, kind[4], ok = 1;
    for (int i = 0; i < of[u].n; i++) { int t = of[u].at[i]; if (dead[t]) continue;
      if (tri[3*t] == v || tri[3*t+1] == v || tri[3*t+2] == v) { if (common < 4) kind[common] = name[t]; common++; } }
    if (!common || common > 2) continue;
    if (edge[u]) {
      // Only along the border: the edge itself has to be one, and the surfaces around u have to be those beside it
      if (common == 2 && kind[0] == kind[1]) continue;
      for (int i = 0; i < of[u].n && ok; i++) { int t = of[u].at[i]; if (!dead[t] && name[t] != kind[0] && (common < 2 || name[t] != kind[1])) ok = 0; }
      // No third border may end here
      int ends = 0;
      for (int i = 0; i < of[u].n && ok; i++) { int t = of[u].at[i]; if (dead[t]) continue;
        for (int k = 0; k < 3; k++) { int w = tri[3*t+k]; if (w == u || !edge[w]) continue; int same = 0, other = 0;
          for (int j = 0; j < of[u].n; j++) { int s = of[u].at[j]; if (dead[s]) continue; if (tri[3*s] == w || tri[3*s+1] == w || tri[3*s+2] == w) { if (name[s] == name[t]) same++; else other++; } }
          if (same == 1) ends += other ? 1 : 2; } }
      if (!ok || ends > 4) continue;
    }
    int seen[96], ns = 0;
    for (int i = 0; i < of[u].n; i++) { int t = of[u].at[i]; if (dead[t]) continue;
      for (int k = 0; k < 3; k++) { int w = tri[3*t+k]; if (w == u || w == v) continue; int had = 0;
        for (int j = 0; j < ns; j++) had |= seen[j] == w;
        if (had) continue;
        for (int j = 0; j < of[v].n; j++) { int s = of[v].at[j]; if (!dead[s] && (tri[3*s] == w || tri[3*s+1] == w || tri[3*s+2] == w)) { if (ns < 96) seen[ns++] = w; break; } } } }
    if (ns != common) continue;
    for (int i = 0; i < of[u].n && ok; i++) { int t = of[u].at[i]; if (dead[t]) continue;
      if (tri[3*t] == v || tri[3*t+1] == v || tri[3*t+2] == v) continue;
      const double *c[3]; double before[3], after[3], mean[3] = {0, 0, 0}, longest = 0, was = 0;
      for (int k = 0; k < 3; k++) c[k] = P(tri[3*t+k] == u ? v : tri[3*t+k]);
      for (int k = 0; k < 3; k++) { const double *a = c[k], *b = c[(k+1)%3], *g = P(tri[3*t+k]), *h = P(tri[3*t+(k+1)%3]); double d = 0, o = 0;
        for (int j = 0; j < 3; j++) { d += (a[j]-b[j])*(a[j]-b[j]); o += (g[j]-h[j])*(g[j]-h[j]); mean[j] += a[3+j]; }
        if (d > longest) longest = d; if (o > was) was = o; }
      normal(P(tri[3*t]), P(tri[3*t+1]), P(tri[3*t+2]), before); normal(c[0], c[1], c[2], after);
      double la = sqrt(after[0]*after[0] + after[1]*after[1] + after[2]*after[2]), lm = sqrt(mean[0]*mean[0] + mean[1]*mean[1] + mean[2]*mean[2]);
      double lb = sqrt(before[0]*before[0] + before[1]*before[1] + before[2]*before[2]), far = reach[name[t]];
      if (longest > far*far && longest > was) ok = 0;
      // No long slivers: light smears along them
      if (la < (longest > 0.0036 ? 0.16 : 0.025) * longest && la * was < 1.02 * lb * longest) ok = 0;
      if (after[0]*mean[0] + after[1]*mean[1] + after[2]*mean[2] < 0.80 * la * lm) ok = 0;
      if (after[0]*before[0] + after[1]*before[1] + after[2]*before[2] < 0.5 * la * lb && lb > 1e-12) ok = 0;
    }
    if (!ok) continue;
    for (int i = 0; i < of[u].n; i++) { int t = of[u].at[i]; if (dead[t]) continue;
      if (tri[3*t] == v || tri[3*t+1] == v || tri[3*t+2] == v) { dead[t] = 1; continue; }
      for (int k = 0; k < 3; k++) if (tri[3*t+k] == u) tri[3*t+k] = v;
      push(&of[v], t); }
    of[u].n = 0;
    int n = 0; for (int i = 0; i < of[v].n; i++) if (!dead[of[v].at[i]]) of[v].at[n++] = of[v].at[i]; of[v].n = n;
    for (int i = 0; i < CELLS; i++) q[v].a[i] += q[u].a[i];
    stamp[v]++;
    for (int i = 0; i < n; i++) { int t = of[v].at[i]; for (int k = 0; k < 3; k++) { int w = tri[3*t+k]; if (w != v) { OFFER(w, v); OFFER(v, w); } } }
  }
  int kept = 0;
  for (int t = 0; t < nt; t++) if (!dead[t]) { memmove(tri + 3*kept, tri + 3*t, 3*sizeof(int32_t)); name[kept++] = name[t]; }
  for (int v = 0; v < nv; v++) free(of[v].at);
  free(of); free(q); free(stamp); free(dead); free(edge); free(heap); heap = NULL; size = room = 0;
  return kept;
}

/** Distance in a plane from n points to a closed outline of m corners, below zero inside. */
void outline(int n, const double *at, int m, const double *ring, double *out) {
#pragma omp parallel for schedule(static)
  for (int i = 0; i < n; i++) {
    double x = at[2*i], y = at[2*i+1], best = 1e30; int in = 0;
    for (int k = 0, j = m - 1; k < m; j = k++) {
      double ax = ring[2*j], ay = ring[2*j+1], bx = ring[2*k], by = ring[2*k+1], ex = bx - ax, ey = by - ay, wx = x - ax, wy = y - ay;
      double t = (wx*ex + wy*ey) / fmax(ex*ex + ey*ey, 1e-18); t = t < 0 ? 0 : t > 1 ? 1 : t;
      double dx = wx - ex*t, dy = wy - ey*t, d = dx*dx + dy*dy; if (d < best) best = d;
      if ((ay > y) != (by > y) && x < ex * (y - ay) / ey + ax) in = !in;
    }
    out[i] = in ? -sqrt(best) : sqrt(best);
  }
}
