// GLSL for Kibo's companions: stacked shells drawn in one instanced call (shell 0 is the skin), and small
// quads for the face. Written for Kibo (shell texturing is the standard public technique).

export const FUR_VS = `#version 300 es
precision highp float;
layout(location=0) in vec3 aPos;
layout(location=1) in vec3 aNor;
layout(location=2) in vec4 aW;
layout(location=3) in float aOcc;
uniform mat4 uVP, uModel;
uniform float uLayers, uLen, uGrav, uMess, uTime;
uniform vec4 uArm;      // left arm, right arm, ears out, ears back (radians)
uniform vec3 uArmPivot, uEarPivot;
uniform vec4 uBall;     // amount, radius, roll angle, unused
uniform vec3 uBallC, uBallO;
uniform vec4 uFinger;   // model-space point, strength
uniform vec4 uPoke;     // model-space point, age in seconds (negative: none)
uniform vec4 uFace[4];  // eyes, mouth, nose: model-space point, radius of shorter fur
out vec3 vRest; out vec3 vRestN; out vec3 vN; out vec3 vWorld; out vec2 vEar; out float vH; out float vOcc;

vec3 rotZ(vec3 p, float a) { float c = cos(a), s = sin(a); return vec3(c*p.x - s*p.y, s*p.x + c*p.y, p.z); }
vec3 rotX(vec3 p, float a) { float c = cos(a), s = sin(a); return vec3(p.x, c*p.y - s*p.z, s*p.y + c*p.z); }
float hash13(vec3 p) { p = fract(p * 0.1031); p += dot(p, p.zyx + 31.32); return fract((p.x + p.y) * p.z); }

void main() {
  vec3 p = aPos, n = aNor;
  float side = aPos.x < 0.0 ? -1.0 : 1.0;
  float arm = aW.x + aW.y;
  if (arm > 0.0) {
    vec3 pv = vec3(side * uArmPivot.x, uArmPivot.yz);
    float a = (side > 0.0 ? uArm.y : -uArm.x) * arm;
    p = rotZ(p - pv, a) + pv; n = rotZ(n, a);
  }
  float ear = aW.z + aW.w;
  if (ear > 0.0) {
    vec3 pv = vec3(side * uEarPivot.x, uEarPivot.yz);
    float a = -side * uArm.z * ear, b = -uArm.w * ear;
    p = rotX(rotZ(p - pv, a), b) + pv; n = rotX(rotZ(n, a), b);
  }
  if (uBall.x > 0.001) {
    float app = max(arm, ear);
    vec3 dir = normalize(aPos - uBallC + vec3(0.0, 1e-4, 0.0));
    float w = mix(uBall.x, clamp(uBall.x * 1.7, 0.0, 1.0), app);
    w = w * w * (3.0 - 2.0 * w);
    float r = smoothstep(0.85, 1.0, uBall.x) * uBall.z;
    vec3 rd = rotZ(dir, r);
    p = mix(p, uBallO + rd * uBall.y, w);
    n = normalize(mix(n, rd, w));
  }
  float h = float(gl_InstanceID) / (uLayers - 1.0);
  float len = uLen * (0.7 + 0.3 * aOcc);
  for (int i = 0; i < 4; i++) {
    vec3 d = aPos - uFace[i].xyz;
    len *= 1.0 - 0.72 * exp(-dot(d, d) / max(uFace[i].w * uFace[i].w, 1e-5));
  }
  vec3 off = n * len * h;
  off.y -= uGrav * len * 0.55 * h * h;
  vec3 j = vec3(hash13(aPos * 91.0), hash13(aPos * 57.0 + 3.0), hash13(aPos * 33.0 + 7.0)) - 0.5;
  off += j * uMess * len * 0.9 * h * h;
  if (uFinger.w > 0.001) {
    vec3 a = p - uFinger.xyz;
    float k = uFinger.w * exp(-dot(a, a) / 0.035);
    vec3 t = a - n * dot(a, n);
    off += (normalize(t + 1e-4) * 1.3 - n * 0.6) * len * h * k;
  }
  if (uPoke.w >= 0.0) {
    vec3 a = p - uPoke.xyz;
    float k = exp(-dot(a, a) / 0.05) * exp(-uPoke.w * 3.0);
    p -= n * 0.06 * k * cos(uPoke.w * 14.0);
    off += normalize(a - n * dot(a, n) + 1e-4) * len * h * k * sin(uPoke.w * 16.0);
  }
  vec4 world = uModel * vec4(p + off, 1.0);
  vWorld = world.xyz;
  vN = normalize(mat3(uModel) * n);
  vRest = aPos; vRestN = aNor; vEar = aW.zw; vH = h; vOcc = aOcc;
  gl_Position = uVP * world;
}`;

