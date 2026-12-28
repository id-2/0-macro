// Sample the launcher's glass and R at each output resolution. Coverage is
// half a physical pixel at an edge, even on small menu and tab icons.
// Sharp handles PNG and the separate system-tinted call template.
const { abs, hypot, max, min, round } = Math;
const clip = (v) => min(1, max(0, v));
const white = [255, 255, 255];

function color(hex) {
  if (hex === 'white' || hex === '#fff') return white;
  if (!/^#[0-9a-f]{6}$/i.test(hex)) throw new Error('Unsupported master color');
  return hex.slice(1).match(/../g).map((n) => Number.parseInt(n, 16));
}

function gradient(svg, id) {
  const body = svg.split(`<linearGradient id="${id}"`)[1].split('</linearGradient>')[0];
  const stops = body.match(/<stop [^>]+\/>/g).map((tag) => ({
    at: Number(tag.match(/offset="([^"]+)"/)?.[1] ?? 0),
    rgb: color(tag.match(/stop-color="([^"]+)"/)[1]),
  }));
  return (t) => {
    if (t <= stops[0].at) return stops[0].rgb;
    for (let i = 1; i < stops.length; i++) {
      const a = stops[i - 1];
      const b = stops[i];
      if (t <= b.at) {
        const u = (t - a.at) / (b.at - a.at);
        return a.rgb.map((v, j) => v + (b.rgb[j] - v) * u);
      }
    }
    return stops.at(-1).rgb;
  };
}

function segment(x, y, left, top, right, bottom) {
  x -= left;
  y -= top;
  const dx = right - left;
  const dy = bottom - top;
  const t = clip((x * dx + y * dy) / (dx * dx + dy * dy));
  return hypot(x - dx * t, y - dy * t);
}

module.exports = function clear(svg, path, weight) {
  // The master has four straight strokes and a semicircular bowl. Refuse
  // a changed topology instead of silently sampling the wrong segments.
  const values = path.match(/-?[\d.]+/g).map(Number);
  if (path.replace(/[-\d. ]/g, '') !== 'MVMHCSHML' || values.length !== 21) {
    throw new Error('Update the launcher sampler for the new path');
  }
  const [left, top, bottom] = values;
  const cx = values[5];
  const right = values[10];
  const cy = values[11];
  const bar = values[15];
  const leg = values[17];
  const radius = round((right - cx) * 100) / 100;
  const paper = gradient(svg, 'ice');
  const rim = gradient(svg, 'rox-edge');
  const ink = gradient(svg, 'rox-metal');
  const edge = rim(0.38);
  const shade = ink(0.51);
  const blue = ink(0.21);
  const shadow = color(svg.match(/<use [^>]*?stroke="([^"]+)"/)[1]);
  const opacity = Number(svg.match(/fill-opacity="([^"]+)"/)[1]);
  const firstRect = svg.match(/<rect [^>]+\/>/)[0];
  const rx = Number(firstRect.match(/rx="([^"]+)"/)[1]);
  const corner = round((rx + Number(firstRect.match(/ x="([^"]+)"/)[1])) * 100) / 100;
  const flat = 50 - corner;

  return function draw(size, kind) {
    const inset = kind === 'mac' ? round(size * 0.1) : 0;
    const scale = (size - 2 * inset) / 100;
    const square = kind === 'apple' || kind === 'mask';
    const channels = square ? 3 : 4;
    const pixels = new Uint8Array(size * size * channels);
    function glyph(x, y) {
      const d = min(
        segment(x, y, left, top, left, bottom),
        segment(x, y, left, top, cx, top),
        segment(x, y, left, bar, cx, bar),
        segment(x, y, leg, bar, right, bottom),
        x < cx ? Infinity : abs(hypot(x - cx, y - cy) - radius)
      );
      return clip(0.5 + (weight / 2 - d) * scale);
    }

    // Composite premultiplied channels. Store straight alpha only once.
    let r, g, b, a;
    function over(rgb, value) {
      const alpha = clip(value);
      if (alpha === 0) return;
      const rest = 1 - alpha;
      r = rgb[0] * alpha + rest * r;
      g = rgb[1] * alpha + rest * g;
      b = rgb[2] * alpha + rest * b;
      a = alpha + rest * a;
    }
    function glass(x, y) {
      const dx = abs(x - 50) - flat;
      const dy = abs(y - 50) - flat;
      const d = kind === 'round'
        ? 50 - hypot(x - 50, y - 50)
        : corner - (hypot(max(dx, 0), max(dy, 0)) + min(0, max(dx, dy)));
      if (!square && d <= -0.5 / scale) return;
      over(paper(y / 100), square ? 1 : opacity);
      if (!square) {
        const v = hypot(x - 50, y - 40) / 63;
        over(edge, 0.18 * clip((v - 0.55) / 0.3));
        over(white, 0.55 * clip((v - 0.85) / 0.15));
      }

      over(white, 0.92 * clip(1 - hypot(x - 21, y - 18) / 57));
      const z = ((x - 23) * 49 + (y - 4) * 79) / 8642;
      const sheen = z < 0.4 ? (0.4 - z) / 0.12 : (z - 0.4) / 0.18;
      over(white, 0.42 * clip(1 - sheen) * (z > 0.415 ? 0.52 : 1));
      over(blue, 0.22 * clip(1 - abs(0.9 - z) / 0.3));
      if (square) return;

      const border = (at, half) => clip(0.5 + (half - abs(d - at)) * scale);
      over(edge, 0.68 * clip(0.5 + (1.25 - d) * scale));
      over(rim(((x - 16) * 0.66 + y) / 143.56), 0.85 * border(1.25, 0.88));
      over(white, 0.63 * border(3.3, 0.3));
      over(white, 0.6 * border(5.2, 0.57) * clip((y < 50 ? 20 - y : y - 83) / 6));
      const coverage = clip(d * scale + 0.5);
      a *= coverage;
      r *= coverage;
      g *= coverage;
      b *= coverage;
    }

    let k = 0;
    for (let row = 0; row < size; row++) {
      for (let col = 0; col < size; col++) {
        let x = (col + 0.5 - inset) / scale;
        let y = (row + 0.5 - inset) / scale;
        r = g = b = a = 0;
        if (kind !== 'foreground') glass(x, y);
        if (kind === 'mask' || kind === 'foreground') {
          const factor = kind === 'foreground' ? 1.5 : 1 / 0.9;
          x = (x - 50) * factor + 50;
          y = (y - 50) * factor + 50;
        }
        if (x >= 16 && x <= 84 && y >= 16 && y <= 86) {
          const light = ((x - 29) * 34 + (y - 16) * 69) / (34 * 34 + 69 * 69);
          over(shadow, 0.16 * glyph(x, y - 2.15));
          over(shade, glyph(x, y - 0.92));
          over(white, glyph(x, y + 0.55));
          over(ink(light), glyph(x, y));
        }
        pixels[k++] = round(clip(r / (a || 1) / 255) * 255);
        pixels[k++] = round(clip(g / (a || 1) / 255) * 255);
        pixels[k++] = round(clip(b / (a || 1) / 255) * 255);
        if (channels === 4) pixels[k++] = round(a * 255);
      }
    }
    return { pixels, channels };
  };
};
