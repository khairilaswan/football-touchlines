// The slow parts of the kit: thinning out triangles and following rays.
// Built by kernel.py with: cc -O3 -march=native -fopenmp -shared -fPIC
#include <math.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

// ---------------------------------------------------------------- thinning
// Edges collapse onto one of their ends, the flattest first. Points never move, so each keeps its exact
// place on the surface and the exact direction it faces.

typedef struct { double a[10]; } Quadric;
typedef struct { float cost; int from, to; int stamp; } Item;
typedef struct { int *at; int n, cap; } List;

static void plane(Quadric *q, double a, double b, double c, double d, double w) {
  double v[10] = {a*a, a*b, a*c, a*d, b*b, b*c, b*d, c*c, c*d, d*d};
  for (int i = 0; i < 10; i++) q->a[i] += w * v[i];
}
static double error(const Quadric *p, const Quadric *r, const double *v) {
  double q[10], x = v[0], y = v[1], z = v[2];
  for (int i = 0; i < 10; i++) q[i] = p->a[i] + r->a[i];
  return q[0]*x*x + 2*q[1]*x*y + 2*q[2]*x*z + 2*q[3]*x + q[4]*y*y + 2*q[5]*y*z + 2*q[6]*y + q[7]*z*z + 2*q[8]*z + q[9];
}
static void push(List *l, int v) {
  if (l->n == l->cap) { l->cap = l->cap ? l->cap * 2 : 8; l->at = realloc(l->at, l->cap * sizeof(int)); }
  l->at[l->n++] = v;
}
static Item *heap; static int size, room;
static void rise(Item it) {
  if (size == room) { room = room ? room * 2 : 1024; heap = realloc(heap, room * sizeof(Item)); }
  int i = size++;
  while (i) { int p = (i - 1) / 2; if (heap[p].cost <= it.cost) break; heap[i] = heap[p]; i = p; }
  heap[i] = it;
}
static Item sink(void) {
  Item top = heap[0], last = heap[--size]; int i = 0;
  for (;;) { int c = 2*i + 1; if (c >= size) break; if (c + 1 < size && heap[c+1].cost < heap[c].cost) c++;
    if (heap[c].cost >= last.cost) break; heap[i] = heap[c]; i = c; }
  if (size) heap[i] = last;
  return top;
}
static void cross(const double *a, const double *b, const double *c, double *n) {
  double u[3], v[3];
  for (int i = 0; i < 3; i++) { u[i] = b[i] - a[i]; v[i] = c[i] - a[i]; }
  n[0] = u[1]*v[2] - u[2]*v[1]; n[1] = u[2]*v[0] - u[0]*v[2]; n[2] = u[0]*v[1] - u[1]*v[0];
}

// Which of these triangles lies over point x, and how well x sits in it: the smallest of its three shares. Returns how
// far, squared, the direction that the triangle shows there is from the one that x has.
static double away(const double *p, const double *nor, int x, const int (*some)[3], int count, int *which) {
  double best = -1e30, share[3] = {1, 0, 0}; const double *o = p + 3*x; *which = 0;
  for (int i = 0; i < count; i++) {
    const double *a = p + 3*some[i][0], *b = p + 3*some[i][1], *c = p + 3*some[i][2]; double n[3], m[3], s[3];
    cross(a, b, c, n); double all = n[0]*n[0] + n[1]*n[1] + n[2]*n[2]; if (all < 1e-24) continue;
    cross(b, c, o, m); s[0] = (m[0]*n[0] + m[1]*n[1] + m[2]*n[2]) / all;
    cross(c, a, o, m); s[1] = (m[0]*n[0] + m[1]*n[1] + m[2]*n[2]) / all; s[2] = 1 - s[0] - s[1];
    double low = s[0] < s[1] ? s[0] : s[1]; if (s[2] < low) low = s[2];
    if (low > best) { best = low; *which = i; memcpy(share, s, sizeof share); }
  }
  double n[3] = {0, 0, 0}, sum = 0;
  for (int k = 0; k < 3; k++) { if (share[k] < 0) share[k] = 0; sum += share[k]; }
  for (int k = 0; k < 3; k++) for (int j = 0; j < 3; j++) n[j] += share[k] / sum * nor[3*some[*which][k]+j];
  double l = sqrt(n[0]*n[0] + n[1]*n[1] + n[2]*n[2]), d = 0;
  for (int j = 0; j < 3; j++) { double e = n[j] / l - nor[3*x+j]; d += e * e; }
  return d;
}