export const FUR_FS = `#version 300 es
precision highp float;
in vec3 vRest; in vec3 vRestN; in vec3 vN; in vec3 vWorld; in vec2 vEar; in float vH; in float vOcc;
uniform float uDensity, uThick, uTime, uSwirl, uBlush;
uniform vec3 uCol, uTip, uBlushCol, uPatchCol, uMuzzle, uCheekL, uCheekR, uEye;
uniform int uPatch;
uniform vec4 uMood;   // tip colour the feeling shifts toward, amount
uniform vec4 uGlow;   // rim glow colour, strength
out vec4 o;

float hash13(vec3 p) { p = fract(p * 0.1031); p += dot(p, p.zyx + 31.32); return fract((p.x + p.y) * p.z); }
vec3 hash33(vec3 p) { p = fract(p * vec3(0.1031, 0.1030, 0.0973)); p += dot(p, p.yxz + 33.33); return fract((p.xxy + p.yxx) * p.zyx); }
const mat3 ROT = mat3(-0.04466, 0.66653, -0.74414, -0.98110, 0.11113, 0.15842, 0.18829, 0.73715, 0.64897);
vec3 spectrum(float x) { return 0.5 + 0.5 * cos(6.28318 * (x + vec3(0.0, 0.33, 0.67))); }

void main() {
  // Strands: nearest jittered point in a rotated, gently warped 3D cell grid (Worley style), so
  // no strand rows line up with the screen or the body; tips lean into coarse tufts.
  float alpha = 1.0;
  float strand = 0.5;
  float hr = 0.0;
  if (vH > 0.0) {
    vec3 rn0 = normalize(vRestN);
    vec3 rr = ROT * rn0;
    vec3 q = ROT * vRest * uDensity;
    q += vec3(sin(vRest.y * 3.1 + vRest.z * 2.3), sin(vRest.z * 2.7 + vRest.x * 3.3), sin(vRest.x * 2.9 + vRest.y * 2.1)) * 0.9;
    vec3 qc = q * 0.3;
    vec3 cb = floor(qc - 0.5);
    float cbest = 1e9;
    vec3 tuft = qc;
    for (int i = 0; i < 8; i++) {
      vec3 c = cb + vec3(float(i & 1), float((i >> 1) & 1), float((i >> 2) & 1));
      vec3 pt = c + hash33(c);
      vec3 d = pt - qc; d -= rr * dot(d, rr);
      float dd = dot(d, d);
      if (dd < cbest) { cbest = dd; tuft = pt; }
    }
    vec3 pull = tuft / 0.3 - q; pull -= rr * dot(pull, rr);
    q += pull * vH * 0.34;
    vec3 b = floor(q - 0.5);
    float best = 1e9;
    vec3 cell = b;
    for (int i = 0; i < 8; i++) {
      vec3 c = b + vec3(float(i & 1), float((i >> 1) & 1), float((i >> 2) & 1));
      vec3 d = c + hash33(c) - q; d -= rr * dot(d, rr);
      float dd = dot(d, d);
      if (dd < best) { best = dd; cell = c; }
    }
    strand = hash13(cell);
    float tall = 0.55 + 0.45 * strand;
    if (vH > tall) discard;
    hr = vH / tall;
    float dist = sqrt(best);
    float rad = uThick * 0.62 * (1.0 - pow(hr, 1.35));
    float aa = fwidth(dist) + 1e-4;
    alpha = 1.0 - smoothstep(rad - aa, rad + aa, dist);
    if (alpha < 0.02) discard;
  }
  vec3 col = uCol;
  vec3 rn = normalize(vRestN);
  if (uPatch == 1) {
    float e = length(vec2(vRest.x / 0.5, (vRest.y + 0.42) / 0.44));
    float belly = (1.0 - smoothstep(0.65, 1.0, e)) * smoothstep(0.15, 0.55, rn.z);
    float muzzle = 1.0 - smoothstep(0.12, 0.3, distance(vRest, uMuzzle));
    col = mix(col, uPatchCol, clamp(belly + muzzle, 0.0, 1.0) * 0.92);
  } else if (uPatch == 2) {
    float band = smoothstep(0.2, 0.7, sin(vRest.y * 11.0 + 2.0 * sin(vRest.x * 3.1 + vRest.z * 2.0)));
    float face = (1.0 - smoothstep(0.3, 0.75, length(vec2(vRest.x, vRest.y + 0.1)))) * smoothstep(0.1, 0.5, rn.z);
    col = mix(col, uPatchCol, band * (1.0 - face) * 0.85);
  } else if (uPatch == 3) {
    col = mix(col, uPatchCol, max(vEar.x, vEar.y) * smoothstep(0.15, 0.55, rn.z) * smoothstep(0.95, 1.2, vRest.y));
  }
  vec3 dl = vRest - uCheekL, dr = vRest - uCheekR;
  float blush = exp(-dot(dl, dl) / 0.022) + exp(-dot(dr, dr) / 0.022);
  col = mix(col, uBlushCol, clamp(blush * uBlush, 0.0, 1.0) * 0.75);
  // feelings: the whole coat warms or cools a little, the tips a lot
  col = mix(col, uMood.rgb, uMood.a * 0.16);
  vec3 tip = mix(uTip, uMood.rgb, uMood.a * 0.78);
  col = mix(col, tip, smoothstep(0.3, 1.0, hr));
  // thinking ball: a slow gradient that swirls over the fur
  if (uSwirl > 0.001) {
    vec3 dir = normalize(vRest + vec3(0.0, 0.0, 1e-3));
    float s = dot(dir, normalize(vec3(cos(uTime * 0.6), sin(uTime * 0.45), 0.5))) * 0.55
            + 0.18 * sin(atan(dir.y, dir.x) * 2.0 + uTime * 0.9) + uTime * 0.07;
    vec3 sw = mix(uCol, spectrum(s), 0.62);
    col = mix(col, mix(sw, vec3(1.0), 0.25 * smoothstep(0.5, 1.0, vH)), uSwirl * 0.8);
  }
  vec3 N = normalize(vN);
  vec3 V = normalize(uEye - vWorld);
  vec3 L = normalize(vec3(-0.4, 0.8, 0.6));
  float diff = clamp(dot(N, L) * 0.5 + 0.5, 0.0, 1.0);
  // root-to-tip occlusion (deep roots, bright tips), a little per-strand variation, velvet sheen
  float ao = mix(0.24, 1.0, smoothstep(0.0, 1.0, pow(hr, 0.7))) * mix(0.5, 1.0, vOcc);
  if (vH == 0.0) ao = 0.24 * mix(0.5, 1.0, vOcc);
  col *= (0.92 + 0.14 * strand) * (0.5 + 0.72 * diff) * ao;
  float rim = 1.0 - clamp(dot(N, V), 0.0, 1.0);
  col += mix(col, tip, 0.6) * pow(rim, 3.0) * 0.45 * hr * (0.6 + 0.4 * diff);
  col += pow(max(dot(reflect(-L, N), V), 0.0), 10.0) * 0.08 * hr;
  float fres = pow(rim, 2.2);
  col += uGlow.rgb * uGlow.a * fres * (0.45 + 0.75 * vH);
  o = vec4(col, alpha);
}`;

