// Turns a companion's distance field into a triangle mesh (surface nets on a 0.036 grid) with the
// per-vertex data the fur shader needs: normal, arm and ear weights, and an occlusion term.
import { armField, fieldOf, type CharacterDef } from "./characters";
import { clamp, cross, normalize, smoothstep, sub, dot, type Vec3 } from "./math";

export interface Feature {
  kind: "eye" | "mouth" | "nose" | "whiskers";
  side: number;
  c: Vec3;
  n: Vec3;
  r: Vec3;
  u: Vec3;
}

export interface FurMesh {
  pos: Float32Array;
  nor: Float32Array;
  wts: Float32Array;
  occ: Float32Array;
  idx: Uint32Array;
  floor: number;
  top: number;
  side: number;
  area: number;
  ballC: Vec3;
  ballR: number;
  features: Feature[];
  cheeks: [Vec3, Vec3];
  muzzle: Vec3;
  field: (x: number, y: number, z: number) => number;
}

const GRID = 0.036;

function gradient(f: (x: number, y: number, z: number) => number, x: number, y: number, z: number): Vec3 {
  const e = 1e-3;
  return [(f(x + e, y, z) - f(x - e, y, z)) / (2 * e), (f(x, y + e, z) - f(x, y - e, z)) / (2 * e), (f(x, y, z + e) - f(x, y, z - e)) / (2 * e)];
}

export function surfacePoint(f: (x: number, y: number, z: number) => number, dir: Vec3): Vec3 {
  const d = normalize(dir);
  let outside = 2.4;
  let inside = 2.4;
  while (inside > 0 && f(d[0] * inside, d[1] * inside, d[2] * inside) > 0) {
    outside = inside;
    inside -= 0.02;
  }
  for (let i = 0; i < 22; i++) {
    const m = (inside + outside) / 2;
    if (f(d[0] * m, d[1] * m, d[2] * m) > 0) outside = m;
    else inside = m;
  }
  const t = (inside + outside) / 2;
  return [d[0] * t, d[1] * t, d[2] * t];
}

function frameAt(f: (x: number, y: number, z: number) => number, p: Vec3) {
  const n = normalize(gradient(f, p[0], p[1], p[2]));
  const up = normalize(sub([0, 1, 0], [n[0] * n[1], n[1] * n[1], n[2] * n[1]]));
  const r = cross(up, n);
  return { n, u: up, r };
}

