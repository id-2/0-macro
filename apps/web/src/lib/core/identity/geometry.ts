// Rox geometry, from the single-stroke mode of the Rox One editor.
// All contours share the same topology so that even open strokes can fold
// into a closed letter without opacity swaps or changes in stroke width.
type Point = number[];
type Stroke = Point[];
type Shape = Stroke[];
// The design space is two units across. Four paths with two cubic arcs each.
// A shared SVG pen, never a transform of a stroked path, carries ink weight.
const pi = Math.PI,
  clamp = (x: number) => Math.max(0, Math.min(1, x));
const ease = (x: number) => {
  x = clamp(x);
  return x * x * (3 - 2 * x);
};
const L = (a: number, b: number, t: number) => a + (b - a) * t,
  between = (a: Point, b: Point, t: number) => a.map((v, i) => L(v, b[i], t));
const point = (a: number, r = 1) => [r * Math.cos(a), r * Math.sin(a)];
const rot = ([x, y]: Point, a: number) => [
  Math.cos(a) * x - Math.sin(a) * y,
  Math.sin(a) * x + Math.cos(a) * y,
];
const line = (a: Point, b: Point) => [
  a,
  between(a, b, 1 / 3),
  between(a, b, 2 / 3),
  b,
];
const join = (a: Stroke, b: Stroke) => [...a, ...b.slice(1)];
const bent = (a: Point, b: Point, c: Point) => join(line(a, b), line(b, c));
const bar = (a: Point, b: Point) => bent(a, between(a, b, 0.5), b);
const curve = (a: Point, b: Point, c: Point, d: Point) => {
  const e = between(a, b, 0.5),
    f = between(b, c, 0.5),
    g = between(c, d, 0.5),
    h = between(e, f, 0.5),
    i = between(f, g, 0.5);
  return [a, e, h, between(h, i, 0.5), i, g, d];
};
const arc = (
  x: number,
  y: number,
  rx: number,
  ry: number,
  a: number,
  b: number
) => {
  const v = (4 / 3) * Math.tan((b - a) / 4);
  const p = (k: number, m: number) => [
    x + rx * (Math.cos(k) - m * Math.sin(k)),
    y + ry * (Math.sin(k) + m * Math.cos(k)),
  ];
  return [p(a, 0), p(a, v), p(b, -v), p(b, 0)];
};
const corner = (a: number, b: number) =>
  join(arc(0, 0, 1, 1, a, (b + a) / 2), arc(0, 0, 1, 1, (b + a) / 2, b));
const [TL, TR, BR, BL] = [
    [-1, -1],
    [1, -1],
    [1, 1],
    [-1, 1],
  ],
  N = [0, -1],
  W = [-1, 0],
  E = [1, 0],
  D = [0, 1],
  C = [0, 0];
const circle = [
  corner(-0.75 * pi, -1.25 * pi),
  corner(-0.75 * pi, -0.25 * pi),
  corner(-0.25 * pi, 0.25 * pi),
  corner(0.75 * pi, 0.25 * pi),
];
const cross = [bent(TL, C, C), bent(C, C, TR), bent(C, C, BR), bent(BL, C, C)];
// A fillet at the shoulder turns the top of the stem into the bowl.
// Both joins stay on the stem as it unfolds into the left arc of O.
const shoulder = 0.3;
const stemJoin = 0.5 + (0.5 * (1.11 - shoulder)) / (2 - shoulder);
const rShape = [
  join(
    arc(-1 + shoulder, -1 + shoulder, shoulder, shoulder, -pi / 2, -pi),
    line([-1, -1 + shoulder], BL)
  ),
  join(line([-1 + shoulder, -1], [0.445, -1]), arc(0.445, -0.445, 0.555, 0.555, -pi / 2, 0)),
  join(
    arc(0.445, -0.445, 0.555, 0.555, 0, pi / 2),
    line([0.445, 0.11], [0.085, 0.11])
  ),
  bent([-1, 0.11], [0.085, 0.11], BR),
];
const plus = [bent(W, C, C), bent(C, C, N), bent(C, C, E), bent(D, C, C)];
const _rect = [bar(TL, BL), bar(TL, TR), bar(TR, BR), bar(BL, BR)];
const arrow = [
  bar(TL, [-1, 0.54]),
  bar(TL, [0.54, -1]),
  bar(TL, C),
  bar(C, BR),
];
const map = (s: Shape, fn: (p: Point, j: number, k: number) => Point) =>
  s.map((p, i) => p.map((x, k) => fn(x, i, k)));