/** Writes alpha 1 wherever fur covers a sample (run after the fur with depth test GREATER at z = 1). */
export const COVER_VS = `#version 300 es
layout(location=0) in vec2 aCorner;
void main() { gl_Position = vec4(aCorner, 1.0, 1.0); }`;
export const COVER_FS = `#version 300 es
precision mediump float;
out vec4 o;
void main() { o = vec4(0.0, 0.0, 0.0, 1.0); }`;

export const FACE_VS = `#version 300 es
precision highp float;
layout(location=0) in vec2 aCorner;
uniform mat4 uVP, uModel;
uniform vec3 uC, uR, uU, uN;
uniform vec2 uSize;
uniform float uLift;
uniform vec4 uBall;
uniform vec3 uBallC, uBallO;
out vec2 vUv;
void main() {
  vec3 c = uC;
  if (uBall.x > 0.001) {
    float w = uBall.x * uBall.x * (3.0 - 2.0 * uBall.x);
    c = mix(c, uBallO + normalize(uC - uBallC) * uBall.y, w);
  }
  vec3 p = c + uR * aCorner.x * uSize.x + uU * aCorner.y * uSize.y + uN * uLift;
  vUv = aCorner;
  gl_Position = uVP * (uModel * vec4(p, 1.0));
}`;

export const FACE_FS = `#version 300 es
precision highp float;
in vec2 vUv;
uniform int uKind;   // 0 eye, 1 mouth, 2 nose, 3 whiskers
uniform vec4 uP0, uP1;
uniform vec2 uSize;
uniform vec3 uColor;
uniform float uAlpha;
uniform float uLed;  // v0.8.35: 1 = LED face behind glass (Droid): no white catchlights, a little brighter
uniform float uSpirit;  // v0.9.0: 1 = Kibo's glossy obsidian-navy eyes (iris, warm gold + white catchlights, blue lower glint)
out vec4 o;
const vec3 K_IRIS = vec3(0.071, 0.106, 0.290);
const vec3 K_CATCH = vec3(1.0, 0.890, 0.639);
const vec3 K_CRESC = vec3(0.310, 0.714, 1.0);
float fill(float d, float aa) { return 1.0 - smoothstep(-aa, aa, d); }
void main() {
  vec3 col = uColor;
  float a = 0.0;
  if (uKind == 0) {
    vec2 e = vUv - uP1.xy * 0.22;
    float aa = fwidth(e.y) * 1.2 + 1e-4;
    float open = fill(length(e) - 1.0, aa) * fill(e.y - (uP0.x + uP0.z * e.x), aa) * fill(uP0.y - e.y, aa);
    float arc = fill(abs(e.y - (0.15 - 0.75 * e.x * e.x)) - 0.2, aa) * fill(abs(e.x) - 0.85, aa);
    a = mix(open, arc, uP0.w);
    float hl = fill(length(e - vec2(0.3, 0.38)) - 0.26, aa) + fill(length(e - vec2(-0.32, -0.36)) - 0.12, aa);
    col = mix(col, vec3(1.0), clamp(hl, 0.0, 1.0) * open * (1.0 - uP0.w) * (1.0 - uLed));
    if (uSpirit > 0.5) {
      float sOpen = open * (1.0 - uP0.w);
      float iris = fill(length((e - vec2(0.0, -0.18)) / vec2(0.66, 0.6)) - 1.0, aa);
      vec3 sc = mix(uColor, K_IRIS, iris * 0.85);
      sc += vec3(0.16, 0.2, 0.32) * pow(clamp(1.0 - length(e - vec2(-0.1, 0.3)), 0.0, 1.0), 3.0) * 0.5;
      float cr = fill(length((e - vec2(0.0, -0.66)) / vec2(0.42, 0.08)) - 1.0, aa);
      float c1 = fill(length((e - vec2(0.3, 0.38)) / vec2(0.3, 0.28)) - 1.0, aa);
      float c2 = fill(length((e - vec2(-0.34, -0.16)) / vec2(0.14, 0.12)) - 1.0, aa);
      float c3 = fill(length((e - vec2(0.52, 0.06)) / vec2(0.085, 0.07)) - 1.0, aa);
      sc = mix(sc, K_CRESC * 1.4, cr * 0.9);
      sc = mix(sc, K_CATCH, c1);
      sc = mix(sc, vec3(1.0), clamp(c2 + c3, 0.0, 1.0));
      col = mix(uColor, sc, sOpen);
    }
  } else if (uKind == 1) {
    vec2 q = vUv * uSize;
    float w = uP0.y, h = uP0.z, sw = 0.011;
    float aa = fwidth(q.y) * 1.2 + 1e-5;
    float x = clamp(q.x / w, -1.0, 1.0);
    float inX = fill(abs(q.x) - w, aa);
    int k = int(uP0.x + 0.5);
    if (k == 0) a = fill(abs(q.y + h * (1.0 - x * x) - h * 0.5) - sw, aa) * inX;
    else if (k == 1) a = fill(abs(q.y - h * (1.0 - x * x) + h * 0.5) - sw, aa) * inX;
    else if (k == 2) { float d = length(q / vec2(w, h)) - 1.0; a = fill(d * min(w, h), aa); col = mix(col, vec3(0.42, 0.1, 0.14), fill(d + 0.35, 0.05)); }
    else if (k == 3) a = fill(abs(q.y) - sw, aa) * inX;
    else if (k == 4) a = fill(abs(q.y - 0.35 * h * sin(x * 6.28318)) - sw, aa) * inX;
    else {
      float bottom = -h * (1.0 - x * x) + h * 0.4;
      a = fill(q.y - h * 0.4, aa) * fill(bottom - q.y, aa) * inX;
      col = mix(vec3(0.36, 0.08, 0.12), vec3(0.96, 0.45, 0.52), smoothstep(0.0, -h * 0.5, q.y - bottom - h * 0.25));
    }
  } else if (uKind == 2) {
    float aa = fwidth(vUv.y) * 1.2 + 1e-4;
    a = fill(length(vUv) - 1.0, aa);
    col = mix(col, vec3(1.0), 0.35 * fill(length(vUv - vec2(-0.3, 0.35)) - 0.28, aa));
  } else {
    float aa = fwidth(vUv.y) * 1.2 + 1e-4;
    for (int i = -1; i <= 1; i++) {
      float y = float(i) * 0.38 + vUv.x * float(i) * 0.25;
      a = max(a, fill(abs(vUv.y - y) - 0.06, aa) * fill(abs(vUv.x) - 0.95, aa));
    }
  }
  col *= 1.0 + 0.3 * uLed;
  a *= uAlpha;
  o = vec4(col * a, a);
}`;


