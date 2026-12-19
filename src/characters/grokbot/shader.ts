// Grok Bot 3D: a satin-black sphere ray-marched as a sphere whose surface is sculpted by a
// height field (brow ridges, forehead pinch folds, under-eye cheek mounds). Normals come from
// finite differences of the displaced surface, so the ridges catch satin highlights and cast
// soft shading like folds moulded into the skin. The white eyes are drawn in face space on the
// sphere, so they curve and turn with the head.

export const VERT = `
attribute vec2 aPos;
void main() { gl_Position = vec4(aPos, 0.0, 1.0); }
`;

export const FRAG = `
precision highp float;
uniform vec2 uRes;
uniform float uRadius;     // sphere radius in half-canvas units
uniform vec3 uTurn;        // yaw, pitch, roll (radians)
uniform vec4 uSquash;      // body scale x, y; eye scale x, y
uniform vec4 uBrow;        // lift L, lift R (+: raised), furrow (inner ends down), pinch folds
uniform float uCheek;      // under-eye cheek push-up
uniform vec4 uEye;         // open (0 shut .. 1 normal .. >1 wide), happy crescents, gaze x, gaze y
uniform vec2 uEyeShape;    // eye half width, half height (face units)
uniform vec3 uGlow;        // rim tint
uniform float uGlowAmt;

const float R = 1.0;

mat3 rotY(float a) { float c = cos(a), s = sin(a); return mat3(c, 0.0, -s, 0.0, 1.0, 0.0, s, 0.0, c); }
mat3 rotX(float a) { float c = cos(a), s = sin(a); return mat3(1.0, 0.0, 0.0, 0.0, c, s, 0.0, -s, c); }
mat3 rotZ(float a) { float c = cos(a), s = sin(a); return mat3(c, s, 0.0, -s, c, 0.0, 0.0, 0.0, 1.0); }

float g1(float x, float w) { float t = x / w; return exp(-t * t); }

// One brow ridge on side s (-1 left, +1 right). inner > 0 toward the nose.
float browRidge(vec2 q, float s, float lift, float furrow, out float under) {
  float bx = q.x * s;               // 0 at the middle, + toward this side
  float inner = 0.40 - bx;          // + toward the inner end
  float arch = 0.034 * (1.0 - pow((bx - 0.25) / 0.24, 2.0));
  float by = 0.255 + arch + 0.075 * lift;
  by -= 0.070 * furrow * smoothstep(-0.10, 0.17, inner);
  by += 0.022 * furrow * smoothstep(0.0, 0.20, -inner);
  // gentle outward slant at rest
  by -= 0.018 * bx;
  float d = q.y - by;
  float span = smoothstep(-0.02, 0.15, bx) * (1.0 - smoothstep(0.38, 0.52, bx));
  float amp = 0.030 + 0.014 * max(lift, 0.0) + 0.010 * furrow;
  float ridge = g1(d, 0.115) * span * amp;
  // the soft hollow just under the ridge, over the eye
  under = g1(d + 0.085, 0.040) * span;
  return ridge;
}

float height(vec2 q) {
  float uL, uR;
  float h = browRidge(q, -1.0, uBrow.x, uBrow.z, uL) + browRidge(q, 1.0, uBrow.y, uBrow.z, uR);
  
  float pinch = uBrow.w;
  // vertical pinch folds between the brows
  float fy = smoothstep(0.20, 0.30, q.y) * (1.0 - smoothstep(0.46, 0.60, q.y));
  h -= 0.020 * pinch * g1(q.x, 0.022) * fy;
  h += 0.013 * pinch * (g1(q.x - 0.050, 0.026) + g1(q.x + 0.050, 0.026)) * fy;
  // forehead creases that follow a surprised raise
  float raise = max(0.0, 0.5 * (uBrow.x + uBrow.y));
  float cy = q.y - 0.50 - 0.05 * (1.0 - pow(q.x / 0.5, 2.0));
  h -= 0.009 * raise * g1(cy, 0.022) * (1.0 - smoothstep(0.25, 0.50, abs(q.x)));
  h -= 0.006 * raise * g1(cy - 0.085, 0.020) * (1.0 - smoothstep(0.18, 0.40, abs(q.x)));
  // cheek mounds under the eyes
  for (int i = 0; i < 2; i++) {
    float s = i == 0 ? -1.0 : 1.0;
    vec2 c = q - vec2(s * 0.225, -0.165);
    h += 0.032 * uCheek * exp(-(c.x * c.x) / 0.030 - (c.y * c.y) / 0.0075);
  }
  return h;
}

float surf(vec3 d) {
  float l = length(d.xy);
  vec2 q = l > 1e-5 ? d.xy * (asin(clamp(l, 0.0, 1.0)) / l) : vec2(0.0);
  return R + height(q) * smoothstep(-0.15, 0.35, d.z);
}

float sdRoundBox(vec2 p, vec2 b, float r) {
  vec2 d = abs(p) - b + r;
  return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0) - r;
}

// Eye mask in face units. s = side.
float eyeMask(vec2 q, float s, float aa) {
  vec2 e = q - vec2(s * 0.225 + uEye.z, 0.015 + uEye.w);
  e /= uSquash.zw;
  float open = max(uEye.x, 0.04);
  float w = uEyeShape.x, h = uEyeShape.y * open;
  float hh = max(h, 0.014);
  float pill = sdRoundBox(e, vec2(w, hh), min(w, hh));
  // happy crescent: an upward arch
  vec2 c = e - vec2(0.0, -0.035);
  float ring = abs(length(c) - 0.105) - 0.036;
  float arch = max(ring, -c.y - 0.012);
  float d = mix(pill, arch, clamp(uEye.y, 0.0, 1.0));
  return 1.0 - smoothstep(-aa, aa, d);
}

void main() {
  vec2 p = (gl_FragCoord.xy - 0.5 * uRes) / (0.5 * uRes.y);
  p /= uRadius;
  p /= uSquash.xy;
  float px = 1.0 / (0.5 * uRes.y * uRadius);   // pixel size in sphere units

  mat3 M = rotZ(uTurn.z) * rotY(uTurn.x) * rotX(uTurn.y); // face -> view
  mat3 Mi = mat3(M[0][0], M[1][0], M[2][0], M[0][1], M[1][1], M[2][1], M[0][2], M[1][2], M[2][2]);

  float r2 = dot(p, p);
  // outside the silhouette: only a faint rim glow
  if (r2 > 1.0 + 4.0 * px) {
    float o = sqrt(r2) - 1.0;
    float a = uGlowAmt * 0.55 * exp(-o * 22.0) * (1.0 - smoothstep(0.10, 0.16, o));
    gl_FragColor = vec4(uGlow * a, a);
    return;
  }

  // march the ray (orthographic, from +z) against the displaced sphere
  float rmax = R + 0.075;
  float z = sqrt(max(rmax * rmax - r2 * R * R, 0.0)) + 0.02;
  float prevF = 1.0;
  float prevZ = z;
  bool hit = false;
  vec3 hp = vec3(0.0);
  for (int i = 0; i < 40; i++) {
    vec3 pos = vec3(p * R, z);
    float f = length(pos) - surf(Mi * pos);
    if (f <= 0.0) {
      float t = prevF / max(prevF - f, 1e-6);
      hp = vec3(p * R, mix(prevZ, z, t));
      hit = true;
      break;
    }
    prevF = f;
    prevZ = z;
    z -= max(f * 0.8, 0.004);
    if (z < -0.2) break;
  }
  float cover = 1.0 - smoothstep(1.0 - 1.2 * px, 1.0 + 1.2 * px, sqrt(r2));
  if (!hit) {
    gl_FragColor = vec4(0.0);
    return;
  }

  // normal by finite differences of the displaced surface
  float eps = 0.006;
  vec3 n = normalize(vec3(
    (length(hp + vec3(eps, 0.0, 0.0)) - surf(Mi * (hp + vec3(eps, 0.0, 0.0)))) - (length(hp - vec3(eps, 0.0, 0.0)) - surf(Mi * (hp - vec3(eps, 0.0, 0.0)))),
    (length(hp + vec3(0.0, eps, 0.0)) - surf(Mi * (hp + vec3(0.0, eps, 0.0)))) - (length(hp - vec3(0.0, eps, 0.0)) - surf(Mi * (hp - vec3(0.0, eps, 0.0)))),
    (length(hp + vec3(0.0, 0.0, eps)) - surf(Mi * (hp + vec3(0.0, 0.0, eps)))) - (length(hp - vec3(0.0, 0.0, eps)) - surf(Mi * (hp - vec3(0.0, 0.0, eps))))
  ));
  // fall back to the smooth normal if the difference degenerates
  if (dot(n, n) < 0.5) n = normalize(hp);
  vec3 ns = normalize(hp); // smooth sphere normal: keeps the satin catch-light round

  vec3 V = vec3(0.0, 0.0, 1.0);
  vec3 L = normalize(vec3(-0.42, 0.62, 0.66));
  vec3 H = normalize(L + V);
  float ndl = max(dot(n, L), 0.0);
  vec3 base = vec3(0.006, 0.006, 0.0075);
  // satin: mostly broad diffuse form, a soft sheen, and a small catch-light
  float sheen = pow(max(dot(n, H), 0.0), 9.0) * 0.20;
  float glint = pow(max(dot(ns, normalize(normalize(vec3(-0.55, 0.70, 0.50)) + V)), 0.0), 160.0) * 0.42;
  float fres = pow(1.0 - max(dot(n, V), 0.0), 3.0);
  float rim = fres * (0.08 + 0.18 * max(dot(n, normalize(vec3(0.6, 0.4, 0.2))), 0.0));
  // ambient occlusion in the valleys: creases facing into a fold darken softly
  float nds = max(dot(ns, L), 0.0);
  float dn = ndl - nds;
  float relief = clamp(1.0 + (dn > 0.0 ? 7.0 : 2.6) * dn, 0.30, 2.6);
  vec3 col = base * (0.25 + 0.75 * nds) * 1.7 * relief + vec3(sheen * (0.35 + 0.65 * ndl) * relief + glint + rim);
  col += uGlow * uGlowAmt * fres * 1.4;

  // eyes, mapped on the face
  vec3 f = Mi * normalize(hp);
  float l = length(f.xy);
  vec2 q = l > 1e-5 ? f.xy * (asin(clamp(l, 0.0, 1.0)) / l) : vec2(0.0);
  float aa = px * 0.9;
  float eye = max(eyeMask(q, -1.0, aa), eyeMask(q, 1.0, aa)) * smoothstep(-0.1, 0.25, f.z);
  // eyes are lit a touch by the surface so they sit in it, still crisp white
  vec3 eyeCol = vec3(0.97, 0.975, 1.0) * (0.90 + 0.10 * ndl);
  col = mix(col, eyeCol, eye);

  col = pow(clamp(col, 0.0, 1.0), vec3(1.0 / 2.2));
  gl_FragColor = vec4(col * cover, cover);
}
`;