const rotate = (p: Shape, a: number) => map(p, (x) => rot(x, a));
const mix = (
  a: Shape,
  b: Shape,
  u: number | ((j: number, k: number) => number)
) =>
  map(a, (x, j, k) => between(x, b[j][k], typeof u === 'number' ? u : u(j, k)));
function rounded(side: number) {
  const t = side;
  function edge(a: Point, b: Point, d: Point) {
    const p = between(a, b, t),
      q = between(a, b, 1 - t),
      r = between(b, d, t);
    return join(line(p, q), [q, between(q, b, 0.62), between(r, b, 0.62), r]);
  }
  return [
    edge(BL, TL, TR).reverse(),
    edge(TL, TR, BR),
    edge(TR, BR, BL),
    edge(BR, BL, TL).reverse(),
  ];
}
function tri(r = 0.62) {
  const w = 0.09 + 0.37 * r,
    p = rot([0, -1.11], (-2 * pi) / 3),
    q = [0, -1.11],
    z = rot([0, -1.11], (2 * pi) / 3);
  function edge(a: Point, b: Point, c: Point) {
    const d = between(a, b, w),
      e = between(a, b, 1 - w),
      f = between(b, c, w);
    const side = [
      d,
      ...[1 / 3, 2 / 3].map((u) =>
        between(d, e, u).map((v) => v * (1 + 0.15 * r))
      ),
      e,
    ];
    return join(side, [e, between(e, b, 0.608), between(f, b, 0.608), f]);
  }
  const a = edge(p, q, z),
    b = edge(q, z, p),
    c = edge(z, p, q);
  return [
    curve(a[0], a[1], a[2], a[3]).reverse(),
    curve(a[3], a[4], a[5], a[6]),
    b,
    c.reverse(),
  ];
}
// Glyph IDs match the editor's single-stroke project format. Oval and O
// have the same centerline before the aspect ratio correction in ink().
const triangle = tri();
// Stable project IDs. Compass points start at north-west, clockwise.
function direction(id: number) {
  if (id === 7) return 0;
  if (id >= 9 && id <= 15) return id - 8;
}
const diamond = [bar(W, D), bar(W, N), bar(N, E), bar(D, E)];
const forms = [
  rotate(triangle, pi / 2),
  triangle,
  rShape,
  rounded(0.23),
  circle,
  plus,
  cross,
  arrow,
  circle,
  ...Array.from({ length: 7 }, (_, i) => rotate(arrow, ((i + 1) * pi) / 4)),
  rounded(0.45),
  diamond,
  [
    curve(W, [-0.78, 0.5], [-0.26, 0.78], [0, 0.78]),
    curve(W, [-0.78, -0.5], [-0.26, -0.78], [0, -0.78]),
    curve([0, -0.78], [0.26, -0.78], [0.78, -0.5], E),
    curve([0, 0.78], [0.26, 0.78], [0.78, 0.5], E),
  ],
];
function onPath(a: Stroke, t: number) {
  const h = t <= 0.5 ? 0 : 3,
    v = 2 * t - (h ? 1 : 0),
    z = 1 - v;
  return [0, 1].map(
    (i) =>
      z * z * z * a[h][i] +
      3 * z * z * v * a[h + 1][i] +
      3 * z * v * v * a[h + 2][i] +
      v * v * v * a[h + 3][i]
  );
}
const remap = (i: number) => (i === 4 ? 8 : i);
function morph(a: number, b: number, A: Shape, B: Shape, t: number): Shape {
  const start = direction(a);
  const end = direction(b);
  if (start !== undefined && end !== undefined) {
    // Tween the shortest arc. Direct interpolation of opposing vectors
    // collapses the entire shaft to zero halfway through the move.
    const turn = ((end - start + 12) % 8) - 4;
    const angle = start + turn * ease(t);
    // Use the exact stored diagonal at a compass crossing. Successive
    // rotations can round adjacent control points in opposite directions.
    if (Number.isInteger(angle)) {
      const slot = (angle + 8) % 8;
      return forms[slot === 0 ? 7 : slot + 8];
    }
    return rotate(A, ((turn * pi) / 4) * ease(t));
  }
  const rev = (from: number, to: number) => a === to && b === from;
  if (rev(6, 7) || rev(11, 0) || rev(3, 6)) return morph(b, a, B, A, 1 - t);
  if (a === 6 && b === 7) {
    // Both arms slide on the same diagonal, without severing the shaft.
    const joint = between(C, TL, ease(t));
    return [
      bar(joint, between(BL, B[0][6], ease(t))),
      bar(joint, between(TR, B[1][6], ease(t))),
      bar(TL, C),
      bar(C, BR),
    ];
  }
  if (a === 3 && b === 6) {
    const corners = [
      bent(TL, C, BL),
      bent(TL, C, TR),
      bent(TR, C, BR),
      bent(BL, C, BR),
    ];
    return mix(A, corners, ease(t));
  }
  if (a === 11 && b === 0) {
    // Roll the tip into the rounded nose of Play. Retract the shaft
    // toward the upper arm before unfurling the closing left edge.
    const tip = A[0][0];
    const m = mix([A[0], bar(tip, tip), A[1], bar(tip, A[3][6])], B, ease(t));
    const hinge = onPath(m[0], ease(t / 0.58));
    const tail = between(A[3][6], m[2][6], ease(t / 0.8));
    const closed = mix([bar(hinge, tail)], [B[3]], ease((t - 0.58) / 0.42))[0];
    closed[0] = hinge;
    closed[6] = tail;
    m[3] = closed;
    return m;
  }
  if (rev(2, 8) || rev(2, 1) || rev(8, 6) || rev(6, 2))
    return morph(b, a, B, A, 1 - t);
  if (a === 2 && (b === 8 || b === 1)) {
    // The crossbar stays joined to the stem throughout. Extend the counter,
    // then let the stem foot and the diagonal retract into the lower curve.
    const u = ease(t);
    const out = mix(A, B, (j) => (j === 1 ? ease(t / 0.98) : u));
    const q = out[3],
      mid = onPath(out[0], L(stemJoin, 1, ease(t / 0.83)));
    const pt = between(A[3][3], B[3][3], u);
    const tip = between(BR, B[3][6], ease((t - 0.24) / 0.76));
    q.splice(0, 7, ...bent(mid, pt, tip));
    const piece = out[2];
    // Draw the lower cap of the bowl through the knee before lifting off.

    const e = ease((t - 0.08) / 0.92);
    for (const k of [1, 2, 4, 5]) {
      const l = k < 3 ? 0 : 3,
        r = l + 3;
      const sag = between(B[3][l], B[3][r], (k - l) / 3);
      q[k] = q[k].map((x, i) => x + (B[3][k][i] - sag[i]) * e);
    }
    const joinPoint = onPath(q, 0.5 + 0.5 * ease((t - 0.28) / 0.72));
    const portion = between(A[2][3], B[2][3], u);
    for (const k of [4, 5]) {
      const off = between(B[2][3], B[2][6], (k - 3) / 3);
      piece[k] = between(portion, joinPoint, (k - 3) / 3).map(
        (x, i) => x + (B[2][k][i] - off[i]) * e
      );
    }
    piece[6] = joinPoint;
    return out;
  }
  if (a === 8 && b === 6) {
    // Pull all four midpoints inward. The redundant half of each
    // quadrant retracts along a diagonal as the strokes meet at the waist.
    const corners = [
      [TL, BL],
      [TL, TR],
      [TR, BR],
      [BL, BR],
    ];
    const fold = corners.map(([p, q]) => bent(p, C, q));
    const pinch = ease(t / 0.92);
    const remove = ease((t - 0.57) / 0.43);
    return map(fold, (p, i, k) => {
      let v = between(A[i][k], p, pinch);
      let cut = i === 0 || i === 3 ? k > 3 : k < 3;
      return cut ? between(v, C, remove) : v;
    });
  }
  if (a === 6 && b === 2) {
    // Unfold the two upper diagonals into a bowl. The shared edges
    // coincide at X, then separate smoothly while the foot stays planted.
    const folded = [
      bent(TL, C, BL),
      bent(TL, C, TR),
      bent(TR, C, C),
      bent(BL, C, BR),
    ];
    const m = mix(folded, B, ease(t));
    const anchor = onPath(m[0], L(1, stemJoin, ease(t)));
    m[3] = bent(anchor, m[2][6], BR);
    return m;
  }
  if ((a === 0 && b === 1) || (a === 1 && b === 0))
    return rotate(A, (a ? -1 : 1) * (-pi / 2) * ease(t));
  // Play is a rotated triangle. Rotate the circle's control points into
  // the same order before interpolating so the left edge cannot fold back.
  if (a === 8 && b === 0) return mix(rotate(A, pi / 2), B, ease(t));
  if (a === 5 && b === 6) return rotate(A, (pi / 4) * ease(t));
  if (a === 6 && b === 5) return rotate(A, (-pi / 4) * ease(t));
  return mix(A, B, ease(t));
}
const midShape = (A: Shape, m: Shape, B: Shape, t: number) =>
  t <= 0.5 ? mix(A, m, ease(t * 2)) : mix(m, B, ease(2 * t - 1));
