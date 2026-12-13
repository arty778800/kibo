// Signed-distance building blocks for the companions' bodies. These are the standard, widely
// published SDF primitives and operators (ellipsoid bound, polynomial smooth minimum, rounded box,
// round cone, 2D polygon and extrusion), written for Sidekix.

/** Distance estimate to an axis-aligned ellipsoid with radii (rx, ry, rz), centred at the origin. */
export function ellipsoid(x: number, y: number, z: number, rx: number, ry: number, rz: number) {
  const k0 = Math.hypot(x / rx, y / ry, z / rz);
  const k1 = Math.hypot(x / (rx * rx), y / (ry * ry), z / (rz * rz));
  return k1 < 1e-9 ? -Math.min(rx, ry, rz) : (k0 * (k0 - 1)) / k1;
}

/** Polynomial smooth minimum: blends two distances over a band of width k. */
export function smin(a: number, b: number, k: number) {
  const h = Math.max(k - Math.abs(a - b), 0) / k;
  return Math.min(a, b) - h * h * k * 0.25;
}

/** Smooth maximum (smooth intersection). */
export function smax(a: number, b: number, k: number) {
  return -smin(-a, -b, k);
}

/** Mirror x, move the origin to (cx, cy) and rotate the xy plane by `angle` (radians). */
export function tilted(x: number, y: number, cx: number, cy: number, angle: number): [number, number] {
  const px = Math.abs(x) - cx;
  const py = y - cy;
  const c = Math.cos(angle);
  const s = Math.sin(angle);
  return [px * c - py * s, px * s + py * c];
}

/** Box with half-sizes (bx, by, bz) and corner radius r. */
export function roundBox(x: number, y: number, z: number, bx: number, by: number, bz: number, r: number) {
  const qx = Math.abs(x) - bx;
  const qy = Math.abs(y) - by;
  const qz = Math.abs(z) - bz;
  return Math.hypot(Math.max(qx, 0), Math.max(qy, 0), Math.max(qz, 0)) + Math.min(Math.max(qx, qy, qz), 0) - r;
}

/** Cone along +y from radius r1 at y = 0 to radius r2 at y = h, with rounded ends. */
export function roundCone(x: number, y: number, z: number, r1: number, r2: number, h: number) {
  const qx = Math.hypot(x, z);
  const qy = y;
  const b = (r1 - r2) / h;
  const a = Math.sqrt(1 - b * b);
  const k = -b * qx + a * qy;
  if (k < 0) return Math.hypot(qx, qy) - r1;
  if (k > a * h) return Math.hypot(qx, qy - h) - r2;
  return qx * a + qy * b - r1;
}

/** Signed distance to a closed 2D polygon (negative inside). */
export function polygon(x: number, y: number, pts: ReadonlyArray<readonly [number, number]>) {
  let d = Infinity;
  let inside = false;
  for (let i = 0, j = pts.length - 1; i < pts.length; j = i++) {
    const [ax, ay] = pts[j];
    const ex = pts[i][0] - ax;
    const ey = pts[i][1] - ay;
    const wx = x - ax;
    const wy = y - ay;
    const t = Math.min(1, Math.max(0, (wx * ex + wy * ey) / (ex * ex + ey * ey)));
    const dx = wx - ex * t;
    const dy = wy - ey * t;
    d = Math.min(d, dx * dx + dy * dy);
    if (ay > y !== pts[i][1] > y && x < ax + ((y - ay) * ex) / ey) inside = !inside;
  }
  return inside ? -Math.sqrt(d) : Math.sqrt(d);
}

/** Extrude a 2D distance d2 along z to half-depth h, rounding the edges by r. */
export function extrude(d2: number, z: number, h: number, r: number) {
  const wx = d2;
  const wy = Math.abs(z) - h;
  return Math.min(Math.max(wx, wy), 0) + Math.hypot(Math.max(wx, 0), Math.max(wy, 0)) - r;
}
