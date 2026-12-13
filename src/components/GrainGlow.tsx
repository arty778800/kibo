import { useEffect, useRef, useState } from "react";

// designs.here "Grain glow": WebGL fbm cloud + film grain. The shader is the designs.here original, unchanged.
// Sidekix changes (v0.8.3): fills the panel (inset 0) instead of a 720px centred section; runs only
// while `active` (panel open and visible) and the document is visible; about 30 fps; the accent
// colour is read once and again on resize or theme change; devicePixelRatio 1; the GL context is
// freed when it stops; solid #0d0c16 when WebGL is unavailable.
const FRAGMENT = `precision highp float;
uniform vec2 u_size;
uniform float u_time;
uniform vec3 u_colour;
#define PX (1.0 / u_size.y)

float hash(vec2 p) {
  return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}
float noise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}
float fbm(vec2 p) {
  float value = 0.0;
  float weight = 0.5;
  for (int i = 0; i < 5; i++) {
    value += weight * noise(p);
    p = p * 2.02 + vec2(17.1, 9.2);
    weight *= 0.5;
  }
  return value;
}
float grain() {
  return hash(gl_FragCoord.xy * 0.731 + floor(u_time * 12.0) * 1.37) - 0.5;
}

vec3 scene(vec2 uv, float aspect, float t, vec3 colour) {
  vec2 p = vec2(uv.x * aspect, uv.y);
  vec2 bend = vec2(noise(p * 0.7 + vec2(t * 0.05, 0.0)), noise(p * 0.7 + vec2(4.7, t * 0.04)));
  float cloud = noise(p * 0.95 + bend * 1.9 + vec2(-t * 0.03, t * 0.02)) * 0.75 + noise(p * 1.7 - bend + 3.0) * 0.25;
  cloud = smoothstep(0.36, 0.72, cloud);

  vec3 night = vec3(0.045, 0.045, 0.085);
  vec3 pale = mix(colour, vec3(1.0, 0.8, 0.95), 0.74);
  vec3 c = mix(night, colour, smoothstep(0.0, 0.5, cloud));
  c = mix(c, pale, smoothstep(0.45, 1.0, cloud));
  return c + grain() * (0.1 + 0.22 * cloud);
}

void main() {
  vec2 uv = gl_FragCoord.xy / u_size;
  gl_FragColor = vec4(scene(uv, u_size.x / u_size.y, u_time, u_colour), 1.0);
}`;

const VERTEX = "attribute vec2 corner; void main() { gl_Position = vec4(corner, 0.0, 1.0); }";
const FRAME_MS = 1000 / 30;

/**
 * Background layer for the chat and settings panel. Absolutely positioned, so the parent must be
 * positioned; put the panel content after it in the DOM so it paints on top.
 */
export function GrainGlow({ active }: { active: boolean }) {
  const hostRef = useRef<HTMLDivElement>(null);
  const [visible, setVisible] = useState(() => !document.hidden);

  useEffect(() => {
    const onVisibility = () => setVisible(!document.hidden);
    document.addEventListener("visibilitychange", onVisibility);
    return () => document.removeEventListener("visibilitychange", onVisibility);
  }, []);

  const running = active && visible;

  useEffect(() => {
    const host = hostRef.current;
    if (!running || !host) return;
    // A fresh canvas each run, so a freed context is never reused.
    const canvas = document.createElement("canvas");
    canvas.className = "dh-glow-art";
    canvas.setAttribute("aria-hidden", "true");
    host.appendChild(canvas);
    const gl = canvas.getContext("webgl", { antialias: false });
    if (!gl) {
      canvas.remove();
      return;
    }
    const compile = (type: number, source: string) => {
      const part = gl.createShader(type)!;
      gl.shaderSource(part, source);
      gl.compileShader(part);
      return part;
    };
    const program = gl.createProgram()!;
    gl.attachShader(program, compile(gl.VERTEX_SHADER, VERTEX));
    gl.attachShader(program, compile(gl.FRAGMENT_SHADER, FRAGMENT));
    gl.linkProgram(program);
    gl.useProgram(program);
    const buffer = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const corner = gl.getAttribLocation(program, "corner");
    gl.enableVertexAttribArray(corner);
    gl.vertexAttribPointer(corner, 2, gl.FLOAT, false, 0, 0);
    const size = gl.getUniformLocation(program, "u_size");
    const time = gl.getUniformLocation(program, "u_time");
    const tone = gl.getUniformLocation(program, "u_colour");

    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    let frame = 0;
    let timer = 0;
    let last = -Infinity;
    let colourDirty = true;
    let colour: [number, number, number] = [0x5b / 255, 0x54 / 255, 0xf5 / 255];

    const readColour = () => {
      const css = getComputedStyle(canvas).color;
      const parts = (css.match(/[\d.]+/g) ?? []).slice(0, 3).map(Number);
      if (parts.length === 3) {
        const rgb = css.startsWith("color(") ? parts : parts.map((part) => part / 255);
        colour = [rgb[0], rgb[1], rgb[2]];
      }
      colourDirty = false;
    };

    const draw = (now: number) => {
      frame = 0;
      last = now;
      if (colourDirty) readColour();
      gl.uniform3fv(tone, colour);
      gl.uniform2f(size, canvas.width, canvas.height);
      gl.uniform1f(time, still ? 8 : now / 1000);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      if (!still) schedule();
    };
    // About 30 fps: wait out the rest of the frame on a timer, then draw on the next vsync.
    const schedule = () => {
      if (frame || timer) return;
      const wait = Math.max(0, FRAME_MS - (performance.now() - last) - 4);
      timer = window.setTimeout(() => {
        timer = 0;
        frame = requestAnimationFrame(draw);
      }, wait);
    };
    const start = () => {
      if (!frame && !timer) frame = requestAnimationFrame(draw);
    };

    const sized = new ResizeObserver(() => {
      canvas.width = canvas.clientWidth * 1;
      canvas.height = canvas.clientHeight * 1;
      gl.viewport(0, 0, canvas.width, canvas.height);
      colourDirty = true;
      start();
    });
    const themed = new MutationObserver(() => {
      colourDirty = true;
      start();
    });
    sized.observe(canvas);
    themed.observe(document.documentElement, { attributes: true, attributeFilter: ["class", "style", "data-theme"] });
    themed.observe(host, { attributes: true, attributeFilter: ["class", "style"] });

    return () => {
      cancelAnimationFrame(frame);
      window.clearTimeout(timer);
      sized.disconnect();
      themed.disconnect();
      gl.deleteBuffer(buffer);
      gl.deleteProgram(program);
      gl.getExtension("WEBGL_lose_context")?.loseContext();
      canvas.remove();
    };
  }, [running]);

  return <div ref={hostRef} className="dh-glow" aria-hidden="true" />;
}