const hexagon = [
  bent([-0.54, -1], W, [-0.54, 1]),
  bar([-0.54, -1], [0.54, -1]),
  bent([0.54, -1], E, [0.54, 1]),
  bar([-0.54, 1], [0.54, 1]),
];
const eight = [
  curve(C, [-0.55, -1.2], [-1, -1.1], W),
  curve(C, [0.55, -1.2], [1, -1.1], E),
  curve(E, [1, 1.1], [0.55, 1.2], C),
  curve(C, [-0.55, 1.2], [-1, 1.1], W),
];
const fan = [
  bar(D, [-1, -0.52]),
  bar(D, [-0.36, -1]),
  bar(D, [0.36, -1]),
  bar(D, [1, -0.52]),
];
const accordion = [
  bar(TL, [-0.5, 1]),
  bar([-0.5, 1], [0, -1]),
  bar([0, -1], [0.5, 1]),
  bar([0.5, 1], TR),
];
const hourglass = [
  bar(BL, TR),
  curve(TL, [-0.5, -0.78], [0.5, -0.78], TR),
  bar(TL, BR),
  bar(BL, BR),
];
const chevron = [
  bar([-0.15, 0], BL),
  bar(TL, [-0.15, 0]),
  bar([0.15, -1], E),
  bar(E, [0.15, 1]),
];
const parentheses = [
  curve([-0.5, -1], [-1, -0.8], [-1, -0.23], W),
  curve(W, [-1, 0.23], [-1, 0.8], [-0.5, 1]),
  curve([0.5, -1], [1, -0.8], [1, -0.23], E),
  curve(E, [1, 0.23], [1, 0.8], [0.5, 1]),
];
const angles4 = (fn: () => Stroke) =>
  [0, 1, 2, 3].map((i) => fn().map((p) => rot(p, (i * pi) / 2)));
