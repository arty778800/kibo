// GPU plasma orb. One fullscreen triangle on a tiny canvas. The RX 6600
// does the noise; JavaScript only updates a handful of uniforms.
// If WebGL is missing, OrbStage falls back to the older canvas drawing.

import { invoke } from "@tauri-apps/api/core";

function report(text: string | null) {
  console.error(text);
  void invoke("orb_log", { text: `shader: ${text ?? "unknown error"}` }).catch(() => undefined);
}

export class Spring {
  value: number;
  vel = 0;

  constructor(value = 0) {
    this.value = value;
  }

  step(target: number, dt: number, omega = 9, zeta = 0.72) {
    const x = this.value - target;
    const accel = -omega * omega * x - 2 * zeta * omega * this.vel;
    this.vel += accel * dt;
    this.value += this.vel * dt;
  }
}

export interface PlasmaUniforms {
  time: number;
  think: number;
  talk: number;
  listen: number;
  error: number;
  energy: number;
  audio: number;
  lookX: number;
  lookY: number;
  stretchX: number;
  stretchY: number;
  hover: number;
  blink: number;
  cpu: number;
  ram: number;
  disk: number;
  alert: number;
}

const VERT = `
attribute vec2 aPos;
void main() {
  gl_Position = vec4(aPos, 0.0, 1.0);
}
`;

