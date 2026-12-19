// Grok Bot 3D renderer: one WebGL canvas, one fragment shader (shader.ts). Framework-free so the
// desktop companion and the Settings picker stills share it.

import { FRAG, VERT } from "./shader";

export interface GrokPose {
  /** Brow lift, left and right (-1 lowered .. 0 rest .. 1 raised). */
  browL: number;
  browR: number;
  /** Inner brow ends pulled down (0 .. 1). */
  furrow: number;
  /** Vertical pinch folds between the brows (0 .. 1). */
  pinch: number;
  /** Cheek mounds pushed up under the eyes (0 .. 1). */
  cheek: number;
  /** Eye openness: 0 shut, 1 normal, > 1 wide. */
  eyeOpen: number;
  /** 0 pill eyes .. 1 happy ^ ^ crescents. */
  happy: number;
  gazeX: number;
  gazeY: number;
  /** Head turn in radians. */
  yaw: number;
  pitch: number;
  roll: number;
  /** Body squash and stretch. */
  scaleX: number;
  scaleY: number;
  eyeScaleX: number;
  eyeScaleY: number;
  /** Rim glow colour and strength. */
  glow: [number, number, number];
  glowAmt: number;
}

export function restPose(): GrokPose {
  return {
    browL: 0.0,
    browR: 0.0,
    furrow: 0,
    pinch: 0,
    cheek: 0,
    eyeOpen: 1,
    happy: 0,
    gazeX: 0,
    gazeY: 0,
    yaw: 0,
    pitch: 0,
    roll: 0,
    scaleX: 1,
    scaleY: 1,
    eyeScaleX: 1,
    eyeScaleY: 1,
    glow: [0.55, 0.6, 0.8],
    glowAmt: 0,
  };
}

export interface GrokRenderer {
  ok: boolean;
  draw(pose: GrokPose): void;
  resize(cssSize: number, dpr: number): void;
  dispose(): void;
}

const UNIFORMS = [
  "uRes",
  "uRadius",
  "uTurn",
  "uSquash",
  "uBrow",
  "uCheek",
  "uEye",
  "uEyeShape",
  "uGlow",
  "uGlowAmt",
] as const;

export function createGrokRenderer(canvas: HTMLCanvasElement, preserve = false): GrokRenderer {
  const gl = canvas.getContext("webgl", { alpha: true, premultipliedAlpha: true, antialias: false, preserveDrawingBuffer: preserve, depth: false, stencil: false });
  if (!gl) return { ok: false, draw() {}, resize() {}, dispose() {} };
  const compile = (type: number, src: string) => {
    const s = gl.createShader(type)!;
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) console.warn("Grok Bot shader:", gl.getShaderInfoLog(s));
    return s;
  };
  const prog = gl.createProgram()!;
  gl.attachShader(prog, compile(gl.VERTEX_SHADER, VERT));
  gl.attachShader(prog, compile(gl.FRAGMENT_SHADER, FRAG));
  gl.bindAttribLocation(prog, 0, "aPos");
  gl.linkProgram(prog);
  const linked = gl.getProgramParameter(prog, gl.LINK_STATUS);
  gl.useProgram(prog);
  const buf = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buf);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  const u = Object.fromEntries(UNIFORMS.map((n) => [n, gl.getUniformLocation(prog, n)])) as Record<(typeof UNIFORMS)[number], WebGLUniformLocation | null>;
  gl.clearColor(0, 0, 0, 0);

  return {
    ok: !!linked,
    resize(cssSize, dpr) {
      const px = Math.max(2, Math.round(cssSize * dpr));
      if (canvas.width !== px || canvas.height !== px) {
        canvas.width = px;
        canvas.height = px;
      }
      gl.viewport(0, 0, px, px);
    },
    draw(p) {
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.uniform2f(u.uRes, canvas.width, canvas.height);
      gl.uniform1f(u.uRadius, 0.84);
      gl.uniform3f(u.uTurn, p.yaw, p.pitch, p.roll);
      gl.uniform4f(u.uSquash, p.scaleX, p.scaleY, p.eyeScaleX, p.eyeScaleY);
      gl.uniform4f(u.uBrow, p.browL, p.browR, p.furrow, p.pinch);
      gl.uniform1f(u.uCheek, p.cheek);
      gl.uniform4f(u.uEye, p.eyeOpen, p.happy, p.gazeX, p.gazeY);
      gl.uniform2f(u.uEyeShape, 0.074, 0.150);
      gl.uniform3f(u.uGlow, p.glow[0], p.glow[1], p.glow[2]);
      gl.uniform1f(u.uGlowAmt, p.glowAmt);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
    dispose() {
      gl.deleteProgram(prog);
      gl.deleteBuffer(buf);
      gl.getExtension("WEBGL_lose_context")?.loseContext();
    },
  };
}