// v0.8.35: the non-fur companions. The bare surface is drawn once (no shells): Ditto's translucent
// gummy gel (uStyle 1), Droid's satin ceramic shell with an obsidian visor (uStyle 2) and, since v0.9.0,
// Kibo's satin twilight-indigo spirit with aurora wings and a champagne-gold starlight core (uStyle 3).
export const SKIN_VS = `#version 300 es
precision highp float;
layout(location=0) in vec3 aPos;
layout(location=1) in vec3 aNor;
layout(location=2) in vec4 aW;
layout(location=3) in float aOcc;
uniform mat4 uVP, uModel;
uniform float uTime, uWobble;
uniform vec4 uArm;
uniform vec3 uArmPivot, uEarPivot;
uniform vec4 uBall;
uniform vec3 uBallC, uBallO;
uniform vec4 uPoke;
out vec3 vRest; out vec3 vN; out vec3 vWorld; out vec3 vBallDir; out vec2 vPart; out float vOcc;

vec3 rotZ(vec3 p, float a) { float c = cos(a), s = sin(a); return vec3(c*p.x - s*p.y, s*p.x + c*p.y, p.z); }
vec3 rotX(vec3 p, float a) { float c = cos(a), s = sin(a); return vec3(p.x, c*p.y - s*p.z, s*p.y + c*p.z); }

void main() {
  vec3 p = aPos, n = aNor;
  if (uWobble > 0.0) {
    // jelly: slow waves through the body, stronger toward the top, plus a gentle sway of the tip
    float k = smoothstep(-1.1, 1.4, aPos.y);
    p += n * uWobble * k * (0.6 * sin(uTime * 2.3 + aPos.y * 3.1) + 0.4 * sin(uTime * 3.7 + aPos.x * 4.0 + aPos.z * 2.0));
    p.x += uWobble * 0.9 * k * k * sin(uTime * 1.7);
  }
  float side = aPos.x < 0.0 ? -1.0 : 1.0;
  float arm = aW.x + aW.y;
  if (arm > 0.0) {
    vec3 pv = vec3(side * uArmPivot.x, uArmPivot.yz);
    float a = (side > 0.0 ? uArm.y : -uArm.x) * arm;
    p = rotZ(p - pv, a) + pv; n = rotZ(n, a);
  }
  float ear = aW.z + aW.w;
  if (ear > 0.0) {
    vec3 pv = vec3(side * uEarPivot.x, uEarPivot.yz);
    float a = -side * uArm.z * ear, b = -uArm.w * ear;
    p = rotX(rotZ(p - pv, a), b) + pv; n = rotX(rotZ(n, a), b);
  }
  vec3 dir = normalize(aPos - uBallC + vec3(0.0, 1e-4, 0.0));
  if (uBall.x > 0.001) {
    float app = max(arm, ear);
    float w = mix(uBall.x, clamp(uBall.x * 1.7, 0.0, 1.0), app);
    w = w * w * (3.0 - 2.0 * w);
    float r = smoothstep(0.85, 1.0, uBall.x) * uBall.z;
    vec3 rd = rotZ(dir, r);
    p = mix(p, uBallO + rd * uBall.y, w);
    n = normalize(mix(n, rd, w));
  }
  if (uPoke.w >= 0.0) {
    vec3 a = p - uPoke.xyz;
    float k = exp(-dot(a, a) / 0.05) * exp(-uPoke.w * 3.0);
    p -= n * (uWobble > 0.0 ? 0.1 : 0.03) * k * cos(uPoke.w * 14.0);
  }
  vec4 world = uModel * vec4(p, 1.0);
  vWorld = world.xyz;
  vN = normalize(mat3(uModel) * n);
  vRest = aPos; vBallDir = dir; vPart = vec2(arm, ear); vOcc = aOcc;
  gl_Position = uVP * world;
}`;

