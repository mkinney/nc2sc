// The 3D view: the machined part and the toolpath, drawn with WebGL (no library). The vertex
// layouts are those of web/src/view.rs. Original code; WebGL 1.0 is a public Khronos standard.

import { Camera } from "./camera.js";
import { text } from "./text.js";

const PART_VERTEX = 16;
const PATH_VERTEX = 12;
const FEED = [0.12, 0.47, 0.96];
const RAPID = [0.9, 0.25, 0.18];

const PART_VS = `
attribute vec3 p; attribute vec3 n;
uniform mat4 m; uniform vec3 light; uniform vec2 z;
varying vec3 c;
void main() {
  gl_Position = m * vec4(p, 1.0);
  float lit = 0.42 + 0.58 * max(dot(normalize(n), light), 0.0);
  float h = clamp((p.z - z.x) / (z.y - z.x), 0.0, 1.0); // floors at other levels look different
  c = mix(vec3(0.36, 0.47, 0.60), vec3(0.86, 0.87, 0.88), h) * lit;
}`;
const LINE_VS = `
attribute vec3 p; uniform mat4 m; uniform vec3 colour; varying vec3 c;
void main() { gl_Position = m * vec4(p, 1.0); gl_Position.z -= 0.0005; c = colour; }`;
const FS = "precision mediump float; varying vec3 c; void main() { gl_FragColor = vec4(c, 1.0); }";

function program(gl, vertex) {
  const p = gl.createProgram();
  for (const [type, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, FS]]) {
    const s = gl.createShader(type);
    gl.shaderSource(s, source);
    gl.compileShader(s);
    gl.attachShader(p, s);
  }
  gl.linkProgram(p);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS) && !gl.isContextLost()) {
    throw new Error(text("view.shader", { error: gl.getProgramInfoLog(p) }));
  }
  return p;
}

// The farthest point of the toolpath from `centre`, so that nothing is clipped in depth.
function farthest(path, centre) {
  const f = new Float32Array(path.buffer, path.byteOffset, path.length / 4);
  let far = 0;
  for (let i = 0; i < f.length; i += 3) {
    far = Math.max(far, Math.hypot(f[i] - centre[0], f[i + 1] - centre[1], f[i + 2] - centre[2]));
  }
  return far;
}

export class View {
  #gl;
  #canvas;
  #data = null;
  #gpu = null;
  #queued = false;
  camera = new Camera();
  show = { part: true, feed: true, rapid: true };

