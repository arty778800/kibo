// Tension, the live wire mesh from Hunter Tyler's Motion Lab (ht-kinetic-motion-lab, "loop=tension"),
// ported for a desktop companion. An elastic lattice in units of one sheet width (y measured down from
// the top) is pulled by up to three contact points: each raises a dome and sends rings of creased folds
// across the sheet, and a spring solver (with a Laplacian that smooths neighbours) chases that shape.
// WebGL2 draws the sheet as lit woven cloth with a hue dye; a 2D canvas draws it when WebGL2 is missing.
//
// Changes from the page: the lattice is 64 cells (80 on the page) with 40 visible threads so the weave
// still reads at companion size, contacts carry their own strength (hover lifts gently, a press fully),
// and the sheet is always the square "Tension" sheet (no film texture or pins).

export interface Contact {
  x: number;
  y: number;
  /** Lift: 1.14 is a press on the page; hover and voice use less. */
  size?: number;
  auto?: boolean;
}

interface Point {
  x: number;
  y: number;
  amplitude: number;
}

const VERTEX = `#version 300 es
layout(location=0) in vec3 pos;
layout(location=1) in vec3 cloth;
out vec3 world;
out vec3 uv;
uniform vec2 format;
void main(){
  world=pos;
  uv=cloth;
  vec2 xy=(pos.xy/vec2(1.,format.x)-.5)*vec2(2.,-2.);
  gl_Position=vec4(xy*format.y,-pos.z,1.);
}`;

// The page's cloth shader (solid sheet branch).
const FRAGMENT = `#version 300 es
precision highp float;
in vec3 world;
in vec3 uv;
uniform vec2 cells;
uniform float dye;
out vec4 pixel;
void main(){
  vec3 n=normalize(cross(dFdy(world),dFdx(world)));
  vec2 g=uv.xy*cells;
  vec3 lines=vec3(g.x,g.y,g.x+g.y);
  vec3 gap=abs(fract(lines+.5)-.5);
  vec3 stroke=smoothstep(vec3(.035),vec3(.108)+fwidth(lines)*.28,gap);
  float thread=1.-stroke.x*stroke.y*stroke.z;
  float hill=smoothstep(.03,.24,world.z);
  float light=max(0.,dot(n,normalize(vec3(-.38,-.48,.79))));
  float spec=pow(max(0.,dot(n,normalize(vec3(-.15,-.24,.95)))),14.);
  float edge=pow(1.-abs(n.z),2.);
  float occlusion=1.-.72*clamp(uv.z,0.,1.);
  vec3 cloth=vec3(.106,.098,.13)+vec3(.46,.46,.49)*light*light;
  cloth+=vec3(.23,.24,.24)*spec+hill*vec3(.33,.35,.37);
  cloth*=occlusion*(.56+.44*smoothstep(-.025,.09,world.z));
  vec3 pigment=.54+.43*cos(vec3(0.,-2.1,2.1)+dye*.01745+world.z*4.);
  cloth*=mix(vec3(1.),pigment*1.25,min(abs(dye)*.018,1.));
  vec3 yarn=vec3(.031,.027,.049)+.115*spec+.094*edge+.044*hill;
  pixel=vec4(mix(cloth,yarn,thread),1.);
}`;

export class Fabric {
  readonly nx: number;
  readonly ny: number;
  /** Visible threads across the sheet. */
  readonly threads: number;
  /** Share of the canvas the flat sheet covers (the page uses .775 for its square sheet). */
  readonly scale: number;
  readonly height = 1;
  time = 0;
  private delay = 0;
  private hold = 0;
  private readonly contacts = new Map<string, Contact>();
  private points: Point[] = [];
  private mesh: Float32Array;
  private speed: Float32Array;
  private indices: Uint16Array;
  private gl: WebGL2RenderingContext | null = null;
  private cpu: CanvasRenderingContext2D | null = null;
  private loc: (name: string) => WebGLUniformLocation | null = () => null;