const FRAG = `
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform vec2 uRes;
uniform float uTime;
uniform float uThink;
uniform float uTalk;
uniform float uListen;
uniform float uError;
uniform float uEnergy;
uniform float uAudio;
uniform vec2 uLook;
uniform vec2 uStretch;
uniform float uHover;
uniform float uBlink;
uniform vec3 uStats;
uniform float uAlert;

// Smooth value noise (quintic fade, so no grid creases) and a rotated fbm.
float hash(vec2 p) {
  p = fract(p * vec2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}

float noise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  float a = hash(i);
  float b = hash(i + vec2(1.0, 0.0));
  float c = hash(i + vec2(0.0, 1.0));
  float d = hash(i + vec2(1.0, 1.0));
  return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

const mat2 ROT = mat2(0.80, 0.60, -0.60, 0.80);

float fbm(vec2 p) {
  float v = 0.0;
  float a = 0.5;
  for (int i = 0; i < 5; i++) {
    v += a * noise(p);
    p = ROT * p * 2.03 + vec2(1.7, 9.2);
    a *= 0.5;
  }
  return v;
}

mat2 rot(float a) {
  float c = cos(a);
  float s = sin(a);
  return mat2(c, s, -s, c);
}

// Signed distance to an ellipse (good approximation), in its own units.
float ellipse(vec2 p, vec2 r) {
  float k = length(p / r);
  return (k - 1.0) * min(r.x, r.y);
}

void main() {
  // One device pixel in uv units. Everything is antialiased against this,
  // so edges stay crisp at any devicePixelRatio.
  float px = 1.0 / min(uRes.x, uRes.y);
  vec2 raw = (gl_FragCoord.xy - 0.5 * uRes) * px;
  // Squash and stretch, keeping the area roughly constant.
  vec2 st = vec2(1.0 + clamp(uStretch.x, -0.3, 0.3), 1.0 + clamp(uStretch.y, -0.3, 0.3));
  vec2 uv = raw / st;
  float aa = px * 1.25 / min(st.x, st.y);

  float t = uTime;
  float breath = 1.0 + 0.016 * sin(t * 1.3) * (1.0 - uThink * 0.5);
  float R = 0.335 * breath
    * (1.0 + uHover * 0.035 + uListen * 0.05 + uAudio * (0.07 * uListen + 0.09 * uTalk) + uEnergy * 0.035);

  float d = length(uv);
  float ang = atan(uv.y, uv.x);
  // Soft living edge, plus mic ripples around the rim while listening.
  float wob = (noise(vec2(ang * 1.6 + 3.0, t * 0.7)) - 0.5) * 0.010 * (1.0 + uThink * 1.5)
    + sin(ang * 7.0 - t * 6.0) * 0.007 * uListen * (0.25 + uAudio * 1.6);
  float sdf = d - (R + wob);
  float body = 1.0 - smoothstep(-aa, aa, sdf);

  // ---- interior -------------------------------------------------------
  vec2 p = uv / R;
  float r2 = clamp(dot(p, p), 0.0, 1.0);
  float nz = sqrt(1.0 - r2);
  vec3 n = vec3(p, nz);
  float speed = mix(0.22, 0.95, uThink) + uListen * 0.2 + uTalk * 0.15;
  float tt = t * speed;
  // Swirl harder toward the middle while thinking.
  vec2 sp = rot((1.0 - r2) * (0.6 + uThink * 2.4) * sin(tt * 0.5) + tt * 0.25 * uThink) * p;
  sp = sp / (0.55 + nz * 0.45);
  vec2 q = vec2(fbm(sp * 1.5 + vec2(0.0, tt * 0.35)), fbm(sp * 1.5 + vec2(5.2, -tt * 0.3)));
  vec2 w = vec2(
    fbm(sp * 1.5 + 3.2 * q + vec2(1.7, 9.2) + tt * 0.12),
    fbm(sp * 1.5 + 3.2 * q + vec2(8.3, 2.8) - tt * 0.10));
  float f = fbm(sp * 1.7 + 3.4 * w);

  float purple = clamp(uThink * 0.9, 0.0, 1.0);
  vec3 deep = mix(vec3(0.015, 0.07, 0.22), vec3(0.10, 0.03, 0.26), purple);
  vec3 mid = mix(vec3(0.05, 0.42, 0.86), vec3(0.46, 0.22, 0.95), purple);
  vec3 bright = mix(vec3(0.42, 0.95, 1.0), vec3(0.88, 0.66, 1.0), purple);

  vec3 col = mix(deep, mid, smoothstep(0.25, 0.70, f));
  col = mix(col, bright, smoothstep(0.62, 0.95, f + length(w) * 0.12) * 0.75);
  // Thin caustic filaments.
  float caustic = pow(1.0 - abs(sin((f * 5.0 + w.x * 3.0 + tt * 0.2) * 3.14159)), 10.0);
  col += bright * caustic * 0.22 * (0.4 + 0.6 * nz);
  // Inner glow, brighter with voice and new text.
  col += mid * pow(nz, 2.5) * (0.30 + uEnergy * 0.35 + uAudio * 0.55);
  // Light from the upper left, then a soft fresnel rim and a specular glint.
  float diffuse = 0.62 + 0.38 * max(dot(n, normalize(vec3(-0.45, 0.55, 0.75))), 0.0);
  col *= diffuse;
  float fres = pow(1.0 - nz, 2.6);
  col += bright * fres * 0.7;
  float spec = pow(max(dot(n, normalize(vec3(-0.38, 0.52, 1.0))), 0.0), 70.0);
  col += vec3(1.0) * spec * 0.55;
  // Listening: rings travel outward. Talking: the whole orb pulses.
  float rr = sqrt(r2);
  col += bright * uListen * (0.25 + uAudio) * 0.16 * smoothstep(0.55, 1.0, sin(rr * 20.0 - t * 7.5));
  col *= 1.0 + uTalk * uAudio * 0.45;
  col += bright * uEnergy * 0.12 * sin(rr * 26.0 - uEnergy * 12.0);
  // Error: a hot flicker.
  col = mix(col, vec3(0.95, 0.35, 0.12), clamp(uError, 0.0, 1.0) * (0.55 + 0.45 * sin(t * 30.0)));
  if (uAlert > 0.4) col += vec3(0.95, 0.62, 0.2) * fres * 0.45;

  // ---- eyes -------------------------------------------------------------
  vec2 look = clamp(uLook, -1.0, 1.0) * vec2(0.13, 0.09);
  float open = clamp(uBlink, 0.06, 1.0) * (1.0 + uListen * 0.32);
  vec2 er = vec2(0.095 + uListen * 0.02, 0.150 * open);
  float eaa = aa / R;
  vec2 pl = p - (vec2(-0.29, 0.10) + look);
  vec2 pr = p - (vec2(0.29, 0.10) + look);
  float dl = ellipse(pl, er);
  float dr = ellipse(pr, er);
  // Happy squint while talking: cut a lower ellipse out, leaving an arc.
  vec2 cut = vec2(0.0, -er.y * 0.9);
  float sl = max(dl, -ellipse(pl - cut, er * vec2(1.25, 1.05)));
  float sr = max(dr, -ellipse(pr - cut, er * vec2(1.25, 1.05)));
  float squint = clamp(uTalk, 0.0, 1.0);
  dl = mix(dl, sl, squint);
  dr = mix(dr, sr, squint);
  float eyes = 1.0 - smoothstep(-eaa, eaa, min(dl, dr));
  vec3 eyeCol = vec3(0.93, 0.99, 1.0);
  col = mix(col, eyeCol, eyes * 0.95);
  // Soft glow around the eyes.
  col += mid * 0.35 * exp(-max(min(dl, dr), 0.0) * 40.0) * (1.0 - eyes);

  // ---- halo and status comets (outside the body) --------------------------
  float halo = exp(-max(sdf, 0.0) * 30.0) * (1.0 - body) * (0.30 + uAudio * 0.35 + uHover * 0.15 + uListen * 0.15);
  vec3 haloCol = mix(mid, bright, 0.3);

  vec3 comet = vec3(0.0);
  float cometA = 0.0;
  for (int i = 0; i < 3; i++) {
    float usage = uStats.x;
    if (i == 1) usage = uStats.y;
    if (i == 2) usage = uStats.z;
    float a0 = t * (0.5 + float(i) * 0.11) + float(i) * 2.094395;
    vec3 sc = mix(vec3(0.25, 0.85, 1.0), vec3(1.0, 0.45, 0.15), smoothstep(0.55, 0.92, usage));
    for (int k = 0; k < 8; k++) {
      float tail = float(k) / 8.0;
      float a = a0 - tail * (0.12 + usage * 0.8);
      vec2 c = vec2(cos(a), sin(a)) * (R + 0.065);
      float dd = length(uv - c);
      float wgt = (1.0 - smoothstep(0.0, 0.010 + 0.004 * (1.0 - tail), dd)) * (1.0 - tail) * (0.25 + usage * 0.6);
      comet += sc * wgt;
      cometA += wgt;
    }
  }
  cometA = clamp(cometA, 0.0, 1.0) * (1.0 - body);

  col = clamp(col, 0.0, 1.0);
  // Premultiplied output. Fully transparent outside the orb's circle.
  float confine = 1.0 - smoothstep(0.465, 0.495, length(raw));
  float haloA = clamp(halo, 0.0, 1.0) * 0.6;
  vec3 rgb = col * body + haloCol * haloA + min(comet, vec3(1.0)) * (1.0 - body);
  float alpha = clamp(body + haloA + cometA, 0.0, 1.0) * confine;
  rgb = min(rgb * confine, vec3(alpha));
  gl_FragColor = vec4(rgb, alpha);
}
`;

