// Neri's mark from the cute jellyfish picture the user supplied («Cute Neon Jellyfish in Space.png»): the jellyfish is cut out
// (cute-cut.png), quantized to a flat palette at full size, then reduced per size with the most common colour in each cell,
// so the eyes and the smile survive. node cute.js → cute-16/32/64.png, cute-sheet.png, cute-anim.gif
const P = require(process.env.HOME + "/.claude/skills/codixel/core/pixel.js");
const out = __dirname + "/";
const load = f => P.trim(P.load(out + f), 0);
const srcs = { 64: load("cute-cut.png"), 32: load("cute-cut-thick5.png"), 16: load("cute-cut-thick9.png") };
let src = srcs[64];
// the cut keeps the picture's soft edge: make it solid before quantizing
const qs = Object.fromEntries(Object.entries(srcs).map(([k, v]) => [k, P.quantize(v, +(process.env.COLORS || 10), { dither: false })]));
function mk(S) {
  const sc = srcs[S], q = qs[S];
  const h = S, w = Math.max(1, Math.round(sc.w * S / sc.h));
  let r = P.resize(q.buf, w, h, { mode: true });
  if (S >= 64) { r = P.cleanup(r, { tol: 40, keepLone: true }); r = P.smoothEdge(r); }
  const b = new P.Buf(S, S);
  b.sprite(r, ((S - r.w) / 2) | 0, 0);
  return b;
}
// ── the face, redrawn cleanly: the picture's eyes and smile are 2–3 px blobs after reduction. Clear the dark bits in the face
// area (take the dome colour from the left of each), then draw rounded eyes with a glint and a small smile, symmetric.
function face(b, S) {
  let thr = 0.3;
  const dark = c => (c >>> 24) && P.toHsl(c)[2] < thr;
  const k = S / 64;
  const box = (x0, y0, x1, y1) => { // clear dark pixels in a box
    for (let y = Math.round(y0 * k); y <= Math.round(y1 * k); y++) for (let x = Math.round(x0 * k); x <= Math.round(x1 * k); x++) {
      if (!dark(b.get(x, y))) continue;
      let sx = x; while (sx > 0 && dark(b.get(sx, y))) sx--;
      let ex = x; while (ex < S - 1 && dark(b.get(ex, y))) ex++;
      b.pset(x, y, !dark(b.get(sx, y)) && b.get(sx, y) >>> 24 ? b.get(sx, y) : b.get(ex, y));
    }
  };
  box(19, 12, 26, 20); box(35, 12, 43, 20); thr = 0.42; box(26, 15, 36, 21); thr = 0.3;
  const ink = q64.palette.map(P.col).sort((a, c) => P.toHsl(a)[2] - P.toHsl(c)[2])[0];
  const glint = P.rgb(205, 232, 255);
  const ex = [Math.round(21 * k), Math.round(38 * k)], ey = Math.round(14 * k);
  if (S >= 64) {
    for (const x of ex) {
      for (const [dx, dy] of [[1, 0], [0, 1], [1, 1], [2, 1], [0, 2], [1, 2], [2, 2], [1, 3]]) b.pset(x + dx, ey + dy, ink);
      b.pset(x + 2, ey + 1, glint);
    }
    for (const [dx, dy] of [[0, 0], [3, 0], [1, 1], [2, 1]]) b.pset(29 + dx, 18 + dy, ink);
  } else if (S >= 32) {
    for (const x of ex) for (const [dx, dy] of [[0, 0], [1, 0], [0, 1], [1, 1]]) b.pset(Math.round(x / 2) + dx - (dx ? 0 : 0), Math.round(ey / 2) + dy + 0, ink);
    b.pset(15, 10, ink); b.pset(16, 10, ink);
  }
  return b;
}
const q64 = qs[64];
const sizes = [16, 32, 64];
const bufs = sizes.map(mk).map((b, i) => (sizes[i] >= 32 ? face(b, sizes[i]) : b));
sizes.forEach((S, i) => P.save(bufs[i], out + `cute-${S}.png`));
const items = bufs.map((b, i) => ({ buf: b, label: `${sizes[i]}px`, scale: Math.round(160 / sizes[i]) }));
for (const bg of [0xff1a1622, 0xffeceaf2]) {
  const plate = new P.Buf(16 + 32 + 64 + 40, 72); plate.rect(0, 0, plate.w, plate.h, bg);
  let x = 8; sizes.forEach((S, i) => { plate.sprite(bufs[i], x, 4); x += S + 8; });
  items.push({ buf: plate, label: "1x", scale: 2 });
}
P.save(P.sheet(items, { cols: 5 }), out + "cute-sheet.png");
console.log("palette", qs[64].palette.length, "sizes", bufs.map(b => P.bounds(b)));