// `most` is the error in metres, `reach` the longest edge, `bend` the cosine that two ends may differ by. With `turn`,
// each point that was there at the start still sees the triangle over it face its own way, within that many radians.
int thin(int nv, const double *p, const double *nor, int nt, int32_t *tri, double most, double reach, double bend, double turn) {
  List *under = turn > 0 ? calloc(nt, sizeof *under) : NULL; List held = {0}, home = {0};
  Quadric *q = calloc(nv, sizeof *q);
  List *of = calloc(nv, sizeof *of);
  int *stamp = calloc(nv, sizeof(int)); char *dead = calloc(nt, 1), *edge = calloc(nv, 1);
  for (int t = 0; t < nt; t++) for (int k = 0; k < 3; k++) push(&of[tri[3*t+k]], t);
  for (int t = 0; t < nt; t++) {
    double n[3]; const double *a = p + 3*tri[3*t], *b = p + 3*tri[3*t+1], *c = p + 3*tri[3*t+2];
    cross(a, b, c, n); double l = sqrt(n[0]*n[0] + n[1]*n[1] + n[2]*n[2]);
    if (l < 1e-16) continue;
    for (int i = 0; i < 3; i++) n[i] /= l;
    for (int k = 0; k < 3; k++) plane(&q[tri[3*t+k]], n[0], n[1], n[2], -(n[0]*a[0] + n[1]*a[1] + n[2]*a[2]), 1);
    for (int k = 0; k < 3; k++) {
      int u = tri[3*t+k], v = tri[3*t+(k+1)%3], shared = 0;
      for (int i = 0; i < of[u].n; i++) { int o = of[u].at[i]; if (o != t && (tri[3*o] == v || tri[3*o+1] == v || tri[3*o+2] == v)) shared = 1; }
      if (shared) continue;
      // An open edge: planes that stand on it keep its line
      double e[3], m[3]; for (int i = 0; i < 3; i++) e[i] = p[3*v+i] - p[3*u+i];
      m[0] = e[1]*n[2] - e[2]*n[1]; m[1] = e[2]*n[0] - e[0]*n[2]; m[2] = e[0]*n[1] - e[1]*n[0];
      double s = sqrt(m[0]*m[0] + m[1]*m[1] + m[2]*m[2]); if (s < 1e-16) continue;
      for (int i = 0; i < 3; i++) m[i] /= s;
      double d = -(m[0]*p[3*u] + m[1]*p[3*u+1] + m[2]*p[3*u+2]);
      plane(&q[u], m[0], m[1], m[2], d, 12); plane(&q[v], m[0], m[1], m[2], d, 12);
      edge[u]++; edge[v]++;
    }
  }
  double limit = most * most; size = 0;
#define OFFER(u, v) do { \
    const double *a_ = p + 3*(u), *b_ = p + 3*(v); \
    double l_ = (a_[0]-b_[0])*(a_[0]-b_[0]) + (a_[1]-b_[1])*(a_[1]-b_[1]) + (a_[2]-b_[2])*(a_[2]-b_[2]); \
    double f_ = nor[3*(u)]*nor[3*(v)] + nor[3*(u)+1]*nor[3*(v)+1] + nor[3*(u)+2]*nor[3*(v)+2]; \
    double c_ = error(&q[u], &q[v], b_); \
    if (l_ < reach*reach && f_ > bend && c_ < limit) rise((Item){(float)(c_ + 1e-9*l_ + 1e-9*(1-f_)), u, v, stamp[u] + stamp[v]}); } while (0)
  for (int t = 0; t < nt; t++) for (int k = 0; k < 3; k++) { int u = tri[3*t+k], v = tri[3*t+(k+1)%3]; OFFER(u, v); OFFER(v, u); }
  while (size) {
    Item it = sink(); int u = it.from, v = it.to;
    if (!of[u].n || !of[v].n || it.stamp != stamp[u] + stamp[v]) continue;
    // Both ends, and the triangles between them
    int common = 0, open = 0; char ok = 1;
    for (int i = 0; i < of[u].n && ok; i++) { int t = of[u].at[i]; if (dead[t]) continue;
      if (tri[3*t] == v || tri[3*t+1] == v || tri[3*t+2] == v) common++; }
    if (!common) continue;
    if (edge[u]) { if (!edge[v] || common != 1) continue; if (edge[u] > 2) continue; }
    // Neighbours that both ends share must belong to those triangles
    int ring = 0;
    for (int i = 0; i < of[u].n; i++) { int t = of[u].at[i]; if (dead[t]) continue;
      for (int k = 0; k < 3; k++) { int w = tri[3*t+k]; if (w == u || w == v) continue;
        for (int j = 0; j < of[v].n; j++) { int s = of[v].at[j]; if (!dead[s] && (tri[3*s] == w || tri[3*s+1] == w || tri[3*s+2] == w)) { ring++; break; } } } }
    // each shared neighbour is met once per triangle of u that has it
    (void)open;
    int seen[64], ns = 0;
    for (int i = 0; i < of[u].n; i++) { int t = of[u].at[i]; if (dead[t]) continue;
      for (int k = 0; k < 3; k++) { int w = tri[3*t+k]; if (w == u || w == v) continue; int had = 0;
        for (int j = 0; j < ns; j++) had |= seen[j] == w;
        if (had) continue;
        for (int j = 0; j < of[v].n; j++) { int s = of[v].at[j]; if (!dead[s] && (tri[3*s] == w || tri[3*s+1] == w || tri[3*s+2] == w)) { if (ns < 64) seen[ns++] = w; break; } } } }
    if (ns != common) continue;
    for (int i = 0; i < of[u].n && ok; i++) { int t = of[u].at[i]; if (dead[t]) continue;
      if (tri[3*t] == v || tri[3*t+1] == v || tri[3*t+2] == v) continue;
      const double *c[3]; double before[3], after[3], mean[3] = {0, 0, 0}; double longest = 0;
      for (int k = 0; k < 3; k++) { int w = tri[3*t+k] == u ? v : tri[3*t+k]; c[k] = p + 3*w; for (int j = 0; j < 3; j++) mean[j] += nor[3*w+j];
        double d = 0; for (int j = 0; j < 3; j++) d += (p[3*w+j] - p[3*v+j]) * (p[3*w+j] - p[3*v+j]); if (d > longest) longest = d; }
      cross(p + 3*tri[3*t], p + 3*tri[3*t+1], p + 3*tri[3*t+2], before); cross(c[0], c[1], c[2], after);
      double la = sqrt(after[0]*after[0] + after[1]*after[1] + after[2]*after[2]), lm = sqrt(mean[0]*mean[0] + mean[1]*mean[1] + mean[2]*mean[2]);
      double lb = sqrt(before[0]*before[0] + before[1]*before[1] + before[2]*before[2]);
      if (longest > reach*reach) ok = 0;
      // thin slivers and triangles that turn over are not allowed
      if (la < 0.06 * longest && la < 0.9 * lb) ok = 0;
      if (after[0]*mean[0] + after[1]*mean[1] + after[2]*mean[2] < 0.86 * la * lm) ok = 0;
    }
    if (!ok) continue;
    if (under) {
      // The points below the triangles that change, and u itself, each look for their new triangle
      int some[64][3], name[64], count = 0; held.n = home.n = 0; push(&held, u);
      for (int i = 0; i < of[u].n; i++) { int t = of[u].at[i]; if (dead[t]) continue;
        for (int j = 0; j < under[t].n; j++) push(&held, under[t].at[j]);
        if (tri[3*t] == v || tri[3*t+1] == v || tri[3*t+2] == v) continue;
        if (count == 64) { ok = 0; break; }
        for (int k = 0; k < 3; k++) some[count][k] = tri[3*t+k] == u ? v : tri[3*t+k];
        name[count++] = t; }
      if (!count) ok = 0;
      for (int i = 0; i < held.n && ok; i++) { int which; if (away(p, nor, held.at[i], (const int (*)[3])some, count, &which) > turn*turn) ok = 0; else push(&home, name[which]); }
      if (!ok) continue;
      for (int i = 0; i < of[u].n; i++) if (!dead[of[u].at[i]]) under[of[u].at[i]].n = 0;
      for (int i = 0; i < held.n; i++) push(&under[home.at[i]], held.at[i]);
    }
    for (int i = 0; i < of[u].n; i++) { int t = of[u].at[i]; if (dead[t]) continue;
      if (tri[3*t] == v || tri[3*t+1] == v || tri[3*t+2] == v) { dead[t] = 1; continue; }
      for (int k = 0; k < 3; k++) if (tri[3*t+k] == u) tri[3*t+k] = v;
      push(&of[v], t); }
    of[u].n = 0;
    int n = 0; for (int i = 0; i < of[v].n; i++) if (!dead[of[v].at[i]]) of[v].at[n++] = of[v].at[i]; of[v].n = n;
    for (int i = 0; i < 10; i++) q[v].a[i] += q[u].a[i];
    stamp[v]++;
    for (int i = 0; i < n; i++) { int t = of[v].at[i]; for (int k = 0; k < 3; k++) { int w = tri[3*t+k]; if (w != v) { OFFER(w, v); OFFER(v, w); } } }
  }
  int kept = 0;
  for (int t = 0; t < nt; t++) if (!dead[t]) { memmove(tri + 3*kept, tri + 3*t, 3*sizeof(int32_t)); kept++; }
  for (int v = 0; v < nv; v++) free(of[v].at);
  if (under) for (int t = 0; t < nt; t++) free(under[t].at);
  free(under); free(held.at); free(home.at);
  free(of); free(q); free(stamp); free(dead); free(edge); free(heap); heap = NULL; size = room = 0;
  return kept;
}