const window4 = angles4(() => bent([-1, -0.23], TL, [-0.23, -1]));
const blades = angles4(() =>
  curve([0.2, -0.2], [0.15, -0.75], [0.97, -1.22], [0.68, -0.4])
);
const mandala = angles4(() => [
  [0, 0],
  [-0.48, -0.54],
  [-0.39, -1],
  [0, -1],
  [0.39, -1],
  [0.48, -0.54],
  [0, 0],
]);
const heart = [
  curve(W, [-1, 0.36], [-0.52, 0.6], D),
  curve(W, [-1, -0.98], [-0.33, -1.16], [0, -0.45]),
  curve([0, -0.45], [0.33, -1.16], [1, -0.98], E),
  curve(E, [1, 0.36], [0.52, 0.6], D),
];
const leaf = angles4(() => [
  [-0.44, -0.44],
  [-0.72, -1.25],
  [-0.2, -1.14],
  [0, -1.14],
  [0.2, -1.14],
  [0.72, -1.25],
  [0.44, -0.44],
]);
const star = angles4(() => curve(W, [-0.25, -0.12], [-0.12, -0.25], N));
const spiral = Array.from({ length: 4 }, (_, j) => {
  const p = (i: number) => point((j + i) * pi - 0.38, 1 - (j + i) * 0.215);
  const seg = (k: number) => {
    const a = k * 0.5,
      b = a + 0.5,
      x = p(a),
      y = p(b);
    const dp = (t: number, d: number) =>
      between(p(t), p(t + 0.0001), (d * 0.176) / 0.0001);
    return [x, dp(a, 1), dp(b, -1), y];
  };
  return join(seg(0), seg(1));
});
const knot = angles4(() => [
  [0, -0.49],
  [-0.6, -1],
  [-1, -0.62],
  [-0.85, -0.26],
  [-0.68, 0.12],
  [-0.13, 0.17],
  [0.49, 0],
]);
const motifs: Record<number, Shape> = {
  26: rounded(0.225),
  27: diamond,
  28: plus,
  29: rotate(tri(0.72), pi / 2),
  30: hexagon,
  31: eight,
  36: plus,
  37: blades,
  42: map(circle, ([x, y]) => [x, 0.57 * y]),
  44: fan,
  45: accordion,
  46: hourglass,
  47: chevron,
  48: parentheses,
  49: window4,
  50: mandala,
  51: heart,
  52: leaf,
  53: star,
  54: spiral,
  55: knot,
};
const ribbon = Array.from({ length: 4 }, (_, j) => {
  let h = -0.78 + 0.52 * j;
  return [
    [-1, h],
    [-0.73, h - 0.35],
    [-0.38, h - 0.35],
    [0, h],
    [0.38, h + 0.35],
    [0.73, h + 0.35],
    [1, h],
  ];
});
motifs[43] = ribbon;
// Endpoints coincide with the unmodified pose. Equal points travel
// together, including joins in R. Apply the pen only after fitting.
export const effects = [
  'Flick',
  'Ricochet',
  'Skipping stone',
  'Bubble',
  'Flutter',
  'Sail',
  'Tide',
  'Magnet',
  'Spring',
  'Gyroscope',
  'Helix',
  'Breeze',
  'Slingshot',
  'Ribbon roll',
  'Prism',
  'Refraction',
] as const;
export const effectCount = 56 + effects.length;