export const SKIN_FS = `#version 300 es
precision highp float;
in vec3 vRest; in vec3 vN; in vec3 vWorld; in vec3 vBallDir; in vec2 vPart; in float vOcc;
uniform int uStyle;        // 1 gel (Ditto), 2 bot (Droid), 3 spirit (Kibo)
uniform float uTime, uBlush, uBallAmt;
uniform vec2 uSpan;        // model floor and top
uniform vec3 uEye, uCheekL, uCheekR, uFaceL, uFaceR, uMouth;
uniform vec3 uLed;         // bot: LED colour after the mood shift, pulse in its brightness
uniform vec4 uMood;        // mood colour, amount
uniform vec4 uGlow;        // rim glow colour, strength
uniform vec4 uCore;        // spirit: starlight core intensity (x)
uniform float uBallR;      // morph sphere radius
out vec4 o;

const vec3 K_LOW = vec3(0.094, 0.133, 0.290);
const vec3 K_HIGH = vec3(0.141, 0.204, 0.420);
const vec3 K_AURORA = vec3(0.165, 0.831, 0.788);
const vec3 K_SUNRISE = vec3(1.0, 0.820, 0.400);
const vec3 K_BEZEL = vec3(0.910, 0.761, 0.478);
const vec3 K_WALL = vec3(0.722, 0.537, 0.247);
const vec3 K_HOT = vec3(1.0, 0.969, 0.863);
const vec3 K_CORE = vec3(1.0, 0.812, 0.361);
const vec3 K_EDGE = vec3(1.0, 0.549, 0.259);
const vec3 K_SPILL = vec3(1.0, 0.722, 0.353);
const vec3 K_SHEEN = vec3(0.549, 0.702, 1.0);
const vec3 K_BLUSH = vec3(1.0, 0.545, 0.482);
// Kibo's three feather lobes (rest pose, |x| and y), 7 samples each along the lobe bezier.
const vec2 WP[21] = vec2[21](
  vec2(0.42, 0.5), vec2(0.5517, 0.6822), vec2(0.6933, 0.8422), vec2(0.845, 0.98), vec2(1.0067, 1.0956), vec2(1.1783, 1.1889), vec2(1.36, 1.26),
  vec2(0.42, 0.4), vec2(0.5939, 0.525), vec2(0.7622, 0.6333), vec2(0.925, 0.725), vec2(1.0822, 0.8), vec2(1.2339, 0.8583), vec2(1.38, 0.9),
  vec2(0.42, 0.3), vec2(0.5689, 0.3544), vec2(0.7089, 0.4044), vec2(0.84, 0.45), vec2(0.9622, 0.4911), vec2(1.0756, 0.5278), vec2(1.18, 0.56));

const vec3 AQUA = vec3(0.133, 0.882, 1.0);
const vec3 PERI = vec3(0.498, 0.549, 1.0);
const vec3 VIOLET = vec3(0.608, 0.302, 1.0);
const vec3 BERRY = vec3(1.0, 0.31, 0.651);
const vec3 GEL_BLUSH = vec3(1.0, 0.498, 0.714);
const vec3 SHELL = vec3(0.933, 0.941, 0.953);
const vec3 GUN = vec3(0.227, 0.255, 0.314);
const vec3 VISOR = vec3(0.012, 0.02, 0.035);
const vec3 BEZEL = vec3(0.541, 0.576, 0.639);
const vec3 AMBER = vec3(1.0, 0.604, 0.122);
const vec3 CHEEK = vec3(1.0, 0.478, 0.659);

vec3 ramp(float t) {
  t = clamp(t, 0.0, 1.0);
  if (t < 0.36) return mix(AQUA, PERI, t / 0.36);
  if (t < 0.68) return mix(PERI, VIOLET, (t - 0.36) / 0.32);
  return mix(VIOLET, BERRY, (t - 0.68) / 0.32);
}
float band(float d, float w) { float aa = fwidth(d) + 1e-4; return 1.0 - smoothstep(w - aa, w + aa, abs(d)); }
float rrect(vec2 p, vec2 b, float r) { vec2 q = abs(p) - b; return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r; }
float blob(vec3 p, vec3 c, float s) { vec3 d = p - c; return exp(-dot(d, d) / s); }
// Kibo: wing parameter t (0 root, 1 feather tip), soft-nearest over the lobe polylines so lobes blend without seams.
float wingT(vec2 q) {
  float d2[18];
  float tt[18];
  float dmin = 1e9;
  for (int l = 0; l < 3; l++) {
    for (int i = 0; i < 6; i++) {
      vec2 a = WP[l * 7 + i];
      vec2 ab = WP[l * 7 + i + 1] - a;
      vec2 pa = q - a;
      float h = clamp(dot(pa, ab) / dot(ab, ab), 0.0, 1.0);
      vec2 e = pa - ab * h;
      int k = l * 6 + i;
      d2[k] = dot(e, e);
      tt[k] = (float(i) + h) / 6.0;
      dmin = min(dmin, d2[k]);
    }
  }
  float ws = 0.0;
  float ts = 0.0;
  for (int k = 0; k < 18; k++) {
    float w = exp(-(d2[k] - dmin) / 0.012);
    ws += w;
    ts += w * tt[k];
  }
  return ts / max(ws, 1e-5);
}
vec3 wingRamp(float t) {
  if (t < 0.2) return K_HIGH;
  if (t < 0.62) return mix(K_HIGH, K_AURORA, smoothstep(0.2, 0.62, t));
  return mix(K_AURORA, K_SUNRISE, clamp((t - 0.62) / 0.38, 0.0, 1.0));
}
float rhomb(vec2 p, vec2 b) {
  p = abs(p);
  float h = clamp(((b.x - 2.0 * p.x) * b.x - (b.y - 2.0 * p.y) * b.y) / dot(b, b), -1.0, 1.0);
  float d = length(p - 0.5 * b * vec2(1.0 - h, 1.0 + h));
  return d * sign(p.x * b.y + p.y * b.x - b.x * b.y);
}
// 4-point star (same as kiboStar in kibo.ts)
float star4(vec2 p) { return min(rhomb(p, vec2(0.1, 0.235)), rhomb(p, vec2(0.235, 0.1))) - 0.02; }
vec3 coreRamp(float x) {
  x = clamp(x, 0.0, 1.0);
  return x < 0.35 ? mix(K_HOT, K_CORE, x / 0.35) : mix(K_CORE, K_EDGE, (x - 0.35) / 0.65);
}
vec3 brushedGold(vec3 c, float nh, float diff, float along) {
  float streak = 0.92 + 0.08 * sin(along * 420.0);
  return c * (0.3 + 0.55 * diff) + c * pow(nh, 70.0) * 0.9 * streak + vec3(1.0, 0.95, 0.85) * pow(nh, 220.0) * 0.6;
}
// Faceted starlight crystal: radial incandescent ramp, mood-tinted, eight facets, hot centre.
vec3 crystal(vec2 sp, float coreI, vec4 mood) {
  float rad = length(sp) / 0.26;
  vec3 cc = mix(coreRamp(rad), mood.rgb, 0.5 * mood.a);
  float facet = 0.84 + 0.16 * clamp(sin(atan(sp.y, sp.x) * 4.0) * 6.0, -1.0, 1.0);
  return cc * coreI * facet * 1.25 + K_HOT * pow(1.0 - clamp(rad, 0.0, 1.0), 3.0) * 0.6 * coreI;
}

void main() {
  vec3 N = normalize(vN);
  vec3 V = normalize(uEye - vWorld);
  vec3 L = normalize(vec3(-0.4, 0.8, 0.6));
  vec3 L2 = normalize(vec3(0.75, 0.3, 0.8));
  vec3 H = normalize(L + V), H2 = normalize(L2 + V);
  float nv = clamp(dot(N, V), 0.0, 1.0);
  float rim = 1.0 - nv;
  float diff = clamp(dot(N, L) * 0.5 + 0.5, 0.0, 1.0);
  float nh = max(dot(N, H), 0.0), nh2 = max(dot(N, H2), 0.0);
  float ballK = smoothstep(0.55, 1.0, uBallAmt);
  vec3 r = vRest;
  vec3 col;
  float alpha = 1.0;

  if (uStyle == 1) {
    // ---- Ditto: translucent iridescent gummy gel ----
    float t = (r.y - uSpan.x) / max(uSpan.y - uSpan.x, 1e-3);
    t += 0.3 * pow(rim, 1.5) + 0.03 * sin(uTime * 0.8 + r.x * 2.0);
    vec3 base = mix(ramp(t), uMood.rgb, uMood.a * 0.4);
    if (ballK > 0.001) {
      vec3 d = normalize(vBallDir);
      float s = 0.5 + 0.5 * sin(atan(d.y, d.x) * 3.0 + d.z * 4.0 - uTime * 1.6 + 2.5 * d.y);
      vec3 bc = mix(ramp(s * 0.9 + 0.1 * sin(uTime * 0.5)), uMood.rgb, uMood.a * 0.3);
      base = mix(base, bc, ballK);
    }
    // subsurface: light gathers in the thick middle, the edges go deep and saturated
    vec3 inner = mix(base, vec3(1.0), 0.3 + 0.25 * ballK);
    col = mix(base * 0.58, inner, pow(nv, 1.6));
    col *= (0.8 + 0.3 * diff) * mix(0.78, 1.0, vOcc);
    col += base * 0.22 * pow(clamp(-dot(N, L) * 0.5 + 0.5, 0.0, 1.0), 2.0);
    col += base * 0.35 * ballK * pow(nv, 3.0);
    vec3 dl = r - uCheekL, dr = r - uCheekR;
    float cheek = exp(-dot(dl, dl) / 0.018) + exp(-dot(dr, dr) / 0.018);
    col = mix(col, GEL_BLUSH, clamp(cheek * (0.5 + 0.5 * uBlush), 0.0, 1.0) * 0.6 * (1.0 - ballK));
    col += mix(AQUA, BERRY, 0.5 + 0.5 * sin(uTime * 0.7 + r.y * 2.0)) * pow(rim, 3.0) * 0.35;
    // round catchlights only
    col += vec3(1.0) * (pow(nh, 180.0) * 1.1 + pow(nh2, 260.0) * 0.55 + pow(nh, 18.0) * 0.07);
    alpha = mix(0.86, 1.0, pow(rim, 1.2));
  } else if (uStyle == 2) {
    // ---- Droid: satin pearl ceramic, gunmetal, amber, obsidian visor, cyan LEDs ----
    vec3 amber = mix(AMBER, uMood.rgb, uMood.a * 0.45);
    float front = smoothstep(0.5, 0.64, r.z);
    float vd = rrect(vec2(r.x, r.y - 0.4), vec2(0.4, 0.18), 0.12);
    float visor = (1.0 - smoothstep(-0.012, 0.0, vd)) * front * (1.0 - step(0.5, vPart.y));
    float bezel = band(vd - 0.014, 0.02) * front * (1.0 - step(0.5, vPart.y));
    float collar = (1.0 - smoothstep(0.1, 0.13, abs(r.y + 0.3))) * (1.0 - smoothstep(0.36, 0.46, length(r.xz)));
    float under = smoothstep(-0.93, -1.0, r.y);
    float stemX = 0.36 + 0.43 * (r.y - 1.16);
    float stem = step(0.98, r.y) * (1.0 - smoothstep(0.05, 0.07, length(vec2(r.x - stemX, r.z))));
    float tip = 1.0 - smoothstep(0.07, 0.085, distance(r, vec3(0.44, 1.35, 0.0)));
    float pod = smoothstep(0.92, 0.98, abs(r.x));
    float rr = length(vec2(r.y - 0.46, r.z));
    float ring = band(rr - 0.17, 0.028) * pod;
    float cap = (1.0 - smoothstep(0.13, 0.145, rr)) * pod;
    float gun = clamp(max(max(collar, under), max(stem * (1.0 - tip), cap)), 0.0, 1.0);
    // satin shell with a soft clear coat
    float n1 = fract(sin(dot(floor(r * 40.0), vec3(12.9898, 78.233, 37.719))) * 43758.5453);
    vec3 shell = SHELL * (0.6 + 0.42 * diff) * mix(0.72, 1.0, vOcc);
    shell += vec3(1.0) * (pow(nh, 36.0) * (0.18 + 0.05 * n1) + pow(nh, 220.0) * 0.45 + pow(nh2, 160.0) * 0.18);
    shell += vec3(0.75, 0.85, 1.0) * pow(rim, 3.0) * 0.18;
    float seams = max(band(r.y - 0.88, 0.006), band(r.y + 0.66, 0.006));
    seams = max(seams, band(r.x, 0.005) * step(r.z, -0.25) * step(-0.2, r.y));
    shell *= 1.0 - 0.5 * seams * (1.0 - visor);
    vec3 metal = GUN * (0.45 + 0.6 * diff) + vec3(0.8, 0.86, 0.95) * pow(nh, 60.0) * 0.55 + GUN * pow(rim, 2.0) * 0.4;
    col = mix(shell, metal, gun);
    vec3 amb = amber * (0.55 + 0.5 * diff) + vec3(1.0, 0.9, 0.7) * pow(nh, 70.0) * 0.5;
    col = mix(col, amb, ring);
    col = mix(col, amber * 1.25 + vec3(1.0, 0.85, 0.6) * pow(nh, 90.0) * 0.6, tip);
    col += amber * tip * uGlow.a * 0.6;
    vec3 bez = BEZEL * (0.4 + 0.6 * diff) + vec3(1.0) * pow(nh, 90.0) * 0.9;
    col = mix(col, bez, bezel);
    // obsidian glass: deep black, a crisp curved reflection, the LEDs glowing behind it
    vec3 glass = VISOR + vec3(1.0) * (pow(nh, 400.0) * 1.2 + pow(nh2, 300.0) * 0.5) + vec3(0.25, 0.3, 0.4) * pow(rim, 2.0) * 0.4;
    glass += vec3(0.08, 0.1, 0.13) * smoothstep(0.52, 0.62, r.y) * (1.0 - smoothstep(0.62, 0.7, r.y));
    float led = blob(r, uFaceL, 0.012) + blob(r, uFaceR, 0.012) + 0.7 * blob(r, uMouth, 0.01);
    glass += uLed * led * 0.35;
    float ck = blob(r, uCheekL, 0.0025) + blob(r, uCheekR, 0.0025);
    glass = mix(glass, CHEEK * (1.0 + 0.4 * uBlush), clamp(ck * (0.75 + 0.25 * uBlush), 0.0, 1.0));
    col = mix(col, glass, visor);
    if (ballK > 0.001) {
      // ball: white over gunmetal, obsidian visor band with LED eyes, amber seam ring
      vec3 d = normalize(vBallDir);
      vec3 bc = d.y > -0.32 ? shell : metal;
      bc = mix(bc, amb, band(d.y + 0.32, 0.035));
      float vb = (1.0 - smoothstep(0.17, 0.19, abs(d.y - 0.1))) * smoothstep(0.15, 0.3, d.z);
      vec3 bg = VISOR + vec3(1.0) * pow(nh, 300.0) * 1.1 + vec3(0.25, 0.3, 0.4) * pow(rim, 2.0) * 0.3;
      float e = max(1.0 - smoothstep(0.06, 0.075, distance(d, normalize(vec3(0.27, 0.12, 0.95)))),
                    1.0 - smoothstep(0.06, 0.075, distance(d, normalize(vec3(-0.27, 0.12, 0.95)))));
      bg = mix(bg, uLed * 1.2, e);
      bc = mix(bc, mix(bez, bg, 1.0 - smoothstep(0.15, 0.17, abs(d.y - 0.1))), vb);
      col = mix(col, bc, ballK);
    }
  } else {
    // ---- Kibo: satin twilight-indigo vinyl, aurora-to-sunrise wings, champagne-gold starlight core ----
    float coreI = uCore.x;
    vec3 base = mix(K_LOW, K_HIGH, smoothstep(-1.0, 0.9, r.y));
    float wingW = smoothstep(0.02, 0.35, vPart.y);
    float wt = wingT(vec2(abs(r.x), r.y));
    vec3 wcol = wingRamp(wt);
    float tipK = smoothstep(0.55, 1.0, wt);
    wcol = mix(wcol, uMood.rgb, 0.35 * uMood.a * tipK);
    base = mix(base, wcol, wingW);
    float n1 = fract(sin(dot(floor(r * 60.0), vec3(12.9898, 78.233, 37.719))) * 43758.5453);
    vec3 Nm = normalize(N + vec3(n1 - 0.5) * 0.025);
    float nhm = max(dot(Nm, H), 0.0);
    col = base * (0.42 + 0.68 * diff) * mix(0.7, 1.0, vOcc);
    col += vec3(1.0) * (pow(nhm, 22.0) * 0.16 + pow(nh2, 60.0) * 0.06);
    col += vec3(1.0) * (pow(nh, 240.0) * 0.45 + pow(nh2, 200.0) * 0.18);
    col += K_SHEEN * pow(rim, 1.6) * 0.22;
    col += K_AURORA * pow(rim, 3.0) * 0.35;
    col += wcol * tipK * 0.8 * 0.45 * wingW * (1.0 + 0.4 * uGlow.a);
    // recessed star aperture with the crystal core
    float bodyM = (1.0 - step(0.5, vPart.x)) * (1.0 - step(0.5, vPart.y));
    vec2 sp = vec2(r.x, r.y + 0.34);
    float sd = star4(sp);
    float frontC = smoothstep(0.5, 0.62, r.z) * bodyM;
    float inside = (1.0 - smoothstep(-0.004, 0.004, sd)) * frontC;
    float crysM = (1.0 - smoothstep(-0.034, -0.026, sd)) * frontC;
    float wallM = smoothstep(0.716, 0.732, r.z);
    vec3 cr = crystal(sp, coreI, uMood);
    vec3 recess = mix(K_WALL * 0.18 + cr * 0.2, K_WALL * (0.25 + 0.5 * diff) + K_WALL * pow(nh, 40.0) * 0.5 + cr * 0.15, wallM);
    recess = mix(recess, cr, crysM * (1.0 - wallM));
    float dC = distance(r, vec3(0.0, -0.34, 0.72));
    col += K_SPILL * exp(-dC / 0.22) * (1.0 - smoothstep(0.35, 0.55, dC)) * 0.6 * coreI * (1.0 - inside);
    col = mix(col, recess, inside);
    col = mix(col, brushedGold(K_BEZEL, nh, diff, sp.x + sp.y), band(sd, 0.021) * frontC);
    // warm coral blush
    vec3 dl = r - uCheekL, dr = r - uCheekR;
    float ck = exp(-dot(dl, dl) / 0.008) + exp(-dot(dr, dr) / 0.008);
    col = mix(col, K_BLUSH * 1.1, clamp(ck * (0.55 + 0.45 * uBlush), 0.0, 1.0) * 0.7);
    if (ballK > 0.001) {
      // celestial orb: satin indigo with an aurora crown, glowing gold equator band, star core in front
      vec3 d = normalize(vBallDir);
      float cap = smoothstep(0.35, 0.95, d.y);
      vec3 bb = mix(mix(K_LOW, K_HIGH, smoothstep(-0.9, 0.9, d.y)), K_AURORA * 0.55, 0.75 * cap);
      vec3 bc = bb * (0.42 + 0.68 * diff) + vec3(1.0) * (pow(nh, 22.0) * 0.16 + pow(nh, 240.0) * 0.45);
      bc += K_SHEEN * pow(rim, 1.6) * 0.22 + K_AURORA * pow(rim, 3.0) * 0.35 + K_AURORA * 0.22 * cap;
      vec2 bp = d.xy * uBallR;
      float bfront = smoothstep(0.2, 0.45, d.z);
      float bsd = star4(bp);
      float bIn = (1.0 - smoothstep(-0.004, 0.004, bsd)) * bfront;
      vec3 bandC = mix(K_CORE, uMood.rgb, 0.3 * uMood.a) * (1.2 + 0.5 * coreI);
      bc = mix(bc, bandC, band(d.y, 0.026 / max(uBallR, 0.1)) * (1.0 - bIn));
      vec3 bcr = crystal(bp, coreI, uMood);
      bc += K_SPILL * exp(-length(bp) / 0.22) * 0.35 * coreI * (1.0 - bIn) * bfront;
      bc = mix(bc, K_WALL * 0.18 + bcr * 0.25, bIn);
      bc = mix(bc, bcr, (1.0 - smoothstep(-0.034, -0.026, bsd)) * bfront);
      bc = mix(bc, brushedGold(K_BEZEL, nh, diff, bp.x + bp.y), band(bsd, 0.021) * bfront);
      col = mix(col, bc, ballK);
    }
  }
  col += uGlow.rgb * uGlow.a * pow(rim, 2.2) * 0.9;
  o = vec4(col * alpha, alpha);
}`;