  constructor(readonly surface: HTMLCanvasElement, options: { cells?: number; threads?: number; scale?: number } = {}) {
    this.nx = options.cells ?? 64;
    this.ny = Math.round(this.nx * this.height);
    this.threads = options.threads ?? 40;
    this.scale = options.scale ?? 0.8;
    const nx = this.nx, ny = this.ny;
    const count = (nx + 1) * (ny + 1);
    this.mesh = new Float32Array(count * 6);
    this.speed = new Float32Array(count * 3);
    this.indices = new Uint16Array(nx * ny * 6);
    let k = 0;
    for (let j = 0; j <= ny; j++)
      for (let i = 0; i <= nx; i++) {
        const v = j * (nx + 1) + i;
        this.mesh.set([i / nx, (j / ny) * this.height, 0, i / nx, j / ny, 0], v * 6);
        if (i < nx && j < ny) {
          this.indices.set([v, v + 1, v + nx + 1, v + 1, v + nx + 2, v + nx + 1], k);
          k += 6;
        }
      }
    try {
      this.initGL();
    } catch {
      this.gl = null;
      this.cpu = surface.getContext("2d");
    }
  }

  get webgl() {
    return this.gl !== null;
  }

  private initGL() {
    const gl = this.surface.getContext("webgl2", { alpha: true, depth: true, antialias: true, premultipliedAlpha: true });
    if (!gl) throw Error("2D renderer");
    this.gl = gl;
    const p = gl.createProgram()!;
    const shader = (type: number, code: string) => {
      const s = gl.createShader(type)!;
      gl.shaderSource(s, code);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(s) ?? "shader");
      gl.attachShader(p, s);
    };
    shader(gl.VERTEX_SHADER, VERTEX);
    shader(gl.FRAGMENT_SHADER, FRAGMENT);
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p) ?? "link");
    gl.useProgram(p);
    this.loc = (name) => gl.getUniformLocation(p, name);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, this.indices, gl.STATIC_DRAW);
    gl.bufferData(gl.ARRAY_BUFFER, this.mesh, gl.DYNAMIC_DRAW);
    for (let i = 0; i < 2; i++) {
      gl.enableVertexAttribArray(i);
      gl.vertexAttribPointer(i, 3, gl.FLOAT, false, 24, i * 12);
    }
    gl.enable(gl.DEPTH_TEST);
    gl.clearColor(0, 0, 0, 0);
  }

  /** A contact at (u, v) in canvas units (0..1). Holds off the automatic wander for a moment. */
  touch(id: string, u: number, v: number, size?: number) {
    this.contacts.delete("mix");
    const norm = (s: number) => Math.min(1.03, Math.max(-0.03, 0.5 + (s - 0.5) / this.scale));
    this.contacts.set(id, { x: norm(u), y: norm(v) * this.height, size });
    this.delay = 2.5;
  }
  /** Keep the "mix" contact (the shared mix's x, y) for this long. */
  pin(seconds: number) {
    this.hold = seconds;
  }
  release(id: string) {
    this.contacts.delete(id);
  }
  has(id: string) {
    return this.contacts.has(id);
  }

  private drive(dt: number, playing: boolean, intensity: number) {
    if (playing) {
      this.time += dt;
      this.hold -= dt;
      if (this.hold <= 0) this.contacts.delete("mix");
    }
    const t = this.time;
    const active: Contact[] = [...this.contacts.values()].slice(0, 3);
    if (!active.length && playing) this.delay = Math.max(0, this.delay - dt);
    if (!active.length && this.delay < 1.28) {
      // The page's idle path: the lift wanders on a Lissajous curve.
      const u = 0.5 + 0.42 * Math.sin(t * 1.49 - 0.65) + 0.12 * Math.sin(t * 3.41);
      const v = 0.5 + 0.368 * Math.sin(t * 2.2 + 0.25) + 0.135 * Math.sin(t * 1.08);
      active.push({ x: u, y: v * this.height, auto: true });
    }
    for (let j = 0; j < Math.max(active.length, this.points.length); j++) {
      const target = active[j];
      const point = (this.points[j] ??= { x: target.x, y: target.y, amplitude: 0 });
      const gain = 1 - Math.exp(-dt * (target?.auto ? 5 : 17));
      if (target) {
        point.x += (target.x - point.x) * gain;
        point.y += (target.y - point.y) * gain;
      }
      const size = target ? (target.auto ? Math.min(1, (1.28 - this.delay) * 2) : (target.size ?? 1.14)) : 0;
      point.amplitude += (size * intensity - point.amplitude) * gain;
    }
    while (this.points.length && this.points[this.points.length - 1].amplitude < 0.002 && this.points.length > active.length) this.points.pop();
  }

  private solve(h: number) {
    const m = this.mesh, vel = this.speed, row = 6 * (this.nx + 1);
    const friction = Math.exp(-h * 11);
    const time = this.time;
    for (let i = 0, k = 0; i < m.length; i += 6, k += 3) {
      const x = m[i + 3], y = m[i + 4] * this.height;
      let px = x, py = y, pz = 0;
      for (const p of this.points) {
        const dx = x - p.x, dy = y - p.y, d2 = dx * dx + dy * dy;
        if (d2 > 0.43) continue;
        const d = Math.sqrt(d2 + 0.000001);
        const dome = Math.exp(-d2 * 50);
        const folds = Math.exp(-44 * (d - 0.242) ** 2) * Math.min(1, d2 * 48);
        const w = 12 * d - 2.4 * time;
        const turbulence =
          Math.sin(37 * x + 21 * y + w) + 0.75 * Math.sin(47 * y - 22 * x - w) + 0.54 * Math.sin(69 * x - 58 * y) + 0.16 * Math.cos(112 * x - 88 * y + w);
        const crease = Math.sin(70 * d + 1.4 * turbulence + 1.3 * w);
        const displacement = Math.min(p.amplitude, 1.22) * (1.2 * dome + (folds * (0.031 * crease + 0.018 * turbulence)) / d);
        px += dx * displacement;
        py += dy * displacement;
        pz += p.amplitude * (0.295 * dome + folds * (0.048 * crease + 0.026 * turbulence) + 0.023 * Math.cos(57 * d - 5 * time) * Math.exp(-d2 * 13));
      }
      const interior = i >= row && i < m.length - row && i % row !== 0 && i % row !== row - 6;
      for (let j = 0; j < 3; j++) {
        const at = i + j;
        const lap = interior ? m[at - 6] + m[at + 6] + m[at - row] + m[at + row] - 4 * m[at] : 0;
        const goal = j === 0 ? px : j === 1 ? py : pz;
        vel[k + j] = (vel[k + j] + h * ((goal - m[at]) * 710 + lap * 680)) * friction;
      }
      m[i + 5] = Math.min(1, Math.max(0, -m[i + 2] * 9 + Math.abs(vel[k + 2]) * 0.17));
    }
    for (let i = 0, k = 0; i < m.length; i += 6, k += 3) {
      m[i] += h * vel[k];
      m[i + 1] += h * vel[k + 1];
      m[i + 2] += h * vel[k + 2];
    }
  }

  /** Advance the sheet by dt seconds (already scaled by speed) without drawing. */
  step(dt: number, playing: boolean, intensity: number) {
    dt = Math.min(dt, 0.08);
    this.drive(dt, playing, intensity);
    const n = Math.ceil(dt * 100);
    for (let k = 0; k < n; k++) this.solve(dt / n);
  }

  render(dye: number) {
    const gl = this.gl;
    if (!gl) {
      this.drawThreads(dye);
      return;
    }
    gl.viewport(0, 0, this.surface.width, this.surface.height);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.uniform2f(this.loc("format"), this.height, this.scale);
    gl.uniform2f(this.loc("cells"), this.threads, this.threads);
    gl.uniform1f(this.loc("dye"), dye);
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, this.mesh);
    gl.drawElements(gl.TRIANGLES, this.indices.length, gl.UNSIGNED_SHORT, 0);
  }

  /** The page's 2D fallback for the square sheet. */
  private drawThreads(dye: number) {
    const ctx = this.cpu;
    if (!ctx) return;
    const w = ctx.canvas.width, s = w * this.scale;
    ctx.clearRect(0, 0, w, ctx.canvas.height);
    ctx.save();
    ctx.translate((w - s) * 0.5, (w - s) * 0.5);
    ctx.scale(s, s);
    const m = this.mesh, r = 6 * (this.nx + 1);
    ctx.lineWidth = 1.5 / s;
    ctx.strokeStyle = "#111019";
    for (let j = 0; j < this.ny; j++) {
      for (let i = 0; i < this.nx; i++) {
        const p = j * r + i * 6;
        const l = Math.max(9, 30 + 222 * m[p + 2] + 540 * (m[p + r + 2] - m[p + 2]));
        ctx.fillStyle = "hsl(" + dye + " " + Math.min(70, Math.abs(dye)) + "% " + l + "%)";
        ctx.beginPath();
        ctx.moveTo(m[p], m[p + 1]);
        ctx.lineTo(m[p + 6], m[p + 7]);
        ctx.lineTo(m[p + r + 6], m[p + r + 7]);
        ctx.lineTo(m[p + r], m[p + r + 1]);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
      }
    }
    ctx.restore();
  }

  dispose() {
    this.gl?.getExtension("WEBGL_lose_context")?.loseContext();
  }
}