function bendGlass(input: Shape, index: number, t: number, r: number) {
  const phase = 2 * pi * t;
  const wave = Math.sin(phase);
  const snap = Math.sin(phase * 1.5);
  return map(input, ([x, y]) => {
    const radius = Math.hypot(x, y);
    switch (index) {
      case 0:
        return rot([x + 0.15 * r * y, y], -0.25 * r * wave);
      case 1:
        return rot([x, y], 0.33 * r * snap);
      case 2:
        return [x, y - 0.27 * r * Math.sin(3 * x + phase)];
      case 3: {
        const bulge = 1 + 0.55 * r * (1 - radius);
        return [x * bulge, y * bulge];
      }
      case 4:
        return [
          x + 0.27 * r * Math.cos(2.6 * y - phase),
          y + 0.1 * r * snap * x,
        ];
      case 5:
        return [x + 0.31 * r * (1 - y * y), y * (1 + 0.19 * r * x)];
      case 6:
        return [
          x - 0.21 * r * Math.cos(phase + 2 * y),
          y + 0.23 * r * Math.sin(phase - 2 * x),
        ];
      case 7:
        return [x * (1 + 0.32 * r * y), y * (1 - 0.32 * r * x)];
      case 8:
        return [
          x + 0.19 * r * snap * y,
          y + 0.15 * r * Math.cos(phase * 1.5 + 2.4 * x),
        ];
      case 9:
        return rot([x * (1 - 0.34 * r), y], 0.85 * r * wave);
      case 10:
        return rot([x, y], 0.68 * r * Math.sin(radius * 3.1 - phase));
      case 11:
        return [
          x + 0.35 * r * Math.sin(2 * y + phase),
          y - 0.2 * r * Math.sin(2 * y - phase),
        ];
      case 12:
        return rot([x - 0.32 * r * wave * y, y], -0.43 * r);
      case 13:
        return [
          x + 0.22 * r * Math.cos(2 * x + phase),
          y + 0.22 * r * Math.sin(2 * x + phase),
        ];
      case 14:
        return [
          x + 0.3 * r * (Math.abs(y) - 0.5),
          y + 0.36 * r * (Math.abs(x) - 0.5),
        ];
      default:
        return rot([x, y], 0.43 * r * Math.cos(2 * (x - y) + phase));
    }
  });
}