export function buildMesh(def: CharacterDef): FurMesh {
  const f = fieldOf(def);
  const arm = armField(def);
  const [lx, ly, lz] = def.lo;
  const nx = Math.ceil((def.hi[0] - lx) / GRID) + 1;
  const ny = Math.ceil((def.hi[1] - ly) / GRID) + 1;
  const nz = Math.ceil((def.hi[2] - lz) / GRID) + 1;
  const at = (i: number, j: number, k: number) => i + nx * (j + ny * k);
  const vals = new Float32Array(nx * ny * nz);
  for (let k = 0; k < nz; k++)
    for (let j = 0; j < ny; j++)
      for (let i = 0; i < nx; i++) vals[at(i, j, k)] = f(lx + i * GRID, ly + j * GRID, lz + k * GRID);

  const cx = nx - 1;
  const cy = ny - 1;
  const cellAt = (i: number, j: number, k: number) => i + cx * (j + cy * k);
  const cell = new Int32Array(cx * cy * (nz - 1)).fill(-1);
  const verts: number[] = [];
  const corners = [
    [0, 0, 0], [1, 0, 0], [0, 1, 0], [1, 1, 0], [0, 0, 1], [1, 0, 1], [0, 1, 1], [1, 1, 1],
  ];
  const edges = [
    [0, 1], [2, 3], [4, 5], [6, 7], [0, 2], [1, 3], [4, 6], [5, 7], [0, 4], [1, 5], [2, 6], [3, 7],
  ];
  const v = new Float32Array(8);
  for (let k = 0; k < nz - 1; k++)
    for (let j = 0; j < ny - 1; j++)
      for (let i = 0; i < nx - 1; i++) {
        let mask = 0;
        for (let c = 0; c < 8; c++) {
          v[c] = vals[at(i + corners[c][0], j + corners[c][1], k + corners[c][2])];
          if (v[c] < 0) mask |= 1 << c;
        }
        if (mask === 0 || mask === 255) continue;
        let sx = 0;
        let sy = 0;
        let sz = 0;
        let n = 0;
        for (const [a, b] of edges) {
          if (v[a] < 0 === v[b] < 0) continue;
          const t = v[a] / (v[a] - v[b]);
          sx += corners[a][0] + (corners[b][0] - corners[a][0]) * t;
          sy += corners[a][1] + (corners[b][1] - corners[a][1]) * t;
          sz += corners[a][2] + (corners[b][2] - corners[a][2]) * t;
          n++;
        }
        cell[cellAt(i, j, k)] = verts.length / 3;
        verts.push(lx + (i + sx / n) * GRID, ly + (j + sy / n) * GRID, lz + (k + sz / n) * GRID);
      }

  const tris: number[] = [];
  const quad = (a: number, b: number, c: number, d: number) => {
    if (a < 0 || b < 0 || c < 0 || d < 0) return;
    tris.push(a, b, c, a, c, d);
  };
  for (let k = 1; k < nz - 1; k++)
    for (let j = 1; j < ny - 1; j++)
      for (let i = 1; i < nx - 1; i++) {
        const s = vals[at(i, j, k)] < 0;
        if (i < nx - 1 && s !== vals[at(i + 1, j, k)] < 0)
          quad(cell[cellAt(i, j - 1, k - 1)], cell[cellAt(i, j, k - 1)], cell[cellAt(i, j, k)], cell[cellAt(i, j - 1, k)]);
        if (j < ny - 1 && s !== vals[at(i, j + 1, k)] < 0)
          quad(cell[cellAt(i - 1, j, k - 1)], cell[cellAt(i, j, k - 1)], cell[cellAt(i, j, k)], cell[cellAt(i - 1, j, k)]);
        if (k < nz - 1 && s !== vals[at(i, j, k + 1)] < 0)
          quad(cell[cellAt(i - 1, j - 1, k)], cell[cellAt(i, j - 1, k)], cell[cellAt(i, j, k)], cell[cellAt(i - 1, j, k)]);
      }

  const count = verts.length / 3;
  const pos = new Float32Array(count * 3);
  const nor = new Float32Array(count * 3);
  const wts = new Float32Array(count * 4);
  const occ = new Float32Array(count);
  let floor = Infinity;
  let top = -Infinity;
  let side = 0;
  const silhouette = new Set<number>();
  const ears = def.ears;
  for (let i = 0; i < count; i++) {
    let x = verts[i * 3];
    let y = verts[i * 3 + 1];
    let z = verts[i * 3 + 2];
    for (let s = 0; s < 2; s++) {
      const g = gradient(f, x, y, z);
      const d = f(x, y, z) / (dot(g, g) || 1);
      x -= g[0] * d;
      y -= g[1] * d;
      z -= g[2] * d;
    }
    const n = normalize(gradient(f, x, y, z));
    pos.set([x, y, z], i * 3);
    nor.set(n, i * 3);
    let ao = 0;
    for (let s = 1; s <= 4; s++) {
      const d = 0.05 * s;
      ao += Math.max(0, d - f(x + n[0] * d, y + n[1] * d, z + n[2] * d)) * Math.pow(0.5, s);
    }
    occ[i] = clamp(1 - ao * 6);
    const body = def.body(x, y, z);
    const earD = ears ? ears.f(x, y, z) : Infinity;
    const armD = arm(x, y, z);
    let wa = 0;
    let we = 0;
    if (def.arms && armD < earD) wa = clamp(body / 0.14);
    if (ears && earD <= armD) we = clamp(body / 0.12) * smoothstep(ears.baseY - 0.08, ears.baseY + 0.08, y);
    wts.set(x < 0 ? [wa, 0, we, 0] : [0, wa, 0, we], i * 4);
    floor = Math.min(floor, y);
    top = Math.max(top, y);
    side = Math.max(side, Math.abs(x));
    if (we < 0.3) silhouette.add(Math.floor((x + 3) / 0.05) * 4096 + Math.floor((y + 3) / 0.05));
  }

  // Wind every triangle outward (its face normal agrees with the field gradient).
  for (let t = 0; t < tris.length; t += 3) {
    const [a, b, c] = [tris[t], tris[t + 1], tris[t + 2]];
    const pa: Vec3 = [pos[a * 3], pos[a * 3 + 1], pos[a * 3 + 2]];
    const fn = cross(sub([pos[b * 3], pos[b * 3 + 1], pos[b * 3 + 2]], pa), sub([pos[c * 3], pos[c * 3 + 1], pos[c * 3 + 2]], pa));
    const vn: Vec3 = [nor[a * 3] + nor[b * 3] + nor[c * 3], nor[a * 3 + 1] + nor[b * 3 + 1] + nor[c * 3 + 1], nor[a * 3 + 2] + nor[b * 3 + 2] + nor[c * 3 + 2]];
    if (dot(fn, vn) < 0) {
      tris[t + 1] = c;
      tris[t + 2] = b;
    }
  }

  // The ball: centre and mean radius of everything that isn't an ear or an arm.
  let bx = 0;
  let by = 0;
  let bz = 0;
  let bn = 0;
  for (let i = 0; i < count; i++) {
    if (wts[i * 4] + wts[i * 4 + 1] + wts[i * 4 + 2] + wts[i * 4 + 3] > 0) continue;
    bx += pos[i * 3];
    by += pos[i * 3 + 1];
    bz += pos[i * 3 + 2];
    bn++;
  }
  const ballC: Vec3 = bn ? [bx / bn, by / bn, bz / bn] : [0, 0, 0];
  let rs = 0;
  for (let i = 0; i < count; i++) {
    if (wts[i * 4] + wts[i * 4 + 1] + wts[i * 4 + 2] + wts[i * 4 + 3] > 0) continue;
    rs += Math.hypot(pos[i * 3] - ballC[0], pos[i * 3 + 1] - ballC[1], pos[i * 3 + 2] - ballC[2]);
  }

  const features: Feature[] = [];
  const add = (kind: Feature["kind"], dir: Vec3, s: number) => {
    const c = surfacePoint(f, dir);
    features.push({ kind, side: s, c, ...frameAt(f, c) });
  };
  for (const s of [-1, 1]) add("eye", [s * def.eye.dir[0], def.eye.dir[1], def.eye.dir[2]], s);
  add("mouth", def.mouth, 1);
  if (def.nose) add("nose", def.nose.dir, 1);
  if (def.whiskers) for (const s of [-1, 1]) add("whiskers", [s * def.whiskers[0], def.whiskers[1], def.whiskers[2]], s);

  return {
    pos,
    nor,
    wts,
    occ,
    idx: new Uint32Array(tris),
    floor,
    top,
    side,
    area: silhouette.size * 0.05 * 0.05,
    ballC,
    ballR: Math.max(0.25, bn ? rs / bn : 1),
    features,
    cheeks: [surfacePoint(f, [-def.cheek[0], def.cheek[1], def.cheek[2]]), surfacePoint(f, def.cheek)],
    muzzle: def.muzzle ? surfacePoint(f, def.muzzle) : [0, -9, 0],
    field: f,
  };
}