// v0.9.0: Kibo's floating halo ring (and, balled up, its tilted planetary ring): a torus in brushed champagne gold.
export const RING_VS = `#version 300 es
precision highp float;
layout(location=0) in vec2 aUV;
uniform mat4 uVP, uModel;
uniform mat3 uTilt;
uniform vec3 uC;
uniform float uR, uTube;
out vec3 vN; out vec3 vWorld; out float vU;
void main() {
  float a = aUV.x * 6.2831853, b = aUV.y * 6.2831853;
  vec3 dir = vec3(cos(a), 0.0, sin(a));
  vec3 n = dir * cos(b) + vec3(0.0, sin(b), 0.0);
  vec3 p = uC + uTilt * (dir * uR + n * uTube);
  vec4 w = uModel * vec4(p, 1.0);
  vWorld = w.xyz;
  vN = normalize(mat3(uModel) * (uTilt * n));
  vU = aUV.x;
  gl_Position = uVP * w;
}`;

export const RING_FS = `#version 300 es
precision highp float;
in vec3 vN; in vec3 vWorld; in float vU;
uniform vec3 uEye, uColor;
uniform float uEmit;
out vec4 o;
void main() {
  vec3 N = normalize(vN);
  vec3 V = normalize(uEye - vWorld);
  if (dot(N, V) < 0.0) N = -N;
  vec3 L = normalize(vec3(-0.4, 0.8, 0.6));
  vec3 L2 = normalize(vec3(0.75, 0.3, 0.8));
  vec3 H = normalize(L + V), H2 = normalize(L2 + V);
  float diff = clamp(dot(N, L) * 0.5 + 0.5, 0.0, 1.0);
  float nh = max(dot(N, H), 0.0), nh2 = max(dot(N, H2), 0.0);
  float streak = 0.9 + 0.1 * sin(vU * 1400.0);
  vec3 col = uColor * (0.28 + 0.55 * diff) + uColor * pow(nh, 48.0) * 1.1 * streak;
  col += vec3(1.0, 0.96, 0.86) * (pow(nh, 260.0) * 0.9 + pow(nh2, 180.0) * 0.4);
  col += uColor * pow(1.0 - clamp(dot(N, V), 0.0, 1.0), 3.0) * 0.3 + uColor * uEmit;
  o = vec4(col, 1.0);
}`;

