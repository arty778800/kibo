"""Orb's camera framing (fluffy-friends.js render fn) so manifest footY can be computed, not guessed."""
import numpy as np
import sdf


def frame_of(verts, ext_ear):
    """floor/top/side/area as the JS mesher measures them (area = 0.05 grid cells covered by
    vertices whose ear weight is under 0.3)."""
    floor, top = verts[:, 1].min(), verts[:, 1].max()
    side = np.abs(verts[:, 0]).max()
    sel = verts[ext_ear < 0.3]
    cells = {(int(np.floor((x - verts[:, 0].min()) / 0.05)), int(np.floor((y - floor) / 0.05))) for x, y, _ in sel}
    return dict(floor=floor, top=top, side=side, area=len(cells) * 0.05 * 0.05)


def foot_y(fr):
    cy = (fr["floor"] + fr["top"]) / 2 + 0.07
    r = np.sqrt(fr["area"] / np.pi)
    halfW = fr["side"] + 0.22
    W = 28 * np.pi / 180
    tn = np.tan(W / 2)
    go = max(1.86 * r * 1.0, halfW * 1.12) / tn          # square canvas, size 1, zoom 1
    bo = np.array([0, cy, 0.0])
    eye = np.array([0, cy + go * 0.12, go])
    f = (bo - eye) / np.linalg.norm(bo - eye)
    up = np.cross(np.cross(f, [0, 1, 0]), f)
    up /= np.linalg.norm(up)
    p = np.array([0, fr["floor"], 0.0]) - eye
    ndc = (p @ up) / ((p @ f) * tn)
    return 0.5 - 0.5 * ndc
