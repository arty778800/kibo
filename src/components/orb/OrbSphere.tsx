// OrbSphere: the built-in orb, Sidekix's own WebGL2 renderer (v0.8.34).
// A glass sphere with soft light ribbons flowing inside it, a fresnel rim, a highlight and a halo.
// Mood is driven through props (energy, level, hue, colours); values ease toward their targets so
// mood changes glide. The loop runs on requestAnimationFrame, so frameCap.ts paces it while idle.
// Written for Sidekix from standard techniques (value noise, fbm, fresnel). No third-party code.

import { useEffect, useRef, type CSSProperties } from "react";

export interface OrbSphereProps {
  /** Seven colours, dark to light. */
  colors?: string[];
  /** How lively the ribbons are, 0..1+. */
  energy?: number;
  /** Speed multiplier for the flow. */
  speed?: number;
  /** Mic or voice level, 0..1. */
  level?: number;
  /** Shows the listening ring. */
  listening?: boolean;
  /** Hue turn, 0..1. */
  hueShift?: number;
  /** Sphere radius as a share of the box (0..1). */
  glassSize?: number;
  /** Lean toward the pointer. */
  interactive?: boolean;
  /** A ripple on pointer down. */
  clickPulse?: boolean;
  /** Grow in when first shown. */
  intro?: boolean;
  maxDevicePixelRatio?: number;
  className?: string;
  style?: CSSProperties;
}

export const ORB_COLORS = ["#071330", "#16348f", "#2563eb", "#22c3d6", "#3ee0c8", "#a78bfa", "#f4f1ea"];

const VERT = `#version 300 es
in vec2 aPos;
void main() { gl_Position = vec4(aPos, 0.0, 1.0); }
`;

const FRAG = `#version 300 es
precision highp float;
uniform vec2 uRes;
uniform float uTime;
uniform float uRadius;
uniform float uEnergy;
uniform float uLevel;
uniform float uListen;
uniform float uHue;
uniform vec2 uLean;
uniform float uIntro;
uniform float uPulse;
uniform vec3 uPal[7];
out vec4 outColor;

vec3 hueTurn(vec3 c, float a) {
  const vec3 k = vec3(0.57735);
  float ca = cos(a);
  float sa = sin(a);
  return c * ca + cross(k, c) * sa + k * dot(k, c) * (1.0 - ca);
}
float hash(vec3 p) {
  p = fract(p * 0.3183099 + 0.1);
  p *= 17.0;
  return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}
float vnoise(vec3 x) {
  vec3 i = floor(x);
  vec3 f = fract(x);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(mix(hash(i), hash(i + vec3(1, 0, 0)), f.x), mix(hash(i + vec3(0, 1, 0)), hash(i + vec3(1, 1, 0)), f.x), f.y),
             mix(mix(hash(i + vec3(0, 0, 1)), hash(i + vec3(1, 0, 1)), f.x), mix(hash(i + vec3(0, 1, 1)), hash(i + vec3(1, 1, 1)), f.x), f.y), f.z);
}
float fbm(vec3 p) {
  float s = 0.0;
  float a = 0.5;
  for (int i = 0; i < 4; i++) {
    s += a * vnoise(p);
    p = p * 2.03 + vec3(1.7, 9.2, 3.1);
    a *= 0.5;
  }
  return s;
}
vec3 pal(float t) {
  t = clamp(t, 0.0, 1.0) * 6.0;
  int i = int(floor(t));
  float f = fract(t);
  return mix(uPal[min(i, 6)], uPal[min(i + 1, 6)], smoothstep(0.0, 1.0, f));
}

void main() {
  vec2 p = (gl_FragCoord.xy - 0.5 * uRes) / (0.5 * min(uRes.x, uRes.y));
  float t = uTime;
  float R = max(uRadius * uIntro * (1.0 + 0.05 * uLevel + 0.015 * sin(t * 1.3) * (0.5 + uEnergy)), 1e-3);
  vec2 q = (p - uLean * 0.04) / R;
  float d = length(q);
  vec3 glowCol = pal(0.62);
  float halo = exp(-max(d - 1.0, 0.0) * 6.0) * (0.10 + 0.25 * uEnergy + 0.45 * uLevel);
  float pr = 1.0 + (1.0 - uPulse) * 0.55;
  float pulse = uPulse * exp(-pow((d - pr) * 9.0, 2.0)) * 0.8;

  vec3 col = vec3(0.0);
  float alpha = 0.0;
  float inside = 1.0 - smoothstep(0.975, 1.0, d);
  if (d < 1.0) {
    float z = sqrt(max(1.0 - d * d, 0.0));
    vec3 n = vec3(q, z);
    float ca = cos(t * 0.17);
    float sa = sin(t * 0.17);
    vec3 s = vec3(ca * n.x + sa * n.z, n.y, -sa * n.x + ca * n.z);
    s.xy += uLean * 0.3;
    vec3 inner = s * (0.55 + 0.45 * z);
    float warp = fbm(inner * 1.7 + vec3(0.0, t * 0.11, t * 0.23));
    float amp = 0.35 + 0.55 * uEnergy + 0.7 * uLevel;
    float w = 0.05 + 0.05 * uEnergy + 0.09 * uLevel;
    vec3 acc = vec3(0.0);
    for (int i = 0; i < 6; i++) {
      float fi = float(i);
      vec3 axis = normalize(vec3(sin(fi * 2.1 + 0.3), cos(fi * 1.7 + 1.1), sin(fi * 0.9 + 2.0)));
      float ph = dot(inner, axis) * 3.1 + warp * 2.6 * amp + t * (0.33 + 0.1 * fi) + fi * 1.3;
      float line = w / (abs(sin(ph)) + w);
      line *= line;
      acc += pal(0.3 + 0.7 * fract(fi / 6.0 + warp * 0.35 + 0.03 * t)) * line;
    }
    acc *= 0.45 + 0.8 * uEnergy + 0.9 * uLevel;
    col = pal(0.05) * (0.55 + 0.45 * z) + pal(0.25) * 0.25 * z + acc * (0.3 + 0.7 * z);
    float fres = pow(1.0 - z, 2.6);
    col += pal(0.8) * fres * 0.75;
    vec2 hl = q - vec2(-0.34, 0.4);
    col += vec3(1.0) * exp(-dot(hl, hl) * 16.0) * 0.45;
    float ringR = 0.8 + 0.05 * sin(t * 4.0) + 0.12 * uLevel;
    col += pal(0.7) * uListen * exp(-pow((d - ringR) * 13.0, 2.0)) * (0.35 + 0.65 * uLevel);
    alpha = inside * (0.86 + 0.14 * z);
  }
  col = hueTurn(col, uHue * 6.2831853);
  glowCol = hueTurn(glowCol, uHue * 6.2831853);
  float g = (halo * (1.0 - inside) + pulse) * uIntro;
  vec3 rgb = col * alpha + glowCol * g;
  float a = clamp(alpha + g * 0.75, 0.0, 1.0);
  outColor = vec4(min(rgb, vec3(a)), a);
}
`;

