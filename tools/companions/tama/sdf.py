"""The renderer's signed-distance maths (fluffy-friends.js: U, te, Yo) in numpy, the Tama field,
and a port of its surface-net mesher, so the Blender model is the shape Orb will actually draw."""
import numpy as np
import params as P


def U(x, y, z, rx, ry, rz):
    """Ellipsoid distance estimate (JS `U`)."""
    m, u, f = x / rx, y / ry, z / rz
    L = np.sqrt(m * m + u * u + f * f)
    p, s, g = m / rx, u / ry, f / rz
    Q = np.sqrt(p * p + s * s + g * g)
    return np.where(Q < 1e-9, -min(rx, ry, rz), L * (L - 1) / np.maximum(Q, 1e-9))


def te(a, b, k):
    """Polynomial smooth minimum (JS `te`)."""
    r = np.maximum(k - np.abs(a - b), 0) / k
    return np.minimum(a, b) - r * r * k * 0.25


def Yo(t, o, i, r, f):
    c = np.abs(t) - i
    m = o - r
    return c * np.cos(f) - m * np.sin(f), c * np.sin(f) + m * np.cos(f)


def body(x, y, z):
    bx, by, bz, rx, ry, rz = P.BODY
    r = U(x - bx, y - by, z - bz, rx, ry, rz)
    cx, cy, cz, rx, ry, rz = P.BELLY
    r = te(r, U(x - cx, y - cy, z - cz, rx, ry, rz), P.BELLY_K)
    t = P.TUFT
    r = te(r, U(x - t["x"] - t["lean"] * (y - t["y"]), y - t["y"], z - t["z"], *t["r"]), t["k"])
    f = P.FEET
    return te(r, U(np.abs(x) - f["x"], y - f["y"], z - f["z"], *f["r"]), f["k"])


def ears_f(x, y, z):
    e = P.EARS
    a, b = Yo(x, y, e["cx"], e["cy"], e["tilt"])
    return U(a, b, z + 0.0, *e["r"])


def field(x, y, z):
    """Body, ears and arms: what the renderer meshes (`_n` in the JS)."""
    r = te(body(x, y, z), ears_f(x, y, z), P.EARS["k"])
    a = P.ARMS
    arm = U(np.abs(x) - a["at"][0], y - a["at"][1], z - a["at"][2], *a["r"])
    return te(r, arm, a["k"])


def surface_nets(fn, lo, hi, h=0.036):
    """Naive surface nets, as in the renderer: one vertex per sign-changing cell, a quad per
    sign-changing edge. Returns (verts, faces) with consistent winding (outward)."""
    ax = [np.arange(lo[i], hi[i] + h * 0.5, h) for i in range(3)]
    X, Y, Z = np.meshgrid(ax[0], ax[1], ax[2], indexing="ij")
    F = fn(X, Y, Z)
    nx, ny, nz = F.shape
    ins = F < 0
    corner = lambda dx, dy, dz: ins[dx:nx - 1 + dx, dy:ny - 1 + dy, dz:nz - 1 + dz]
    cnt = sum(corner(a, b, c).astype(int) for a in (0, 1) for b in (0, 1) for c in (0, 1))
    active = (cnt > 0) & (cnt < 8)
    idx = -np.ones(active.shape, dtype=np.int64)
    ci = np.argwhere(active)
    idx[active] = np.arange(len(ci))
    acc = np.zeros((len(ci), 3))
    n = np.zeros(len(ci))
    offs = [(0, 0, 0), (1, 0, 0), (0, 1, 0), (1, 1, 0), (0, 0, 1), (1, 0, 1), (0, 1, 1), (1, 1, 1)]
    edges = [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)]
    vals = [F[o[0]:nx - 1 + o[0], o[1]:ny - 1 + o[1], o[2]:nz - 1 + o[2]][active] for o in offs]
    for a, b in edges:
        va, vb = vals[a], vals[b]
        cross = (va < 0) != (vb < 0)
        t = np.where(cross, va / np.where(cross, va - vb, 1), 0)
        for k in range(3):
            acc[:, k] += np.where(cross, offs[a][k] + (offs[b][k] - offs[a][k]) * t, 0)
        n += cross
    pos = ci + acc / np.maximum(n, 1)[:, None]
    verts = np.stack([lo[k] + pos[:, k] * h for k in range(3)], axis=1)
    faces = []
    I = lambda i, j, k: idx[i, j, k]
    # one quad per sign-changing grid edge, along x, y and z
    for axis in range(3):
        sl_a = [slice(None)] * 3
        sl_b = [slice(None)] * 3
        sl_a[axis] = slice(0, -1)
        sl_b[axis] = slice(1, None)
        ea, eb = ins[tuple(sl_a)], ins[tuple(sl_b)]
        for (i, j, k) in np.argwhere(ea != eb):
            # grid edge from (i,j,k) along `axis`; the four cells around it
            u, v = [(1, 2), (2, 0), (0, 1)][axis]
            base = [i, j, k]
            quad = []
            ok = True
            for du, dv in ((-1, -1), (0, -1), (0, 0), (-1, 0)):
                c = list(base)
                c[u] += du
                c[v] += dv
                if min(c) < 0 or c[0] >= idx.shape[0] or c[1] >= idx.shape[1] or c[2] >= idx.shape[2] or idx[c[0], c[1], c[2]] < 0:
                    ok = False
                    break
                quad.append(idx[c[0], c[1], c[2]])
            if not ok:
                continue
            flip = bool(ea[i, j, k]) ^ (axis == 1)
            q = quad[::-1] if flip else quad
            faces.append((q[0], q[1], q[2]))
            faces.append((q[0], q[2], q[3]))
    return verts, np.array(faces, dtype=np.int64)


def gradient(fn, p, e=1e-3):
    x, y, z = p[:, 0], p[:, 1], p[:, 2]
    return np.stack([(fn(x + e, y, z) - fn(x - e, y, z)), (fn(x, y + e, z) - fn(x, y - e, z)), (fn(x, y, z + e) - fn(x, y, z - e))], axis=1) / (2 * e)


def project(fn, v):
    """Pull vertices onto the true surface (two Newton steps, as the renderer does)."""
    for _ in range(2):
        g = gradient(fn, v)
        d = fn(v[:, 0], v[:, 1], v[:, 2])
        v = v - g * (d / np.maximum((g * g).sum(1), 1e-9))[:, None]
    return v


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def vertex_weights(v):
    """The renderer's per-vertex ear and arm weights (the `ext` and `ear` attributes)."""
    b = body(v[:, 0], v[:, 1], v[:, 2])
    a = np.clip(b / 0.16, 0, 1) * smoothstep(-0.85, -0.55, v[:, 1]) * (1 - smoothstep(0.2, 0.42, v[:, 1])) * (np.abs(v[:, 0]) > 0.55)
    e = np.clip(b / 0.14, 0, 1) * smoothstep(P.EARS["base_y"] - 0.08, P.EARS["base_y"] + 0.08, v[:, 1])
    return a, e


def surface_point(fn, d):
    """First point along direction d from the origin where the field goes negative (JS `Ut`)."""
    d = np.asarray(d, float)
    i, r = 2.2, 2.2
    while r > 0 and fn(*(d * r)) > 0:
        i = r
        r -= 0.02
    for _ in range(20):
        m = (r + i) / 2
        if fn(*(d * m)) > 0:
            i = m
        else:
            r = m
    f = (r + i) / 2
    return d * f
