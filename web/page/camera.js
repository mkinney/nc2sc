// The camera of the 3D view: a parallel projection that turns around the stock, Z up. Plain vector
// mathematics; original code, no library.

const RAD = Math.PI / 180;
const VIEWS = { iso: [-60, 35], top: [-90, 90], front: [-90, 0], right: [0, 0] };

export class Camera {
  constructor() {
    this.centre = [0, 0, 0];
    this.radius = 1; // half of what the view shows at zoom 1 (mm)
    this.depth = 1; // the farthest point from the centre (mm)
    this.look("iso");
  }

  look(name) {
    [this.yaw, this.pitch] = VIEWS[name];
    this.zoom = 1;
    this.pan = [0, 0];
  }

  // Turns by degrees.
  turn(yaw, pitch) {
    this.yaw = (this.yaw + yaw) % 360;
    this.pitch = Math.min(90, Math.max(-90, this.pitch + pitch));
  }

  // Zooms by `factor` and keeps the point at (x, y), in half view heights from the middle, in place.
  zoomAt(factor, x = 0, y = 0) {
    const zoom = Math.min(200, Math.max(0.2, this.zoom * factor));
    const f = zoom / this.zoom;
    this.pan = [x + (this.pan[0] - x) * f, y + (this.pan[1] - y) * f];
    this.zoom = zoom;
  }

  // Frames the box `min`..`max`; `far` is the farthest drawn point from its centre.
  frame(min, max, far) {
    this.centre = min.map((v, k) => (v + max[k]) / 2);
    this.radius = Math.hypot(...min.map((v, k) => max[k] - v)) / 2 || 1;
    this.depth = Math.max(far, this.radius) * 1.01;
  }

  // The axes of the screen in the world: right, up, and out of the screen.
  axes() {
    const [cy, sy] = [Math.cos(this.yaw * RAD), Math.sin(this.yaw * RAD)];
    const [cp, sp] = [Math.cos(this.pitch * RAD), Math.sin(this.pitch * RAD)];
    return { right: [-sy, cy, 0], up: [-sp * cy, -sp * sy, cp], out: [cp * cy, cp * sy, sp] };
  }

  // World to clip space for a view of the given width / height, column by column.
  matrix(aspect) {
    const { right, up, out } = this.axes();
    const fit = this.zoom / this.radius / Math.max(1, 1 / aspect);
    const rows = [right.map((v) => (v * fit) / aspect), up.map((v) => v * fit), out.map((v) => -v / this.depth)];
    const pan = [this.pan[0] / aspect, this.pan[1], 0];
    const m = new Float32Array(16);
    rows.forEach((r, i) => {
      for (let k = 0; k < 3; k += 1) m[k * 4 + i] = r[k];
      m[12 + i] = pan[i] - r[0] * this.centre[0] - r[1] * this.centre[1] - r[2] * this.centre[2];
    });
    m[15] = 1;
    return m;
  }
}