function hexRgb(hex: string): [number, number, number] {
  const h = hex.replace("#", "");
  const full = h.length === 3 ? h.split("").map((c) => c + c).join("") : h.padEnd(6, "0").slice(0, 6);
  const n = parseInt(full, 16);
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}

function palette(colors: string[] | undefined): Float32Array {
  const list = colors && colors.length > 0 ? colors : ORB_COLORS;
  const out = new Float32Array(21);
  for (let i = 0; i < 7; i++) out.set(hexRgb(list[Math.min(i, list.length - 1)]), i * 3);
  return out;
}

export default function OrbSphere({
  colors,
  energy = 0.3,
  speed = 1,
  level = 0,
  listening = false,
  hueShift = 0,
  glassSize = 0.78,
  interactive = true,
  clickPulse = true,
  intro = true,
  maxDevicePixelRatio = 2,
  className,
  style,
}: OrbSphereProps) {
  const rootRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const target = useRef({ energy, speed, level, listen: listening ? 1 : 0, hue: hueShift, radius: glassSize * 0.95, pal: palette(colors) });
  target.current = { energy, speed, level, listen: listening ? 1 : 0, hue: hueShift, radius: glassSize * 0.95, pal: palette(colors) };
  const opts = useRef({ interactive, clickPulse, intro, maxDevicePixelRatio });
  opts.current = { interactive, clickPulse, intro, maxDevicePixelRatio };

  useEffect(() => {
    const root = rootRef.current;
    const canvas = canvasRef.current;
    if (!root || !canvas) return;
    const gl = canvas.getContext("webgl2", { alpha: true, premultipliedAlpha: true, antialias: false });
    if (!gl) return;

    const compile = (type: number, src: string) => {
      const sh = gl.createShader(type)!;
      gl.shaderSource(sh, src);
      gl.compileShader(sh);
      if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) console.warn("OrbSphere shader:", gl.getShaderInfoLog(sh));
      return sh;
    };
    const program = gl.createProgram()!;
    gl.attachShader(program, compile(gl.VERTEX_SHADER, VERT));
    gl.attachShader(program, compile(gl.FRAGMENT_SHADER, FRAG));
    gl.linkProgram(program);
    gl.useProgram(program);
    const buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const loc = gl.getAttribLocation(program, "aPos");
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
    const u = (name: string) => gl.getUniformLocation(program, name);
    const U = {
      res: u("uRes"), time: u("uTime"), radius: u("uRadius"), energy: u("uEnergy"), level: u("uLevel"),
      listen: u("uListen"), hue: u("uHue"), lean: u("uLean"), intro: u("uIntro"), pulse: u("uPulse"), pal: u("uPal[0]"),
    };

    const cur = { energy: target.current.energy, level: 0, listen: 0, hue: target.current.hue, radius: target.current.radius, pal: Float32Array.from(target.current.pal) };
    const lean = { x: 0, y: 0, tx: 0, ty: 0 };
    let time = Math.random() * 100;
    let last = performance.now();
    const born = performance.now();
    let pulseAt = -1e9;
    let frame = 0;
    let lost = false;

    const resize = () => {
      const dpr = Math.min(window.devicePixelRatio || 1, opts.current.maxDevicePixelRatio);
      const w = Math.max(1, Math.round(root.clientWidth * dpr));
      const h = Math.max(1, Math.round(root.clientHeight * dpr));
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
      }
    };
    resize();
    const ro = new ResizeObserver(resize);
    ro.observe(root);

    const onMove = (event: PointerEvent) => {
      if (!opts.current.interactive) return;
      const rect = root.getBoundingClientRect();
      const half = Math.max(1, Math.min(rect.width, rect.height) / 2);
      lean.tx = Math.max(-1, Math.min(1, (event.clientX - (rect.left + rect.width / 2)) / (half * 2)));
      lean.ty = Math.max(-1, Math.min(1, -(event.clientY - (rect.top + rect.height / 2)) / (half * 2)));
    };
    const onLeave = () => {
      lean.tx = 0;
      lean.ty = 0;
    };
    const onDown = () => {
      if (opts.current.clickPulse) pulseAt = performance.now();
    };
    root.addEventListener("pointermove", onMove);
    root.addEventListener("pointerleave", onLeave);
    root.addEventListener("pointerdown", onDown);
    const onLost = (event: Event) => {
      event.preventDefault();
      lost = true;
      cancelAnimationFrame(frame);
    };
    canvas.addEventListener("webglcontextlost", onLost);

    const draw = (now: number) => {
      if (lost) return;
      const dt = Math.min(0.05, Math.max(0, (now - last) / 1000));
      last = now;
      const tg = target.current;
      const k = 1 - Math.exp(-dt * 6);
      cur.energy += (tg.energy - cur.energy) * k;
      cur.level += (tg.level - cur.level) * (1 - Math.exp(-dt * 14));
      cur.listen += (tg.listen - cur.listen) * k;
      cur.hue += (tg.hue - cur.hue) * k;
      cur.radius += (tg.radius - cur.radius) * k;
      for (let i = 0; i < 21; i++) cur.pal[i] += (tg.pal[i] - cur.pal[i]) * (1 - Math.exp(-dt * 8));
      lean.x += (lean.tx - lean.x) * k;
      lean.y += (lean.ty - lean.y) * k;
      time += dt * tg.speed * (0.8 + cur.energy * 0.6);
      const introT = opts.current.intro ? Math.min(1, (now - born) / 900) : 1;
      const c1 = 1.70158;
      const introE = introT >= 1 ? 1 : 1 + (c1 + 1) * Math.pow(introT - 1, 3) + c1 * Math.pow(introT - 1, 2);
      const pulseT = (now - pulseAt) / 650;
      const pulse = pulseT >= 0 && pulseT < 1 ? 1 - pulseT : 0;

      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.uniform2f(U.res, canvas.width, canvas.height);
      gl.uniform1f(U.time, time);
      gl.uniform1f(U.radius, cur.radius);
      gl.uniform1f(U.energy, cur.energy);
      gl.uniform1f(U.level, cur.level);
      gl.uniform1f(U.listen, cur.listen);
      gl.uniform1f(U.hue, cur.hue);
      gl.uniform2f(U.lean, lean.x, lean.y);
      gl.uniform1f(U.intro, Math.max(0, introE));
      gl.uniform1f(U.pulse, pulse);
      gl.uniform3fv(U.pal, cur.pal);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      frame = requestAnimationFrame(draw);
    };
    frame = requestAnimationFrame(draw);

    return () => {
      cancelAnimationFrame(frame);
      ro.disconnect();
      root.removeEventListener("pointermove", onMove);
      root.removeEventListener("pointerleave", onLeave);
      root.removeEventListener("pointerdown", onDown);
      canvas.removeEventListener("webglcontextlost", onLost);
      gl.deleteBuffer(buf);
      gl.deleteProgram(program);
    };
  }, []);

  return (
    <div ref={rootRef} className={className} style={style}>
      <canvas ref={canvasRef} style={{ width: "100%", height: "100%", display: "block" }} aria-hidden="true" />
    </div>
  );
}