// ---------------------------------------------------------------- rays
// A tree of boxes over all triangles, eight rays of thought: split at the median of the longest side.

typedef struct { float lo[3], hi[3]; int left, count; } Node;   // count > 0: a leaf, `left` is its first triangle
static Node *tree; static int nodes; static int *order; static float *corner; static int leaves;
static float *mid;

static int axis_;
static int by(const void *a, const void *b) { float x = mid[3*(*(int*)a) + axis_], y = mid[3*(*(int*)b) + axis_]; return (x > y) - (x < y); }
static void nth(int *a, int n, int k, int ax) {          // quick select
  int lo = 0, hi = n - 1;
  while (lo < hi) { float pv = mid[3*a[(lo + hi) / 2] + ax]; int i = lo, j = hi;
    while (i <= j) { while (mid[3*a[i] + ax] < pv) i++; while (mid[3*a[j] + ax] > pv) j--; if (i <= j) { int t = a[i]; a[i] = a[j]; a[j] = t; i++; j--; } }
    if (k <= j) hi = j; else if (k >= i) lo = i; else break; }
}
static float area(const float *lo, const float *hi) { float a = hi[0]-lo[0], b = hi[1]-lo[1], c = hi[2]-lo[2]; return a*b + b*c + c*a; }
#define BINS 16
static void grow(int me, int from, int n) {
  Node *b = &tree[me]; float cl[3] = {1e9, 1e9, 1e9}, ch[3] = {-1e9, -1e9, -1e9};
  for (int i = 0; i < 3; i++) { b->lo[i] = 1e9; b->hi[i] = -1e9; }
  for (int i = from; i < from + n; i++) { const float *c = corner + 9*order[i];
    for (int k = 0; k < 9; k++) { if (c[k] < b->lo[k%3]) b->lo[k%3] = c[k]; if (c[k] > b->hi[k%3]) b->hi[k%3] = c[k]; }
    for (int k = 0; k < 3; k++) { float m = mid[3*order[i] + k]; if (m < cl[k]) cl[k] = m; if (m > ch[k]) ch[k] = m; } }
  if (n <= 3) { b->left = from; b->count = n; return; }
  // Where a cut leaves the least surface to hit
  float best = 1e30f, at = 0; int axis = -1;
  for (int k = 0; k < 3; k++) { float w = ch[k] - cl[k]; if (w < 1e-7f) continue;
    int c[BINS] = {0}; float lo[BINS][3], hi[BINS][3];
    for (int q = 0; q < BINS; q++) for (int a = 0; a < 3; a++) { lo[q][a] = 1e9; hi[q][a] = -1e9; }
    for (int i = from; i < from + n; i++) { int q = (int)((mid[3*order[i]+k] - cl[k]) / w * (BINS * .9999f)); const float *t = corner + 9*order[i]; c[q]++;
      for (int v = 0; v < 9; v++) { if (t[v] < lo[q][v%3]) lo[q][v%3] = t[v]; if (t[v] > hi[q][v%3]) hi[q][v%3] = t[v]; } }
    float right[BINS], l[3] = {1e9, 1e9, 1e9}, h[3] = {-1e9, -1e9, -1e9}; int m = 0;
    for (int q = BINS - 1; q > 0; q--) { m += c[q]; for (int a = 0; a < 3; a++) { if (lo[q][a] < l[a]) l[a] = lo[q][a]; if (hi[q][a] > h[a]) h[a] = hi[q][a]; } right[q] = m ? area(l, h) * m : 0; }
    for (int a = 0; a < 3; a++) { l[a] = 1e9; h[a] = -1e9; } m = 0;
    for (int q = 0; q < BINS - 1; q++) { m += c[q]; for (int a = 0; a < 3; a++) { if (lo[q][a] < l[a]) l[a] = lo[q][a]; if (hi[q][a] > h[a]) h[a] = hi[q][a]; }
      if (!m || m == n) continue; float cost = area(l, h) * m + right[q+1]; if (cost < best) { best = cost; axis = k; at = cl[k] + w * (q + 1) / (BINS * .9999f); } } }
  int half;
  if (axis < 0) half = n / 2;
  else { int i = from, j = from + n - 1; while (i <= j) { if (mid[3*order[i]+axis] < at) i++; else { int t = order[i]; order[i] = order[j]; order[j] = t; j--; } } half = i - from; }
  if (half <= 0 || half >= n) { half = n / 2; nth(order + from, n, half, axis < 0 ? 0 : axis); }
  int kids = nodes; nodes += 2; b->left = kids; b->count = 0;
  grow(kids, from, half); grow(kids + 1, from + half, n - half);
}
void plant(int nt, const float *corners) {
  (void)by; free(tree); free(order); free(corner); free(mid);
  tree = malloc((2*nt + 2) * sizeof(Node)); order = malloc(nt * sizeof(int)); corner = malloc(nt * 36); mid = malloc(nt * 12);
  memcpy(corner, corners, nt * 36); leaves = nt;
  for (int t = 0; t < nt; t++) { order[t] = t; for (int k = 0; k < 3; k++) mid[3*t+k] = (corner[9*t+k] + corner[9*t+3+k] + corner[9*t+6+k]) / 3; }
  nodes = 1; grow(0, 0, nt);
}
static int hit(const float *o, const float *d, float *far, int any) {
  int stack[64], top = 0, found = -1; float inv[3]; for (int i = 0; i < 3; i++) inv[i] = 1 / (fabsf(d[i]) < 1e-9f ? 1e-9f : d[i]);
  stack[top++] = 0;
  while (top) { const Node *b = &tree[stack[--top]]; float lo = 0, hi = *far;
    for (int i = 0; i < 3; i++) { float a = (b->lo[i] - o[i]) * inv[i], c = (b->hi[i] - o[i]) * inv[i]; if (a > c) { float s = a; a = c; c = s; } if (a > lo) lo = a; if (c < hi) hi = c; }
    if (lo > hi) continue;
    if (!b->count) { int first = b->left; const Node *l = &tree[first], *r = l + 1; float s = 0;
      for (int i = 0; i < 3; i++) s += (l->lo[i] + l->hi[i] - r->lo[i] - r->hi[i]) * d[i];
      if (s < 0) { stack[top++] = first + 1; stack[top++] = first; } else { stack[top++] = first; stack[top++] = first + 1; } continue; }
    for (int i = b->left; i < b->left + b->count; i++) { const float *c = corner + 9*order[i]; float e[3], f[3], h[3], s[3], q[3];
      for (int k = 0; k < 3; k++) { e[k] = c[3+k] - c[k]; f[k] = c[6+k] - c[k]; s[k] = o[k] - c[k]; }
      h[0] = d[1]*f[2] - d[2]*f[1]; h[1] = d[2]*f[0] - d[0]*f[2]; h[2] = d[0]*f[1] - d[1]*f[0];
      float det = e[0]*h[0] + e[1]*h[1] + e[2]*h[2]; if (fabsf(det) < 1e-14f) continue; det = 1 / det;
      float u = (s[0]*h[0] + s[1]*h[1] + s[2]*h[2]) * det; if (u < 0 || u > 1) continue;
      q[0] = s[1]*e[2] - s[2]*e[1]; q[1] = s[2]*e[0] - s[0]*e[2]; q[2] = s[0]*e[1] - s[1]*e[0];
      float v = (d[0]*q[0] + d[1]*q[1] + d[2]*q[2]) * det; if (v < 0 || u + v > 1) continue;
      float t = (f[0]*q[0] + f[1]*q[1] + f[2]*q[2]) * det; if (t > 2e-5f && t < *far) { *far = t; found = order[i]; if (any) return found; } } }
  return found;
}
static uint32_t roll(uint32_t *s) { *s ^= *s << 13; *s ^= *s >> 17; *s ^= *s << 5; return *s; }
static float luck(uint32_t *s) { return (roll(s) >> 8) * (1.0f / 16777216.0f); }

