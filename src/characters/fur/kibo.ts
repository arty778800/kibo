// Kibo (kibo): A twilight-indigo celestial spirit with aurora-tipped wings, a glowing gold starlight core and an orbiting golden spark.
// Original flagship companion, designed for Kibo and owned by arty778800. Style "spirit": satin soft-touch indigo vinyl shell, height gradient, aurora-teal to sunrise-gold wing feather tips, recessed champagne-gold star aperture with an emissive crystal core, orbiting gold spark; no fur shells.
// This field is the silhouette the renderer meshes: plump two-ellipsoid body + tucked feet, the carved 4-point star chest
// aperture, two plump celestial wings on the upper back (3 scalloped feather lobes = tapered capsule polylines sampled from beziers + a membrane ellipsoid, flattened across a swept wing plane), animated through the CharacterDef "ears" channel and arms.
// The gold rim, crystal core, halo ring and orbiting spark are material/detail layers (see material.json).
import { ellipsoid as E, smax, smin } from "./sdf";
import type { CharacterDef } from "./characters";

const rhombus = (px: number, py: number, bx: number, by: number) => {
  px = Math.abs(px); py = Math.abs(py);
  const h = Math.min(1, Math.max(-1, ((bx - 2 * px) * bx - (by - 2 * py) * by) / (bx * bx + by * by)));
  const d = Math.hypot(px - 0.5 * bx * (1 - h), py - 0.5 * by * (1 + h));
  return d * Math.sign(px * by + py * bx - bx * by);
};
/** 4-point star (2D SDF) used for the chest aperture. */
export const kiboStar = (px: number, py: number) =>
  Math.min(rhombus(px, py, 0.1, 0.235), rhombus(px, py, 0.235, 0.1)) - 0.02;

// Wings ride the "ears" channel (flutter / perk / droop about ears.pivot).
const WING_LOBES: { p: [number, number][]; r: number[] }[] = [
  { p: [[0.42, 0.5], [0.5517, 0.6822], [0.6933, 0.8422], [0.845, 0.98], [1.0067, 1.0956], [1.1783, 1.1889], [1.36, 1.26]], r: [0.2, 0.2021, 0.1993, 0.19, 0.1736, 0.1511, 0.125] },
  { p: [[0.42, 0.4], [0.5939, 0.525], [0.7622, 0.6333], [0.925, 0.725], [1.0822, 0.8], [1.2339, 0.8583], [1.38, 0.9]], r: [0.19, 0.1914, 0.1878, 0.1777, 0.1604, 0.137, 0.11] },
  { p: [[0.42, 0.3], [0.5689, 0.3544], [0.7089, 0.4044], [0.84, 0.45], [0.9622, 0.4911], [1.0756, 0.5278], [1.18, 0.56]], r: [0.17, 0.1714, 0.1678, 0.1577, 0.1404, 0.117, 0.09] },
];
const WING_FLAT = 2.4;
const wingZ = (u: number) => -0.5 - 0.35 * (u - 0.42);
const kiboWings = (x: number, y: number, z: number) => {
  const u = Math.abs(x);
  const w = (z - wingZ(u)) * WING_FLAT;
  const mm = 0.4;
  let d = Math.hypot((u - 0.86) / 0.5, (y - 0.74) / 0.4, w / 0.25) * mm - mm;
  for (const { p, r } of WING_LOBES) {
    for (let i = 0; i < p.length - 1; i++) {
      const a = p[i], b = p[i + 1];
      const bx = b[0] - a[0], by = b[1] - a[1];
      const px = u - a[0], py = y - a[1];
      const h = Math.min(1, Math.max(0, (px * bx + py * by) / (bx * bx + by * by)));
      const q = Math.hypot(px - h * bx, py - h * by, w) - (r[i] + h * (r[i + 1] - r[i]));
      d = smin(d, q, i === 0 ? 0.07 : 0.03);
    }
  }
  return d / Math.sqrt(WING_FLAT);
};

export const KIBO: CharacterDef = {
  id: "kibo",
  name: "Kibo",
  lo: [-1.7, -1.15, -1.15],
  hi: [1.7, 1.6, 1.05],
  body: (x, y, z) => {
    let r = smin(E(x, y + 0.3, z, 0.88, 0.7, 0.78), E(x, y - 0.34, z, 0.7, 0.6, 0.66), 0.5);
    r = smin(r, E(Math.abs(x) - 0.36, y + 0.9, z - 0.24, 0.21, 0.13, 0.24), 0.1);
    // recessed star aperture for the starlight core (floor plane z = 0.7089)
    const hole = Math.max(kiboStar(x, y + 0.34), 0.7089 - z);
    return smax(r, -hole, 0.01);
  },
  ears: { f: kiboWings, k: 0.12, pivot: [0.42, 0.33, -0.5], baseY: 0.1 },
  arms: { at: [0.76, -0.14, 0.36], r: [0.17, 0.24, 0.18], k: 0.12, pivot: [0.62, 0, 0.24] },
  eye: { dir: [0.31, 0.3, 0.9], rx: 0.142, ry: 0.178 },
  mouth: [0, 0.075, 1],
  cheek: [0.5, 0.13, 0.85],
  patch: 0,
  style: "spirit",
  colors: { fur: "#24346b", tips: "#2ad4c9", blush: "#ff8b7b", eyes: "#070a18" },
};