// v0.9.0: camera-facing sprites for Kibo: the orbiting 4-point star spark (uShape 1) and soft glows (uShape 0).
export const SPARK_VS = `#version 300 es
precision highp float;
layout(location=0) in vec2 aCorner;
uniform mat4 uVP, uModel;
uniform vec3 uC, uCamR, uCamU;
uniform float uSize;
out vec2 vUv;
void main() {
  vec4 c = uModel * vec4(uC, 1.0);
  vec3 p = c.xyz + (uCamR * aCorner.x + uCamU * aCorner.y) * uSize;
  vUv = aCorner;
  gl_Position = uVP * vec4(p, 1.0);
}`;

export const SPARK_FS = `#version 300 es
precision highp float;
in vec2 vUv;
uniform vec3 uColor;
uniform float uAlpha, uSpin, uShape;
out vec4 o;
void main() {
  float c = cos(uSpin), s = sin(uSpin);
  vec2 q = mat2(c, s, -s, c) * vUv;
  float r2 = dot(q, q);
  float glow = exp(-r2 * 6.0);
  vec3 col = uColor;
  float a = glow * glow;
  if (uShape > 0.5) {
    vec2 aq = abs(q) * 1.8;
    float d = sqrt(aq.x) + sqrt(aq.y);
    float aa = fwidth(d) + 1e-3;
    float gem = 1.0 - smoothstep(1.0 - aa, 1.0 + aa, d);
    float hot = exp(-r2 * 40.0);
    col = mix(uColor * 1.15, mix(uColor, vec3(1.0, 0.98, 0.9), hot), gem);
    a = clamp(gem + glow * 0.55, 0.0, 1.0);
  }
  a *= uAlpha;
  o = vec4(col * a, a);
}`;
