"""Tama, built in Blender from the same SDF Orb's renderer evaluates.

    blender -b --python build.py

Writes into this folder: tama_front.png, tama_three_quarter.png, tama_ball.png (1024 px previews,
fur approximated with ~140k Cycles hair strands), tama.glb (body with a "Ball" morph target, eyes,
highlights, mouth; vertex colours carry fur, belly/muzzle and blush), and orb/ (the renderer files).
Orb space is y-up with +z toward the viewer; Blender space is z-up, so (x, y, z) -> (x, -z, y).
"""
import os, sys, math
import numpy as np
import bpy, bmesh
from mathutils import Vector, Matrix

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import params as P, sdf, frame

SAMPLES = int(os.environ.get("TAMA_SAMPLES", "64"))
STRANDS = int(os.environ.get("TAMA_STRANDS", "200000"))
RES = 1024
rng = np.random.default_rng(7)


def hex_lin(h):
    h = h.lstrip("#")
    c = [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return np.array([x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c])


def B(p):  # orb -> blender
    p = np.asarray(p, float)
    return np.stack([p[..., 0], -p[..., 2], p[..., 1]], axis=-1)


def norm(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


# ---------------------------------------------------------------- geometry (orb space)
verts, faces = sdf.surface_nets(sdf.field, P.LO, P.HI)
verts = sdf.project(sdf.field, verts)
nor = norm(sdf.gradient(sdf.field, verts))
arm_w, ear_w = sdf.vertex_weights(verts)
floor_y = verts[:, 1].min()
# ball morph exactly as the prep shader does it: centroid + mean radius of the non-appendage vertices
core = (arm_w <= 1e-6) & (ear_w <= 1e-6)
C = verts[core].mean(0)
R = max(0.25, np.linalg.norm(verts[core] - C, axis=1).mean())
ball_verts = C + norm(verts - C) * R
ball_verts[:, 1] += (floor_y + R) - C[1]
ball_nor = norm(ball_verts - (C + np.array([0, (floor_y + R) - C[1], 0])))

# ---------------------------------------------------------------- colours (the shader's patch + blush maths)
fur, tips, blush_c, patch_c = (hex_lin(P.COLORS[k]) for k in ("fur", "tips", "blush", "patch"))
sp = lambda d: sdf.surface_point(sdf.field, d)
muzzle_p, cheekR, cheekL = sp(P.MUZZLE), sp(P.CHEEK), sp((-P.CHEEK[0], P.CHEEK[1], P.CHEEK[2]))


def shade(pos, n):
    belly = np.exp(-(pos[:, 0] ** 2 / 0.2 + (pos[:, 1] + 0.45) ** 2 / 0.16)) * sdf.smoothstep(0.2, 0.6, n[:, 2])
    dm = ((pos - muzzle_p) ** 2).sum(1)
    k = np.clip(np.exp(-dm / 0.06) * 1.3 + belly, 0, 1) * 0.92
    col = fur[None] * (1 - k[:, None]) + patch_c[None] * k[:, None]
    bl = np.exp(-((pos - cheekL) ** 2).sum(1) / 0.02) + np.exp(-((pos - cheekR) ** 2).sum(1) / 0.02)
    kb = (np.clip(bl, 0, 1) * 0.78)[:, None]
    return col * (1 - kb) + blush_c[None] * kb


vcol = shade(verts, nor)

# ---------------------------------------------------------------- scene
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
rig = bpy.data.objects.new("tama_rig", None)
scene.collection.objects.link(rig)


def link(o, parent=rig):
    scene.collection.objects.link(o)
    o.parent = parent
    return o


mesh = bpy.data.meshes.new("tama_body")
mesh.from_pydata(B(verts).tolist(), [], faces.tolist())
mesh.update()
bm = bmesh.new()
bm.from_mesh(mesh)
bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
bm.to_mesh(mesh)
bm.free()
mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
ca = mesh.color_attributes.new("Col", "FLOAT_COLOR", "POINT")
ca.data.foreach_set("color", np.hstack([vcol, np.ones((len(vcol), 1))]).ravel())
body = link(bpy.data.objects.new("tama_body", mesh))
body.shape_key_add(name="Basis")
sk = body.shape_key_add(name="Ball")
for i, p in enumerate(B(ball_verts)):
    sk.data[i].co = p
sk.value = 0.0


def mat(name, color, rough=0.5, emit=None, spec=0.5):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Specular IOR Level"].default_value = spec
    if emit:
        b.inputs["Emission Color"].default_value = (*emit, 1)
        b.inputs["Emission Strength"].default_value = 2.0
    return m


bm_ = bpy.data.materials.new("tama_skin")
bm_.use_nodes = True
nt = bm_.node_tree
vc = nt.nodes.new("ShaderNodeVertexColor")
vc.layer_name = "Col"
pb = nt.nodes["Principled BSDF"]
pb.inputs["Roughness"].default_value = 0.95
nt.links.new(vc.outputs["Color"], pb.inputs["Base Color"])
mesh.materials.append(bm_)

# face features: eyes, highlights and mouth sit on the SDF surface, like the renderer's instanced solids
eye_mat = mat("tama_eye", hex_lin(P.COLORS["eyes"]), rough=0.12, spec=0.8)
hl_mat = mat("tama_highlight", (1, 1, 1), rough=0.3, emit=(1, 1, 1))
face_parts, eye_spots = [], []


def frame_at(d):
    p = sp(d)
    n = norm(sdf.gradient(sdf.field, p[None]))[0]
    up = np.array([0, 1.0, 0])
    t = norm(up - n * (up @ n))
    x = np.cross(t, n)
    return p, n, np.stack([x, t, n], axis=1)  # columns: local x, y, z in orb space


def add_sphere(name, p, n, M, scale, material):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=32, ring_count=16, radius=1)
    o = bpy.context.active_object
    bpy.context.collection.objects.unlink(o)
    o.name = name
    o.data.polygons.foreach_set("use_smooth", [True] * len(o.data.polygons))
    o.data.materials.append(material)
    Mb = np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float) @ M  # to blender axes
    mat4 = Matrix.Translation(Vector(B(p + n * 0.012))) @ Matrix(Mb.tolist()).to_4x4() @ Matrix.Diagonal(Vector((*scale, 1)))
    o.matrix_world = mat4
    link(o)
    o.matrix_parent_inverse = Matrix.Identity(4)
    o.matrix_basis = mat4
    face_parts.append(o)
    return o