  // Throws when the browser has no WebGL.
  constructor(canvas) {
    this.#canvas = canvas;
    this.#gl = canvas.getContext("webgl", { antialias: true });
    if (!this.#gl) throw new Error(text("view.no_webgl"));
    canvas.addEventListener("webglcontextlost", (e) => {
      e.preventDefault();
      this.#gpu = null;
    });
    canvas.addEventListener("webglcontextrestored", () => this.#upload());
    new ResizeObserver(() => this.draw()).observe(canvas);
    this.#listen();
  }

  // Shows a result: the vertices of the part and the path, and the stock's corners.
  set({ part, path, feeds, stock }) {
    this.#data = { part, path, feeds, stock };
    const centre = stock.min.map((v, k) => (v + stock.max[k]) / 2);
    this.camera.frame(stock.min, stock.max, farthest(path, centre));
    this.camera.look("iso");
    this.#upload();
  }

  clear() {
    this.#data = null;
    this.draw();
  }

  look(name) {
    this.camera.look(name);
    this.draw();
  }

  #upload() {
    const gl = this.#gl;
    if (!this.#data || gl.isContextLost()) return;
    this.#gpu ??= {
      solid: program(gl, PART_VS),
      line: program(gl, LINE_VS),
      part: gl.createBuffer(),
      path: gl.createBuffer(),
    };
    for (const name of ["part", "path"]) {
      gl.bindBuffer(gl.ARRAY_BUFFER, this.#gpu[name]);
      gl.bufferData(gl.ARRAY_BUFFER, this.#data[name], gl.STATIC_DRAW);
    }
    this.draw();
  }

  // Draws with the next frame.
  draw() {
    if (this.#queued) return;
    this.#queued = true;
    requestAnimationFrame(() => {
      this.#queued = false;
      this.#paint();
    });
  }

  #paint() {
    const [gl, canvas, gpu, data] = [this.#gl, this.#canvas, this.#gpu, this.#data];
    if (gl.isContextLost()) return;
    const scale = Math.min(window.devicePixelRatio || 1, 2);
    const [w, h] = [canvas.clientWidth, canvas.clientHeight].map((v) => Math.max(1, Math.round(v * scale)));
    if (canvas.width !== w || canvas.height !== h) Object.assign(canvas, { width: w, height: h });
    gl.viewport(0, 0, w, h);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    if (!gpu || !data) return;
    gl.enable(gl.DEPTH_TEST);
    const matrix = this.camera.matrix(w / h);
    if (this.show.part) this.#paintPart(matrix);
    gl.useProgram(gpu.line);
    gl.uniformMatrix4fv(gl.getUniformLocation(gpu.line, "m"), false, matrix);
    gl.bindBuffer(gl.ARRAY_BUFFER, gpu.path);
    this.#attribute(gpu.line, "p", gl.FLOAT, PATH_VERTEX, 0);
    const colour = gl.getUniformLocation(gpu.line, "colour");
    const all = data.path.length / PATH_VERTEX;
    for (const [on, rgb, first, count] of [
      [this.show.feed, FEED, 0, data.feeds],
      [this.show.rapid, RAPID, data.feeds, all - data.feeds],
    ]) {
      if (!on || !count) continue;
      gl.uniform3fv(colour, rgb);
      gl.drawArrays(gl.LINES, first, count);
    }
  }

  #paintPart(matrix) {
    const [gl, gpu, data] = [this.#gl, this.#gpu, this.#data];
    const { right, up, out } = this.camera.axes();
    // The light comes from over the viewer's left shoulder.
    const l = out.map((v, k) => v * 0.8 - right[k] * 0.35 + up[k] * 0.5);
    const len = Math.hypot(...l);
    gl.useProgram(gpu.solid);
    gl.uniformMatrix4fv(gl.getUniformLocation(gpu.solid, "m"), false, matrix);
    gl.uniform3fv(gl.getUniformLocation(gpu.solid, "light"), l.map((v) => v / len));
    gl.uniform2f(gl.getUniformLocation(gpu.solid, "z"), data.stock.min[2], data.stock.max[2]);
    gl.bindBuffer(gl.ARRAY_BUFFER, gpu.part);
    this.#attribute(gpu.solid, "p", gl.FLOAT, PART_VERTEX, 0);
    this.#attribute(gpu.solid, "n", gl.BYTE, PART_VERTEX, 12);
    gl.drawArrays(gl.TRIANGLES, 0, data.part.length / PART_VERTEX);
    gl.disableVertexAttribArray(gl.getAttribLocation(gpu.solid, "n"));
  }

  #attribute(prog, name, type, stride, offset) {
    const gl = this.#gl;
    const at = gl.getAttribLocation(prog, name);
    gl.enableVertexAttribArray(at);
    gl.vertexAttribPointer(at, 3, type, false, stride, offset);
  }

  // Drag turns, a right or Shift drag moves, the wheel and two fingers zoom, and so do the keys.
  #listen() {
    const canvas = this.#canvas;
    const down = new Map();
    const half = () => canvas.clientHeight / 2 || 1;
    const spot = (e) => {
      const r = canvas.getBoundingClientRect();
      return [(e.clientX - r.left - r.width / 2) / half(), -(e.clientY - r.top - r.height / 2) / half()];
    };
    canvas.addEventListener("pointerdown", (e) => {
      canvas.setPointerCapture(e.pointerId);
      down.set(e.pointerId, [e.clientX, e.clientY]);
    });
    for (const end of ["pointerup", "pointercancel"]) {
      canvas.addEventListener(end, (e) => down.delete(e.pointerId));
    }
    canvas.addEventListener("pointermove", (e) => {
      const last = down.get(e.pointerId);
      if (!last) return;
      const [dx, dy] = [e.clientX - last[0], e.clientY - last[1]];
      const other = [...down.entries()].find(([id]) => id !== e.pointerId)?.[1];
      down.set(e.pointerId, [e.clientX, e.clientY]);
      if (other) {
        const apart = (p) => Math.hypot(p[0] - other[0], p[1] - other[1]) || 1;
        this.camera.zoomAt(apart([e.clientX, e.clientY]) / apart(last));
        this.#move(dx / 2, dy / 2);
      } else if (e.shiftKey || e.buttons & 6) this.#move(dx, dy);
      else this.camera.turn(-dx * 0.4, dy * 0.4);
      this.draw();
    });
    canvas.addEventListener("contextmenu", (e) => e.preventDefault());
    canvas.addEventListener("wheel", (e) => {
      e.preventDefault();
      this.camera.zoomAt(Math.exp(-e.deltaY * (e.deltaMode ? 0.05 : 0.0015)), ...spot(e));
      this.draw();
    }, { passive: false });
    const keys = {
      ArrowLeft: () => this.camera.turn(10, 0),
      ArrowRight: () => this.camera.turn(-10, 0),
      ArrowUp: () => this.camera.turn(0, 10),
      ArrowDown: () => this.camera.turn(0, -10),
      "+": () => this.camera.zoomAt(1.25),
      "=": () => this.camera.zoomAt(1.25),
      "-": () => this.camera.zoomAt(0.8),
      0: () => this.camera.look("iso"),
    };
    canvas.addEventListener("keydown", (e) => {
      if (!keys[e.key] || e.ctrlKey || e.metaKey) return;
      e.preventDefault();
      keys[e.key]();
      this.draw();
    });
  }

  #move(dx, dy) {
    const half = this.#canvas.clientHeight / 2 || 1;
    this.camera.pan[0] += dx / half;
    this.camera.pan[1] -= dy / half;
  }
}