export interface PlasmaRenderer {
  draw(u: PlasmaUniforms): void;
  destroy(): void;
}

export function createPlasma(canvas: HTMLCanvasElement): PlasmaRenderer | null {
  canvas.style.background = "transparent";
  canvas.style.backgroundColor = "transparent";
  const gl = canvas.getContext("webgl", {
    alpha: true,
    premultipliedAlpha: true,
    antialias: true,
  });
  if (!gl) return null;

  const program = build(gl, VERT, FRAG);
  if (!program) return null;

  const buffer = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const loc = gl.getAttribLocation(program, "aPos");
  gl.enableVertexAttribArray(loc);
  gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
  gl.useProgram(program);
  gl.enable(gl.BLEND);
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);

  const uniforms = {
    uRes: gl.getUniformLocation(program, "uRes"),
    uTime: gl.getUniformLocation(program, "uTime"),
    uThink: gl.getUniformLocation(program, "uThink"),
    uTalk: gl.getUniformLocation(program, "uTalk"),
    uListen: gl.getUniformLocation(program, "uListen"),
    uError: gl.getUniformLocation(program, "uError"),
    uEnergy: gl.getUniformLocation(program, "uEnergy"),
    uAudio: gl.getUniformLocation(program, "uAudio"),
    uLook: gl.getUniformLocation(program, "uLook"),
    uStretch: gl.getUniformLocation(program, "uStretch"),
    uHover: gl.getUniformLocation(program, "uHover"),
    uBlink: gl.getUniformLocation(program, "uBlink"),
    uStats: gl.getUniformLocation(program, "uStats"),
    uAlert: gl.getUniformLocation(program, "uAlert"),
  };

  return {
    draw(u) {
      // Backing store is CSS pixels times the real device pixel ratio.
      // Never draw smaller than the CSS box (the old cap made it soft).
      const rect = canvas.getBoundingClientRect();
      const css = Math.max(1, Math.round(Math.max(rect.width, rect.height) || 120));
      const scale = Math.max(1, window.devicePixelRatio || 1);
      const size = Math.max(1, Math.round(css * scale));
      if (canvas.width !== size || canvas.height !== size) {
        canvas.width = size;
        canvas.height = size;
      }
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.uniform2f(uniforms.uRes, canvas.width, canvas.height);
      gl.uniform1f(uniforms.uTime, u.time);
      gl.uniform1f(uniforms.uThink, u.think);
      gl.uniform1f(uniforms.uTalk, u.talk);
      gl.uniform1f(uniforms.uListen, u.listen);
      gl.uniform1f(uniforms.uError, u.error);
      gl.uniform1f(uniforms.uEnergy, u.energy);
      gl.uniform1f(uniforms.uAudio, u.audio);
      gl.uniform2f(uniforms.uLook, u.lookX, u.lookY);
      gl.uniform2f(uniforms.uStretch, u.stretchX, u.stretchY);
      gl.uniform1f(uniforms.uHover, u.hover);
      gl.uniform1f(uniforms.uBlink, u.blink);
      gl.uniform3f(uniforms.uStats, u.cpu, u.ram, u.disk);
      gl.uniform1f(uniforms.uAlert, u.alert);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
    destroy() {
      gl.deleteProgram(program);
      gl.deleteBuffer(buffer);
    },
  };
}

function build(gl: WebGLRenderingContext, vertSrc: string, fragSrc: string): WebGLProgram | null {
  const vert = compile(gl, gl.VERTEX_SHADER, vertSrc);
  const frag = compile(gl, gl.FRAGMENT_SHADER, fragSrc);
  if (!vert || !frag) return null;
  const program = gl.createProgram();
  if (!program) return null;
  gl.attachShader(program, vert);
  gl.attachShader(program, frag);
  gl.linkProgram(program);
  gl.deleteShader(vert);
  gl.deleteShader(frag);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    report(gl.getProgramInfoLog(program));
    gl.deleteProgram(program);
    return null;
  }
  return program;
}

function compile(gl: WebGLRenderingContext, type: number, source: string): WebGLShader | null {
  const shader = gl.createShader(type);
  if (!shader) return null;
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    report(gl.getShaderInfoLog(shader));
    gl.deleteShader(shader);
    return null;
  }
  return shader;
}
