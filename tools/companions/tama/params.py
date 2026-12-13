"""Tama: one original Fluffy-style companion for Orb. Every number that defines the shape and the
colours lives here; sdf.py turns it into the same signed-distance field Orb's renderer evaluates,
build.py models it in Blender, and emit_orb.py writes the JavaScript entry for the renderer."""

NAME = "Tama"
ID = "tama"
BLURB = "A round little orb with a sprout tuft and tiny tilted ears."

# Bounding box the renderer samples (lo/hi in model units; the body is about 1 unit across).
LO = (-1.2, -1.14, -1.06)
HI = (1.2, 1.3, 1.1)

# Body: an egg-shaped ball, a roomy low belly, a leaning sprout tuft on top, two stubby feet.
BODY = (0.0, 0.0, 0.0, 0.92, 1.0, 0.9)          # cx, cy, cz, rx, ry, rz
BELLY = (0.0, -0.42, 0.0, 0.88, 0.56, 0.82)
BELLY_K = 0.3
TUFT = dict(x=0.05, y=1.02, z=0.0, r=(0.1, 0.21, 0.1), lean=0.34, k=0.2)   # leans to +x going up
FEET = dict(x=0.38, y=-0.86, z=0.32, r=(0.25, 0.17, 0.3), k=0.15)

# Ears: small, round, tilted out. `tilt` in radians.
EARS = dict(cx=0.56, cy=0.8, r=(0.15, 0.24, 0.1), tilt=0.5, k=0.12, pivot=(0.52, 0.7, -0.02), base_y=0.58)
ARMS = dict(at=(0.9, -0.28, 0.14), r=(0.15, 0.18, 0.14), k=0.09, pivot=(0.78, -0.26, 0.1))

# Face (directions from the body centre; x is mirrored for the second eye).
EYE = dict(dir=(0.30, 0.13, 0.94), rx=0.082, ry=0.112)
MOUTH = (0.0, -0.17, 1.0)
CHEEK = (0.54, -0.08, 0.84)
FEET_SHADOW = (0.38, 0.32)
MUZZLE = (0.0, -0.2, 1.0)   # pale muzzle blob (patch kind 1 colours it; no extra geometry)

# Colours (the renderer's own keys: fur, tips, blush, eyes, patch) and the patch kind
# (1 = pale belly and muzzle, 2 = stripes, 3 = inner ears).
COLORS = dict(fur="#4f9dff", tips="#d6e9ff", blush="#ff8fa3", eyes="#0b1020", patch="#f4f9ff")
PATCH_KIND = 1

# Sidekix manifest values. footY is a first estimate (see README.md): it is tuned on screen.
MANIFEST = dict(fluffySize=192, footY=0.832)   # computed by frame.py, calibrated on Mikan (0.792)