// ---------------------------------------------------------------- light
static int lamps; static int *lamp; static float *upTo, allPower, *lampOf;

/** Which triangles shine, and how much. */
void lights(const float *glow) {
  free(lamp); free(upTo); free(lampOf); lamps = 0; allPower = 0;
  lamp = malloc(sizeof(int) * (leaves + 1)); upTo = malloc(sizeof(float) * (leaves + 1)); lampOf = malloc(sizeof(float) * 3 * (leaves + 1));
  for (int i = 0; i < leaves; i++) {
    float l = glow[3*i] + glow[3*i+1] + glow[3*i+2]; if (l <= 0) continue;
    const float *c = corner + 9*i; float e[3], f[3], x[3];
    for (int k = 0; k < 3; k++) { e[k] = c[3+k] - c[k]; f[k] = c[6+k] - c[k]; }
    x[0] = e[1]*f[2] - e[2]*f[1]; x[1] = e[2]*f[0] - e[0]*f[2]; x[2] = e[0]*f[1] - e[1]*f[0];
    float twice = sqrtf(x[0]*x[0] + x[1]*x[1] + x[2]*x[2]); if (twice <= 0) continue;
    for (int k = 0; k < 3; k++) lampOf[3*lamps+k] = x[k] / twice;
    allPower += twice * .5f * l; lamp[lamps] = i; upTo[lamps++] = allPower;
  }
}

