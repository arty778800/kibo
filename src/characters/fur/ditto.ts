// Ditto (ditto): A plump, glowing gummy-jelly drop with a curly teardrop tip, soft crown lobes and wiggly little arms.
// Original Sidekix companion, 100% new shapes and palette. Style "gel": luscious translucent gummy jelly with subsurface glow, no fur shells; aqua > periwinkle > violet > berry gradient by height
import { ellipsoid as E, smin, tilted } from "./sdf";
import type { CharacterDef } from "./characters";


export const DITTO: CharacterDef = {
    id: "ditto",
    name: "Ditto",
    lo: [-1.45, -1.15, -1.2],
    hi: [1.45, 1.4, 1.2],
    body: (x, y, z) => {
      let r = E(x, y - 0.02, z, 0.96, 0.88, 0.92);
      r = smin(r, E(x, y + 0.46, z - 0.02, 1.04, 0.5, 0.98), 0.5);
      return smin(r, E(x - 0.08 - 0.32 * (y - 0.94), y - 0.94, z, 0.25, 0.36, 0.24), 0.3);
    },
    ears: {
      f: (x, y, z) => {
        const [a, b] = tilted(x, y, 0.4, 0.84, 0.4);
        return E(a, b, z, 0.19, 0.2, 0.17);
      },
      k: 0.26,
      pivot: [0.36, 0.66, 0],
      baseY: 0.6,
    },
    arms: { at: [1.02, 0.1, 0.22], r: [0.19, 0.23, 0.18], k: 0.14, pivot: [0.82, 0.04, 0.14] },
    eye: { dir: [0.3, 0.14, 0.95], rx: 0.108, ry: 0.14 },
    mouth: [0, -0.14, 1],
    cheek: [0.56, -0.06, 0.83],
    patch: 0,
    style: "gel",
    colors: { fur: "#7f8cff", tips: "#22e1ff", blush: "#ff7fb6", eyes: "#0d0f2a" },
};