E_ = P.EYE
for sx in (1, -1):
    d = (sx * E_["dir"][0], E_["dir"][1], E_["dir"][2])
    p, n, M = frame_at(d)
    eye_spots.append(p)
    add_sphere("eye%+d" % sx, p, n, M, (E_["rx"] * 1.12, E_["ry"] * 1.12, 0.05), eye_mat)
    hp = p + M[:, 0] * E_["rx"] * 0.3 + M[:, 1] * E_["ry"] * 0.42
    add_sphere("hl_big%+d" % sx, hp, n, M, (0.026, 0.026, 0.02), hl_mat)
    hp2 = p - M[:, 0] * E_["rx"] * 0.38 - M[:, 1] * E_["ry"] * 0.5
    add_sphere("hl_small%+d" % sx, hp2, n, M, (0.012, 0.012, 0.01), hl_mat)

mp = [(x, P.MOUTH[1] - 0.012 + 0.05 * (x / 0.1) ** 2, 1.0) for x in np.linspace(-0.1, 0.1, 11)]
mpts = []
for d in mp:
    p = sp(d)
    n = norm(sdf.gradient(sdf.field, p[None]))[0]
    mpts.append(B(p + n * 0.012))
cu = bpy.data.curves.new("tama_mouth", "CURVE")
cu.dimensions = "3D"
cu.bevel_depth = 0.011
cu.bevel_resolution = 3
cu.use_fill_caps = True
spl = cu.splines.new("POLY")
spl.points.add(len(mpts) - 1)
for pt, q in zip(spl.points, mpts):
    pt.co = (*q, 1)
cu.materials.append(eye_mat)
mouth = link(bpy.data.objects.new("tama_mouth", cu))
face_parts.append(mouth)
mouth_spots = [sp(d) for d in mp]

# ---------------------------------------------------------------- fur: hair curves rooted on the surface
def make_fur(name, v, n, grav, face_spots):
    tri = faces
    a, b_, c = v[tri[:, 0]], v[tri[:, 1]], v[tri[:, 2]]
    area = np.linalg.norm(np.cross(b_ - a, c - a), axis=1)
    ti = rng.choice(len(tri), STRANDS, p=area / area.sum()) if name == "fur_a" else T_IDX
    return ti


T_IDX = None
a_, b_, c_ = verts[faces[:, 0]], verts[faces[:, 1]], verts[faces[:, 2]]
area = np.linalg.norm(np.cross(b_ - a_, c_ - a_), axis=1)
T_IDX = rng.choice(len(faces), STRANDS, p=area / area.sum())
r1, r2 = rng.random(STRANDS), rng.random(STRANDS)
flip = r1 + r2 > 1
r1[flip], r2[flip] = 1 - r1[flip], 1 - r2[flip]
BARY = np.stack([1 - r1 - r2, r1, r2], axis=1)
LEN = rng.uniform(0.7, 1.15, STRANDS)
SIDE = rng.normal(0, 1, (STRANDS, 3))
HAIR_COL_T = rng.uniform(0.85, 1.1, STRANDS)


