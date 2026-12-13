# Tama (original companion art, owned by arty778800)

Tama is an original fluffy companion added in v0.8.31. It is drawn by Sidekix's own fur renderer
(`src/characters/fur/`, since v0.8.32). Tama's shape, colours
and face placement are original art owned by arty778800. See `THIRD_PARTY.md`.

Every number that defines Tama lives in `params.py`. The other scripts turn those numbers into:

- `sdf.py`: the renderer's signed-distance maths (`U`, `te`, `Yo`), the surface-nets mesher and the per-vertex weights, in numpy.
- `frame.py`: Sidekix's camera framing, used to estimate the manifest `footY`.
- `emit_orb.py`: writes `orb/` with the JavaScript entry for the renderer, `manifest.json` and `frame.json`. The entry in the app is this output.
- `build.py`: a Blender build that models the same shape, adds hair-strand fur for previews, and writes `tama_front.png`, `tama_three_quarter.png`, `tama_ball.png` and `tama.glb` here. Sidekix does not load the `.glb`; it is a reference asset.

```
python3 emit_orb.py
blender -b --python build.py      # Blender 4.x with numpy
```

To change Tama, edit `params.py`, re-run `emit_orb.py`, and update the `tama` entry in `src/characters/fur/characters.ts` to match (the emitted JS uses the old runtime's helper names).
