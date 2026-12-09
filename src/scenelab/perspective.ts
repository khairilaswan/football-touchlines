export interface Point2D {
  x: number;
  y: number;
}

/**
 * Four destination corners in clockwise order:
 * [topLeft, topRight, bottomRight, bottomLeft]
 */
export type Quad2D = [Point2D, Point2D, Point2D, Point2D];

/**
 * 3x3 projective homography coefficients (row-major, h8 = 1):
 * x' = (h0*x + h1*y + h2) / (h6*x + h7*y + 1)
 * y' = (h3*x + h4*y + h5) / (h6*x + h7*y + 1)
 */
export type HomographyMatrix = [
  number,
  number,
  number,
  number,
  number,
  number,
  number,
  number,
  number,
];

function solveLinear8(A: number[][], b: number[]): number[] {
  const n = 8;
  const M = A.map((row, i) => [...row, b[i]]);

  for (let col = 0; col < n; col++) {
    let pivotRow = col;
    let maxAbs = Math.abs(M[col][col]);
    for (let r = col + 1; r < n; r++) {
      const val = Math.abs(M[r][col]);
      if (val > maxAbs) {
        maxAbs = val;
        pivotRow = r;
      }
    }
    if (maxAbs < 1e-12) {
      throw new Error("Degenerate quad: cannot solve projective homography");
    }
    if (pivotRow !== col) {
      const tmp = M[col];
      M[col] = M[pivotRow];
      M[pivotRow] = tmp;
    }

    const pivot = M[col][col];
    for (let c = col; c <= n; c++) {
      M[col][c] /= pivot;
    }

    for (let r = 0; r < n; r++) {
      if (r === col) continue;
      const factor = M[r][col];
      if (factor === 0) continue;
      for (let c = col; c <= n; c++) {
        M[r][c] -= factor * M[col][c];
      }
    }
  }

  return M.map((row) => row[n]);
}

/**
 * Solves the exact 2D projective homography mapping the rectangle
 * (0,0), (srcW,0), (srcW,srcH), (0,srcH) onto `dst` = [TL, TR, BR, BL].
 */
export function computeHomography(
  srcW: number,
  srcH: number,
  dst: Quad2D,
): HomographyMatrix {
  const src: Quad2D = [
    { x: 0, y: 0 },
    { x: srcW, y: 0 },
    { x: srcW, y: srcH },
    { x: 0, y: srcH },
  ];

  const A: number[][] = [];
  const b: number[] = [];

  for (let i = 0; i < 4; i++) {
    const sx = src[i].x;
    const sy = src[i].y;
    const dx = dst[i].x;
    const dy = dst[i].y;

    A.push([sx, sy, 1, 0, 0, 0, -dx * sx, -dx * sy]);
    b.push(dx);

    A.push([0, 0, 0, sx, sy, 1, -dy * sx, -dy * sy]);
    b.push(dy);
  }

  const h = solveLinear8(A, b);
  return [h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7], 1];
}

export function projectPoint(H: HomographyMatrix, x: number, y: number): Point2D {
  const w = H[6] * x + H[7] * y + H[8];
  return {
    x: (H[0] * x + H[1] * y + H[2]) / w,
    y: (H[3] * x + H[4] * y + H[5]) / w,
  };
}

/**
 * Converts a 2D projective homography into a CSS `matrix3d(...)` transform string
 * (column-major 4x4 matrix) for use with `transform-origin: 0 0`.
 */
export function homographyToCssMatrix3d(H: HomographyMatrix): string {
  const f = (v: number) => (Math.abs(v) < 1e-12 ? "0" : Number(v.toFixed(10)).toString());
  const [h0, h1, h2, h3, h4, h5, h6, h7] = H;
  // Column-major order:
  // col 1: h0, h3, 0, h6
  // col 2: h1, h4, 0, h7
  // col 3: 0,  0,  1, 0
  // col 4: h2, h5, 0, 1
  return `matrix3d(${f(h0)}, ${f(h3)}, 0, ${f(h6)}, ${f(h1)}, ${f(h4)}, 0, ${f(h7)}, 0, 0, 1, 0, ${f(h2)}, ${f(h5)}, 0, 1)`;
}

export function quadToCssMatrix3d(srcW: number, srcH: number, dst: Quad2D): string {
  return homographyToCssMatrix3d(computeHomography(srcW, srcH, dst));
}

export function quadToSvgPoints(dst: Quad2D): string {
  return dst.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(" ");
}
