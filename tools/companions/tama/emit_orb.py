"""Writes the files Orb's renderer actually needs for Tama into ./orb:
  tama.entry.js     the Pn character entry + the _o catalogue entry (paste into fluffy-friends.js)
  manifest.json     src/assets/characters/tama/manifest.json
  frame.json        measured floor/top/side/area and the footY derivation
"""
import json, os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(__file__))
import params as P, sdf, frame

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "orb")
os.makedirs(OUT, exist_ok=True)
f3 = lambda t: "[" + ", ".join(repr(round(float(v), 4)) for v in t) + "]"
t, e, a, fe = P.TUFT, P.EARS, P.ARMS, P.FEET
b, bl = P.BODY, P.BELLY

entry = f'''    {{
      id: "{P.ID}",
      patch: {{ kind: {P.PATCH_KIND} }},
      lo: {f3(P.LO)},
      hi: {f3(P.HI)},
      body(t, o, i) {{
        let r = U(t - {b[0]}, o - {b[1]}, i - {b[2]}, {b[3]}, {b[4]}, {b[5]});
        return (
          (r = te(r, U(t - {bl[0]}, o - ({bl[1]}), i - {bl[2]}, {bl[3]}, {bl[4]}, {bl[5]}), {P.BELLY_K})),
          (r = te(r, U(t - {t["x"]} - {t["lean"]} * (o - {t["y"]}), o - {t["y"]}, i - {t["z"]}, {t["r"][0]}, {t["r"][1]}, {t["r"][2]}), {t["k"]})),
          te(r, U(Math.abs(t) - {fe["x"]}, o - ({fe["y"]}), i - {fe["z"]}, {fe["r"][0]}, {fe["r"][1]}, {fe["r"][2]}), {fe["k"]})
        );
      }},
      ears: {{
        f(t, o, i) {{
          let [r, f] = Yo(t, o, {e["cx"]}, {e["cy"]}, {e["tilt"]});
          return U(r, f, i, {e["r"][0]}, {e["r"][1]}, {e["r"][2]});
        }},
        k: {e["k"]},
        pivot: {f3(e["pivot"])},
        baseY: {e["base_y"]},
      }},
      feet: {f3(P.FEET_SHADOW)},
      arms: {{ at: {f3(a["at"])}, r: {f3(a["r"])}, k: {a["k"]}, pivot: {f3(a["pivot"])} }},
      eye: {{ dir: {f3(P.EYE["dir"])}, rx: {P.EYE["rx"]}, ry: {P.EYE["ry"]} }},
      mouth: {f3(P.MOUTH)},
      cheek: {f3(P.CHEEK)},
      muzzle: {f3(P.MUZZLE)},
    }},
'''
c = P.COLORS
cat = f'''      {{
        id: "{P.ID}",
        name: "{P.NAME}",
        note: "{P.BLURB}",
        group: "friends",
        colors: [Me("{c["fur"]}"), Ae("{c["tips"]}"), Fe("{c["blush"]}"), Re("{c["eyes"]}"), Yt("Belly and muzzle", "{c["patch"]}")],
      }},
'''
open(os.path.join(OUT, "tama.entry.js"), "w").write(
    "// 1) Add to the Pn character array in fluffy-friends.js:\n" + entry +
    "\n// 2) Add to the _o catalogue array:\n" + cat +
    '\n// 3) Add "' + P.ID + '" to the Oe id list (and to FLUFFY_ORDER in src/characters/registry.ts).\n')
json.dump({"id": P.ID, "name": P.NAME, "type": "fluffy", "fluffy": P.ID, **P.MANIFEST,
           "states": {s: {} for s in ("startup", "idle", "listening", "thinking", "talking")}},
          open(os.path.join(OUT, "manifest.json"), "w"), indent=2)
v, f = sdf.surface_nets(sdf.field, P.LO, P.HI)
v = sdf.project(sdf.field, v)
ar, er = sdf.vertex_weights(v)
fr = frame.frame_of(v, er)
fr = {k: float(x) for k, x in fr.items()}
fr["footY_model"] = float(frame.foot_y(fr))
fr["footY_calibrated_on_mikan"] = fr["footY_model"] + 0.032
json.dump(fr, open(os.path.join(OUT, "frame.json"), "w"), indent=2)
print(fr)
