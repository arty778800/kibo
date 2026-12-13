// Droid (droid) v2: A pearl-white desk bot with an obsidian glass visor, glowing cyan eyes, amber ear-cups and a hover ring.
// Original Sidekix companion. Style "bot": satin pearl ceramic shell, gunmetal collar/joints, anodized amber accents, recessed obsidian glass visor with cyan LED face; no fur shells.
// The panel seams, curved glass lens, bezel, ear-cup rings and hover ring are material/detail layers (see material.json);
// this field is the silhouette Sidekix meshes (head with a carved visor recess, collar, torso, antenna, pods, floating arms).
import { ellipsoid as E, roundBox, smax, smin, tilted } from "./sdf";
import type { CharacterDef } from "./characters";

export const DROID: CharacterDef = {
  id: "droid",
  name: "Droid",
  lo: [-1.25, -1.2, -1],
  hi: [1.25, 1.5, 1.05],
  body: (x, y, z) => {
    let r = smax(
      roundBox(x, y - 0.42, z, 0.55, 0.31, 0.43, 0.35),
      -roundBox(x, y - 0.4, z - 0.9, 0.4, 0.18, 0.12, 0.12),
      0.03,
    );
    r = smin(r, E(x, y + 0.3, z, 0.34, 0.1, 0.34), 0.04);
    r = smin(r, smin(E(x, y + 0.6, z, 0.52, 0.26, 0.44), E(x, y + 0.86, z, 0.38, 0.2, 0.34), 0.2), 0.04);
    r = smin(r, E(x - 0.36 - 0.43 * (y - 1.16), y - 1.16, z, 0.026, 0.15, 0.026), 0.04);
    return smin(r, Math.hypot(x - 0.44, y - 1.35, z) - 0.06, 0.03);
  },
  ears: {
    f: (x, y, z) => {
      const [a, b] = tilted(x, y, 0.95, 0.46, 0);
      return E(a, b, z, 0.1, 0.24, 0.24);
    },
    k: 0.04,
    pivot: [0.86, 0.46, 0],
    baseY: 0.26,
  },
  arms: { at: [0.76, -0.64, 0.06], r: [0.12, 0.21, 0.13], k: 0.04, pivot: [0.7, -0.5, 0.06] },
  eye: { dir: [0.24, 0.5, 0.83], rx: 0.075, ry: 0.1 },
  mouth: [0, 0.34, 0.94],
  cheek: [0.44, 0.37, 0.82],
  patch: 0,
  style: "bot",
  colors: { fur: "#eef0f3", tips: "#ffffff", blush: "#ff7aa8", eyes: "#53f2ff" },
};