function shape(id1: number, id2: number, u: number, fx: number) {
  const A = forms[id1],
    B = forms[id2];
  if (u <= 0) return A;
  if (u >= 1) return B;
  let t = ease(u),
    r = Math.sin(t * pi);
  const blend = morph(remap(id1), remap(id2), A, B, u);
  if (fx >= 56) return bendGlass(blend, fx - 56, t, r);
  // Staggered point interpolation can flatten opposing arrows. For these
  // effects, rotate on the same arc as the live compass instead.
  if (
    direction(id1) !== undefined &&
    direction(id2) !== undefined &&
    id1 !== id2 &&
    [0, 17, 18, 23, 24].includes(fx)
  )
    return blend;
  if (id1 === id2) {
    if (fx === 0)
      return map(A, ([x, y]) => [x + 0.18 * r * y, y + 0.14 * r * x]);
    if (fx === 17 || fx === 23) {
      return map(A, (p, j, k) => {
        const delay = fx === 17 ? 0.052 * k : j * 0.115;
        const m =
          Math.sin(pi * clamp((u - delay) / (1 - delay))) * Math.sin(pi * t);
        return rot(p, (fx === 17 ? 0.27 : 0.49) * m);
      });
    }
    if (fx === 18)
      return map(A, (p, _j, k) =>
        rot(p, 0.22 * r * Math.sin(u * pi * 4 + 0.32 * k))
      );
    if (fx === 24 || fx === 28)
      return rotate(A, (fx === 28 ? pi / 2 : 0.44) * r);
  }
  if (fx < 20) {
    const v = (u: number) => Math.sin(u * pi);
    switch (fx) {
      case 0:
        return mix(A, B, ease(t));
      case 1:
        return map(blend, ([x, y]) => [
          x + 0.31 * y * r * Math.sin(5 * pi * t),
          y - 0.3 * x * r * Math.sin(4 * pi * t),
        ]);
      case 2:
        return map(blend, (p, _i, k) =>
          between(p, C, 0.93 * r * Math.sin((k * pi) / 6))
        );
      case 3:
        return map(blend, ([x, y], _i, k) => [
          x - 0.16 * r * y,
          y - 0.76 * r * Math.sin((pi * k) / 6),
        ]);
      case 4:
        return map(blend, ([x, y]) => [
          x - 0.89 * r * y * Math.sin(1.7 * pi * t),
          y,
        ]);
      case 5:
        return rotate(blend, 2 * pi * t);
      case 6:
        return rotate(blend, 0.68 * r * Math.sin(2 * pi * t));
      case 7:
        return map(blend, ([x, y], _i, _k) => [
          x * Math.cos(r * 1.4) + 0.47 * r * y,
          y + 0.3 * r * x,
        ]);
      case 8:
        return map(blend, (p, i, _k) =>
          rot(p, 0.72 * r * Math.sin(t * 6.28 + (i * pi) / 2))
        );
      case 9:
        return map(blend, (p, i, _k) => rot(p, (i % 2 ? -0.67 : 0.91) * r));
      case 10:
        return map(blend, ([x, y]) => {
          const z = 1 + 1.05 * r * Math.exp(-2.3 * (x * x + y * y));
          return [x * z, y * z];
        });
      case 11:
        return map(blend, ([x, y]) =>
          rot([x, y], 2.5 * r * Math.exp(-0.94 * (x * x + y * y)))
        );
      case 12:
        return map(blend, ([x, y]) => [
          x,
          y + 0.45 * r * Math.sin(x * 2.87 - 8 * t),
        ]);
      case 13:
        return map(blend, ([x, y]) => [
          x * (1 - 0.48 * r * y),
          y + 0.38 * r * (1 - x * x),
        ]);
      case 14:
        return rotate(midShape(A, circle, B, u), r * 0.46);
      case 15:
        return map(blend, (p, _i, k) => rot(p, 0.7 * r * v(k / 6)));
      case 16:
        return map(blend, ([x, y]) => [
          x + 0.36 * r * Math.sin(2.15 * (x - y)),
          y - 0.39 * r * Math.sin(2.15 * (x - y)),
        ]);
      case 17:
        return mix(A, B, (_i, k) => ease((u - (0.35 * k) / 6) / 0.65));
      case 18:
        return mix(A, B, (i, _k) =>
          ease(u + 0.16 * r * Math.sin(6 * pi * u + pi * i * 0.5))
        );
      case 19:
        return map(blend, ([x, y]) => [
          x + 0.65 * r * Math.tanh(4 * y) * Math.sin(t * 2 * pi),
          y,
        ]);
    }
  }
  if (fx === 20 || fx === 21 || fx === 22) {
    const d = remap(id1),
      e = remap(id2),
      j =
        (d === 2 && e === 8) || (d === 8 && e === 2)
          ? 20
          : (d === 8 && e === 6) || (d === 6 && e === 8)
            ? 21
            : 22;
    if (
      fx === 20 &&
      ((d === 0 && e === 1) || (d === 1 && e === 2) || (d === 8 && e === 0))
    )
      return blend;
    if (fx === j && d !== e && [2, 6, 8].includes(d) && [2, 6, 8].includes(e))
      return blend;
    if (fx === 20)
      return d === e
        ? rotate(blend, 0.26 * r)
        : map(blend, ([x, y]) => [
            x + 0.17 * r * Math.sin(y * 2),
            y + 0.1 * r * x,
          ]);
    if (fx === 21)
      return map(blend, (p, i, k) =>
        rot(p, 0.5 * r * (i % 2 ? -1 : 1) * (k / 6 + 0.15))
      );
    return map(blend, ([x, y], _i, _k) => [
      x + 0.43 * r * Math.sin(y * 1.6 + t * pi),
      y + 0.19 * r * Math.sin(3 * x),
    ]);
  }
  if (fx === 23) return mix(A, B, (j) => ease((u - j * 0.106) / 0.682));
  if (fx === 24)
    return map(
      mix(A, B, (j) => ease((u - (j % 2) * 0.24) / 0.76)),
      (p, i) => rot(p, (i % 2 ? 1 : -1) * r * 0.53)
    );
  if (fx === 25)
    return map(blend, (p, j, k) =>
      between(p, blend[j][3], (r * 0.48 * Math.abs(k - 3)) / 3)
    );
  if (fx === 32 || fx === 33)
    return rotate(blend, fx === 32 ? r * 1.36 : -2 * pi * t);
  if (fx === 34)
    return map(blend, (p, j) => rot(p, 2 * pi * ease((u - 0.068 * j) / 0.796)));
  if (fx === 35)
    return map(blend, (p, i) => rot(p, ((i + 1) % 4 < 2 ? 1 : -1) * r * 1.48));
  if (fx === 36) return rotate(midShape(A, plus, B, u), r * pi * 0.5);
  if (fx === 37) return rotate(midShape(A, blades, B, u), t * pi * 2);
  if (fx === 38)
    return map(blend, ([x, y]) => [
      x + 0.39 * r * Math.sin(3.5 * y - 5 * t),
      y + 0.12 * r * Math.sin(x * 3 + 3 * t),
    ]);
  if (fx === 39)
    return map(blend, ([x, y]) => [
      x,
      y + 0.46 * r * Math.sin(4 * x - 6 * t) * (0.86 + 0.24 * x),
    ]);
  if (fx === 40)
    return map(blend, ([x, y]) => [
      x + 0.86 * r * Math.cos(y * 2 + t * pi - 1.2),
      y + 0.2 * r * x,
    ]);
  if (fx === 41)
    return map(blend, ([x, y]) => {
      let q = 1 + 0.53 * r * Math.sin(5 * Math.hypot(x, y) - 8 * t);
      return [x * q, y * q];
    });
  if (fx === 42)
    return map(midShape(A, motifs[42], B, u), ([x, y]) => [
      x,
      y + 0.35 * x * r * Math.cos(2 * pi * t),
    ]);
  if (fx === 43)
    return map(midShape(A, ribbon, B, u), ([x, y], j, k) => [
      x,
      y + 0.17 * r * Math.sin(k + 7 * t + j),
    ]);
  if (fx === 54) return rotate(midShape(A, spiral, B, u), t * pi * 2);
  return midShape(A, motifs[fx] || circle, B, u);
}
// Include interior extrema of each cubic, not just its end points.
function bounds(s: Shape) {
  let lo = [100, 100],
    hi = [-100, -100];
  for (const p of s)
    for (let j = 0; j <= 3; j += 3)
      for (let i = 0; i < 2; i++) {
        let a = p[j][i],
          b = p[j + 1][i],
          c = p[j + 2][i],
          d = p[j + 3][i];
        let k = -a + 3 * b - 3 * c + d,
          l = 2 * (a - 2 * b + c),
          m = b - a,
          dis = l * l - 4 * k * m;
        let mn = Math.min(a, d),
          mx = Math.max(a, d);
        if (dis >= 0) {
          const add = (t: number) => {
            if (t > 0 && t < 1) {
              const q = 1 - t,
                z =
                  a * q * q * q +
                  3 * b * q * q * t +
                  3 * c * q * t * t +
                  d * t * t * t;
              mn = Math.min(mn, z);
              mx = Math.max(mx, z);
            }
          };
          if (Math.abs(k) < 1e-8) {
            if (Math.abs(l) > 1e-8) add(-m / l);
          } else {
            let e = Math.sqrt(dis);
            add((-l + e) / (2 * k));
            add((-l - e) / (2 * k));
          }
        }
        lo[i] = Math.min(lo[i], mn);
        hi[i] = Math.max(hi[i], mx);
      }
  return { lo, hi };
}
export const pen = 9.2;
function ink(a: number, b: number, t: number, fx: number) {
  const s = shape(a, b, t, fx);
  const { lo, hi } = bounds(s),
    size = 56;
  const inset = (id: number) => (id === 4 ? 14 : id === 18 ? 18 : 0);
  const height = size - L(inset(a), inset(b), ease(t));

  // Narrow R slightly so its bowl and foot balance the open X.
  const width = size - L(a === 2 ? 5 : 0, b === 2 ? 5 : 0, ease(t));
  const x = (width - pen) / (hi[0] - lo[0]),
    y = (height - pen) / (hi[1] - lo[1]);
  const vec: number[] = [];
  for (const path of s)
    for (const p of path)
      vec.push(
        50 + (p[0] - (hi[0] + lo[0]) * 0.5) * x,
        50 + (p[1] - (hi[1] + lo[1]) * 0.5) * y
      );
  return vec;
}
function drawInk(vec: number[]) {
  let d = '';
  for (let k = 0; k < vec.length; k += 2)
    d +=
      (k % 14 === 0 ? 'M' : k % 14 === 2 ? 'C' : ' ') +
      Math.round(vec[k] * 100) / 100 +
      ' ' +
      Math.round(vec[k + 1] * 100) / 100;
  return d;
}

export const glyph = {
  play: 0,
  triangle: 1,
  r: 2,
  square: 3,
  oval: 4,
  plus: 5,
  x: 6,
  arrow: 7,
  o: 8,
  up: 9,
  northeast: 10,
  right: 11,
  southeast: 12,
  down: 13,
  southwest: 14,
  left: 15,
  squircle: 16,
  diamond: 17,
  eye: 18,
} as const;
export type Glyph = keyof typeof glyph;

/** Public effect numbers start at 1, as in the Flow atlas. */
export function contour(from: Glyph, to: Glyph, phase: number, effect: number) {
  return drawInk(ink(glyph[from], glyph[to], clamp(phase), effect - 1));
}