def make_fur(name, V, N, pose_grav):
    t = faces[T_IDX]
    root = (V[t] * BARY[:, :, None]).sum(1)
    n = norm((N[t] * BARY[:, :, None]).sum(1))
    # shorter fur around the face features so eyes and mouth read
    L = 0.085 * LEN
    if name == "fur":
        for s_, r_ in [(e, 0.17) for e in eye_spots] + [(m, 0.06) for m in mouth_spots]:
            d = np.linalg.norm(root - s_, axis=1)
            L = L * (1 - 0.8 * np.exp(-(d / r_) ** 2))
    col = shade((root if name == "fur" else verts[faces[T_IDX]].__mul__(BARY[:, :, None]).sum(1)), nor[faces[T_IDX]].__mul__(BARY[:, :, None]).sum(1))
    col = col * HAIR_COL_T[:, None]
    npt = 5
    s = np.linspace(0, 1, npt)[None, :, None]
    side = norm(SIDE - n * (SIDE * n).sum(1, keepdims=True))
    dirn = norm(n + np.array([0, -pose_grav, 0]) * 1.0 + side * 0.25)
    pts = root[:, None, :] + dirn[:, None, :] * (L[:, None, None] * s) + side[:, None, :] * (0.012 * L[:, None, None] / 0.085) * (s ** 2) \
        - np.array([0, 1.0, 0]) * (0.02 * s ** 2) * (L[:, None, None] / 0.085)
    pts = B(pts)
    cuv = bpy.data.hair_curves.new(name)
    cuv.add_curves([npt] * STRANDS)
    cuv.points.foreach_set("position", pts.reshape(-1).astype(np.float32))
    rad = np.tile(0.0042 * (1 - 0.85 * np.linspace(0, 1, npt)), STRANDS).astype(np.float32)
    try:
        cuv.attributes["radius"].data.foreach_set("value", rad)
    except Exception:
        ra = cuv.attributes.new("radius", "FLOAT", "POINT")
        ra.data.foreach_set("value", rad)
    at = cuv.attributes.new("fcol", "FLOAT_COLOR", "CURVE")
    at.data.foreach_set("color", np.hstack([col, np.ones((STRANDS, 1))]).ravel().astype(np.float32))
    o = bpy.data.objects.new(name, cuv)
    link(o)
    hm = bpy.data.materials.new("fur_" + name)
    hm.use_nodes = True
    nt = hm.node_tree
    for nd in list(nt.nodes):
        nt.nodes.remove(nd)
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    attr = nt.nodes.new("ShaderNodeAttribute")
    attr.attribute_type = "GEOMETRY"
    attr.attribute_name = "fcol"
    hi = nt.nodes.new("ShaderNodeHairInfo")
    mix = nt.nodes.new("ShaderNodeMix")
    mix.data_type = "RGBA"
    mix.inputs[6].default_value = (1, 1, 1, 1)
    tipc = nt.nodes.new("ShaderNodeRGB")
    tipc.outputs[0].default_value = (*tips, 1)
    shade_n = nt.nodes.new("ShaderNodeMath")
    shade_n.operation = "MULTIPLY_ADD"
    shade_n.inputs[1].default_value = 0.5
    shade_n.inputs[2].default_value = 0.5
    mul = nt.nodes.new("ShaderNodeMix")
    mul.data_type = "RGBA"
    mul.blend_type = "MULTIPLY"
    mul.inputs[0].default_value = 1.0
    # root colour -> tip colour (tips are lighter, as in the renderer) with a little root darkening
    tmix = nt.nodes.new("ShaderNodeMix")
    tmix.data_type = "RGBA"
    tmath = nt.nodes.new("ShaderNodeMath")
    tmath.operation = "MULTIPLY"
    tmath.inputs[1].default_value = 0.55
    nt.links.new(hi.outputs["Intercept"], tmath.inputs[0])
    nt.links.new(tmath.outputs[0], tmix.inputs[0])
    nt.links.new(attr.outputs["Color"], tmix.inputs[6])
    nt.links.new(tipc.outputs[0], tmix.inputs[7])
    nt.links.new(hi.outputs["Intercept"], shade_n.inputs[0])
    nt.links.new(tmix.outputs[2], mul.inputs[6])
    sv = nt.nodes.new("ShaderNodeCombineColor")
    for i in range(3):
        nt.links.new(shade_n.outputs[0], sv.inputs[i])
    nt.links.new(sv.outputs[0], mul.inputs[7])
    nt.links.new(mul.outputs[2], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.85
    bsdf.inputs["Sheen Weight"].default_value = 0.6
    bsdf.inputs["Sheen Roughness"].default_value = 0.4
    nt.links.new(bsdf.outputs[0], out.inputs[0])
    cuv.materials.append(hm)
    return o


fur_n = make_fur("fur", verts, nor, 0.25)
fur_b = make_fur("fur_ball", ball_verts, ball_nor, 0.0)

# ground and lights
floor_b = B([0, floor_y, 0])[2]
bpy.ops.mesh.primitive_plane_add(size=30, location=(0, 0, floor_b - 0.005))
gp = bpy.context.active_object
gp.is_shadow_catcher = True
world = bpy.data.worlds.new("w")
scene.world = world
world.use_nodes = True
wb = world.node_tree.nodes["Background"]
wb.inputs[0].default_value = (*hex_lin("#eaf0f8"), 1)
wb.inputs[1].default_value = 1.0


def light(name, loc, energy, size, color=(1, 1, 1)):
    ld = bpy.data.lights.new(name, "AREA")
    ld.energy, ld.size, ld.color = energy, size, color
    o = bpy.data.objects.new(name, ld)
    scene.collection.objects.link(o)
    o.location = loc
    c = o.constraints.new("TRACK_TO")
    c.target = aim
    c.track_axis, c.up_axis = "TRACK_NEGATIVE_Z", "UP_Y"


fr = frame.frame_of(verts, ear_w)
cy = (fr["floor"] + fr["top"]) / 2 + 0.07
aim = bpy.data.objects.new("aim", None)
scene.collection.objects.link(aim)
aim.location = B([0, cy, 0])
light("key", (-2.6, -3.2, 3.6), 520, 3.0, (1.0, 0.97, 0.93))
light("fill", (3.2, -2.4, 1.4), 160, 4.0, (0.9, 0.95, 1.0))
light("rim", (1.0, 3.5, 3.2), 260, 2.5)

# camera: Sidekix's own (28 degree fov, slightly above, looking at the frame centre)
tn = math.tan(math.radians(14))
go = max(1.86 * math.sqrt(fr["area"] / math.pi), (fr["side"] + 0.22) * 1.12) / tn
cam_d = bpy.data.cameras.new("cam")
cam_d.angle = math.radians(28)
cam = bpy.data.objects.new("cam", cam_d)
scene.collection.objects.link(cam)
cam.location = B([0, cy + go * 0.12, go])
ct = cam.constraints.new("TRACK_TO")
ct.target = aim
ct.track_axis, ct.up_axis = "TRACK_NEGATIVE_Z", "UP_Y"
scene.camera = cam

scene.render.engine = "CYCLES"
scene.cycles.device = "CPU"
scene.cycles.samples = SAMPLES
scene.cycles.use_denoising = True
scene.cycles.max_bounces = 4
scene.render.resolution_x = scene.render.resolution_y = RES
scene.render.resolution_percentage = 100
scene.render.film_transparent = False
scene.view_settings.view_transform = "Standard"
scene.render.threads_mode = "AUTO"
try:
    scene.cycles_curves.shape = "THICK"
    scene.cycles_curves.subdivisions = 2
except Exception:
    pass


def pose(ball, yaw):
    sk.value = 1.0 if ball else 0.0
    fur_n.hide_render = bool(ball)
    fur_b.hide_render = not ball
    for o in face_parts:
        o.hide_render = bool(ball)
    rig.rotation_euler = (0, 0, math.radians(yaw))
    # keep the ball under the same pivot as the standing pose, so only yaw turns it
    bpy.context.view_layer.update()


def render(name):
    scene.render.filepath = os.path.join(HERE, name)
    bpy.ops.render.render(write_still=True)
    print("rendered", name, flush=True)


# GLB first (before hiding anything): body + morph, eyes, highlights, mouth
pose(False, 0)
bpy.ops.object.select_all(action="DESELECT")
for o in [body] + face_parts:
    o.select_set(True)
bpy.context.view_layer.objects.active = body
rig.select_set(True)
fur_n.hide_viewport = fur_b.hide_viewport = True
bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "tama.glb"), export_format="GLB", use_selection=True,
                          export_morph=True, export_apply=False, export_yup=True, export_cameras=False,
                          export_lights=False, export_vertex_color="ACTIVE" if "export_vertex_color" in
                          bpy.ops.export_scene.gltf.get_rna_type().properties else "MATERIAL")
fur_n.hide_viewport = fur_b.hide_viewport = False

pose(False, 0)
render("tama_front.png")
pose(False, -38)
render("tama_three_quarter.png")
pose(True, -20)
render("tama_ball.png")