/** Light on n points: how bright white paper is there, and the share of all ways that lead into the first `room` triangles.
 * Half of the work aims at the lamps, the other half looks everywhere for light that other things throw back. */
void gather(int n, const float *at, const float *way, int rays, const float *tone, const float *glow, const float *clear, const float *light,
            int room, float *out, float *open, uint32_t seed) {
#pragma omp parallel for schedule(dynamic, 256)
  for (int i = 0; i < n; i++) {
    uint32_t s = (seed + i) * 2654435761u + 12345u; for (int k = 0; k < 4; k++) roll(&s);
    const float *w = way + 3*i; float a[3], b[3], sum[3] = {0, 0, 0}, free_ = 0;
    if (fabsf(w[0]) > .9f) { a[0] = -w[1]; a[1] = w[0]; a[2] = 0; } else { a[0] = 0; a[1] = -w[2]; a[2] = w[1]; }
    float l = 1 / sqrtf(a[0]*a[0] + a[1]*a[1] + a[2]*a[2]); for (int k = 0; k < 3; k++) a[k] *= l;
    b[0] = w[1]*a[2] - w[2]*a[1]; b[1] = w[2]*a[0] - w[0]*a[2]; b[2] = w[0]*a[1] - w[1]*a[0];
    int side = (int)sqrtf((float)rays); float turn = luck(&s);
    for (int r = 0; r < side * side; r++) {
      float u = ((r % side) + luck(&s)) / side, f = 6.2831853f * (((r / side) + luck(&s)) / side + turn), rr = sqrtf(u), z = sqrtf(1 - u);
      float d[3], o[3], x = rr * cosf(f), y = rr * sinf(f);
      for (int k = 0; k < 3; k++) { d[k] = a[k]*x + b[k]*y + w[k]*z; o[k] = at[3*i+k] + w[k] * 4e-4f; }
      float pass = 1;
      for (int depth = 0; depth < 12; depth++) { float t = 60; int h = hit(o, d, &t, 0); if (h < 0) break;
        if (clear[h] > 0) { pass *= clear[h]; for (int k = 0; k < 3; k++) o[k] += d[k] * (t + 1e-4f); continue; }
        const float *c = corner + 9*h; float e[3], f2[3];
        for (int k = 0; k < 3; k++) { e[k] = c[3+k] - c[k]; f2[k] = c[6+k] - c[k]; }
        if ((e[1]*f2[2] - e[2]*f2[1])*d[0] + (e[2]*f2[0] - e[0]*f2[2])*d[1] + (e[0]*f2[1] - e[1]*f2[0])*d[2] > 0) break;
        if (h < room) free_ += pass;
        for (int k = 0; k < 3; k++) sum[k] += pass * tone[3*h+k] * light[3*h+k];
        break; }
    }
    float direct[3] = {0, 0, 0}, first = luck(&s);
    for (int r = 0; lamps && r < rays; r++) {
      float pick = (r + luck(&s)) / rays * allPower; int low = 0, high = lamps - 1;
      while (low < high) { int m = (low + high) / 2; if (upTo[m] < pick) low = m + 1; else high = m; }
      const float *c = corner + 9*lamp[low], *g = glow + 3*lamp[low], *face = lampOf + 3*low;
      float u = r * .7548777f + first, v = luck(&s); u -= floorf(u); if (u + v > 1) { u = 1 - u; v = 1 - v; }
      float d[3], o[3], far = 0;
      for (int k = 0; k < 3; k++) { o[k] = at[3*i+k] + w[k] * 4e-4f; d[k] = c[k] + u*(c[3+k] - c[k]) + v*(c[6+k] - c[k]) - o[k]; far += d[k]*d[k]; }
      float away = sqrtf(far); for (int k = 0; k < 3; k++) d[k] /= away;
      float here = d[0]*w[0] + d[1]*w[1] + d[2]*w[2], there = -(d[0]*face[0] + d[1]*face[1] + d[2]*face[2]);
      if (here <= 0 || there <= 0) continue;
      float pass = here * there / (3.14159265f * fmaxf(far, .01f)) * allPower / (g[0] + g[1] + g[2]), left = away - 2e-3f;
      for (int depth = 0; depth < 12 && left > 0; depth++) { float t = left; int h = hit(o, d, &t, 0); if (h < 0) break;
        if (clear[h] <= 0) { pass = 0; break; }
        pass *= clear[h]; for (int k = 0; k < 3; k++) o[k] += d[k] * (t + 1e-4f); left -= t + 1e-4f; }
      for (int k = 0; k < 3; k++) direct[k] += pass * g[k];
    }
    for (int k = 0; k < 3; k++) out[3*i+k] = sum[k] / (side * side) + direct[k] / rays;
    open[i] = free_ / (side * side);
  }
}
