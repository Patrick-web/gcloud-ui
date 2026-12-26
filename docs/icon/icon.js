// Draws the icon of the app from a few choices. Used by index.html and by scripts/icon.sh.
(function (root) {
  const COLOURS = {
    four: { name: "Classic", a: "#4285f4", b: "#ea4335", c: "#fbbc04", d: "#34a853" },
    green: { name: "Green", a: "#1f8f5f", b: "#0f5f45", c: "#8fe0b8", d: "#3ecf8e" },
    blue: { name: "Blue", a: "#1a66e8", b: "#0b3b99", c: "#a9cbff", d: "#5b9bff" },
    dusk: { name: "Dusk", a: "#5b5bd6", b: "#e5484d", c: "#ffb224", d: "#12a594" },
  };
  const GROUNDS = {
    white: { name: "White", from: "#ffffff", to: "#f1f3f6" },
    ink: { name: "Ink", from: "#2b3037", to: "#171a1f" },
    sky: { name: "Sky", from: "#e9f1ff", to: "#cfe0ff" },
    leaf: { name: "Leaf", from: "#e4f8ee", to: "#c3ecd7" },
  };
  const n = (v) => Math.round(v * 100) / 100;
  const bar = (x, y, w, h, r, fill) =>
    `<rect x="${n(x)}" y="${n(y)}" width="${n(w)}" height="${n(h)}" rx="${n(Math.min(r * Math.min(w, h) / 2, w / 2, h / 2))}" fill="${fill}"/>`;

  // Every mark is drawn around 0,0 and is about 560 wide.
  // Where two circles meet, the upper one of the two points.
  function meet(p, q) {
    const dx = q.x - p.x, dy = q.y - p.y, d = Math.hypot(dx, dy);
    const a = (p.r ** 2 - q.r ** 2 + d * d) / (2 * d), h = Math.sqrt(p.r ** 2 - a * a);
    const at = (s) => ({ x: p.x + (a * dx + s * h * dy) / d, y: p.y + (a * dy - s * h * dx) / d });
    return at(1).y < at(-1).y ? at(1) : at(-1);
  }

  const thick = (o) => 62 + o.weight * 0.6;
  const pen = (o) => (d, fill) =>
    `<path d="${d}" stroke="${fill}" stroke-width="${n(thick(o))}" stroke-linecap="${o.round > 30 ? "round" : "butt"}" fill="none"/>`;

  // The three lobes that every cloud is made of, and the lines through their middle.
  function lobes(o) {
    const low = 190, top = { x: -8, y: -24, r: 166 };
    const left = { x: -144 - o.gap, y: low - 112, r: 112 }, right = { x: 152 + o.gap, y: low - 104, r: 104 };
    const one = meet(left, top), two = meet(top, right);
    const to = (r, x, y) => `A${r} ${r} 0 0 1 ${n(x)} ${n(y)}`;
    return {
      low, top, left, right, one, two,
      base: `M${right.x} ${low}H${left.x}`,
      leftArc: `M${left.x} ${low}${to(left.r, one.x, one.y)}`,
      topArc: `M${n(one.x)} ${n(one.y)}${to(top.r, two.x, two.y)}`,
      rightArc: `M${n(two.x)} ${n(two.y)}${to(right.r, right.x, low)}`,
    };
  }

  // What fills the cloud between the two lower lobes.
  const floor = (k, o, fill) => bar(k.left.x, k.left.y, k.right.x - k.left.x, k.low + thick(o) / 2 - k.left.y, 0, fill);

  // Something in the outline of the whole cloud.
  let cuts = 0;
  function cut(k, o, inside) {
    const out = thick(o) / 2, id = `cut${++cuts}`;
    const disc = (l) => `<circle cx="${n(l.x)}" cy="${n(l.y)}" r="${n(l.r + out)}"/>`;
    return `<clipPath id="${id}">${disc(k.left)}${disc(k.top)}${disc(k.right)}` +
      `<rect x="${n(k.left.x)}" y="${n(k.top.y)}" width="${n(k.right.x - k.left.x)}" height="${n(k.low + out - k.top.y)}"/></clipPath><g clip-path="url(#${id})">${inside}</g>`;
  }

  const MARKS = {
    cloud: {
      name: "Ribbon", cloud: true,
      says: "One ribbon in four colours, bent into a cloud",
      draw(c, o) {
        const k = lobes(o), line = pen(o);
        return line(k.base, c.d) + line(k.rightArc, c.c) + line(k.leftArc, c.a) + line(k.topArc, c.b);
      },
    },
    open: {
      name: "Open", cloud: true,
      says: "The ribbon stays open, and a dot waits like a cursor",
      draw(c, o) {
        const k = lobes(o), line = pen(o), w = thick(o);
        return line(`M${n(k.right.x - w * 1.75)} ${k.low}H${n(k.left.x)}`, c.a) + line(k.leftArc, c.a) +
          line(`M${n(k.two.x)} ${n(k.two.y)}A${k.right.r} ${k.right.r} 0 0 1 ${n(k.right.x + k.right.r)} ${n(k.right.y)}`, c.c) + line(k.topArc, c.b) +
          `<circle cx="${n(k.right.x + 12)}" cy="${k.low}" r="${n(w * 0.62)}" fill="${c.d}"/>`;
      },
    },
    lobes: {
      name: "Lobes", cloud: true,
      says: "Three clear discs on a base, shaded where they meet",
      draw(c, o) {
        const k = lobes(o), out = thick(o) / 2;
        const disc = (l, fill, more = "") => `<circle cx="${n(l.x)}" cy="${n(l.y)}" r="${n(l.r + out)}" fill="${fill}"${more}/>`;
        const shade = (l, id) => `<clipPath id="${id}">${disc(l, "#000")}</clipPath>` + disc(k.top, "#000", ` opacity=".22" clip-path="url(#${id})"`);
        return disc(k.top, c.b) + floor(k, o, c.d) + disc(k.left, c.a) + disc(k.right, c.c) + shade(k.left, "meets1") + shade(k.right, "meets2");
      },
    },
    solid: {
      name: "Solid", cloud: true,
      says: "A full cloud in four fields of colour",
      draw(c, o) {
        const k = lobes(o), g = o.gap * 0.7;
        return cut(k, o, `<rect x="-400" y="-400" width="${n(k.top.x + 400 - g / 2)}" height="${n(k.left.y + 400 - g / 2)}" fill="${c.b}"/>` +
          `<rect x="${n(k.top.x + g / 2)}" y="-400" width="400" height="${n(k.left.y + 400 - g / 2)}" fill="${c.c}"/>` +
          `<rect x="-400" y="${n(k.left.y + g / 2)}" width="${n(k.top.x + 400 - g / 2)}" height="400" fill="${c.a}"/>` +
          `<rect x="${n(k.top.x + g / 2)}" y="${n(k.left.y + g / 2)}" width="400" height="400" fill="${c.d}"/>`);
      },
    },
    bands: {
      name: "Bands", cloud: true,
      says: "A cloud cut into rows, like a table",
      draw(c, o) {
        const k = lobes(o), out = thick(o) / 2, from = k.top.y - k.top.r - out, h = (k.low + out - from) / 4;
        return cut(k, o, [c.b, c.c, c.d, c.a].map((fill, i) => `<rect x="-400" y="${n(from + i * h + (i && o.gap / 2))}" width="800" height="${n(h - o.gap / (i % 3 ? 1 : 2))}" fill="${fill}"/>`).join(""));
      },
    },
    console: {
      name: "Console", cloud: true,
      says: "The command line inside a cloud",
      draw(c, o) {
        const k = lobes(o), w = 34 + o.weight * 0.3, x = -120, y = 48, cap = o.round > 30 ? "round" : "butt";
        return cut(k, o, `<rect x="-400" y="-400" width="800" height="800" fill="${c.a}"/>`) +
          `<path d="M${x} ${y - 82}L${x + 92} ${y}L${x} ${y + 82}" stroke="#fff" stroke-width="${n(w)}" stroke-linecap="${cap}" stroke-linejoin="${cap === "round" ? "round" : "miter"}" fill="none"/>` +
          bar(x + 140, y + 82 - w / 2, 130, w, o.round / 100, c.c);
      },
    },
    fold: {
      name: "Fold", cloud: true,
      says: "Folded paper: a light and a dark side of each colour",
      draw(c, o) {
        const k = lobes(o), out = thick(o) / 2, half = (l, fill) => {
          const r = n(l.r + out), x = n(l.x), t = n(l.y - l.r - out), b = n(l.y + l.r + out);
          return `<circle cx="${x}" cy="${n(l.y)}" r="${r}" fill="${fill}"/><path d="M${x} ${t}A${r} ${r} 0 0 1 ${x} ${b}Z" fill="#000" opacity=".16"/>`;
        };
        return half(k.top, c.b) + floor(k, o, c.d) + half(k.left, c.a) + half(k.right, c.c);
      },
    },
    pair: {
      name: "Pair", cloud: true,
      says: "Two clouds, one behind the other, for all your projects",
      draw(c, o) {
        const k = lobes(o), inside = (fill) => cut(k, o, `<rect x="-400" y="-400" width="800" height="800" fill="${fill}"/>`);
        const move = 62 + o.gap;
        return `<g transform="translate(${n(move * 0.75)} ${n(-move * 0.8)}) scale(.76)">${inside(c.c)}</g>` +
          `<g transform="translate(${n(-move * 0.6)} ${n(move * 0.6)}) scale(.76)">${inside(c.a)}</g>`;
      },
    },
    rows: {
      name: "Rows",
      says: "Cells of a table that together make a cloud",
      draw(c, o) {
        const h = 118 + o.weight * 0.6, g = o.gap, y = -(3 * h + 2 * g) / 2, r = o.round / 100;
        const left = -285, right = 285, small = h;
        return [
          bar(-120, y, 285, h, r, c.b),
          bar(left + 48, y + h + g, small, h, r, c.c),
          bar(left + 48 + small + g, y + h + g, right - (left + 48 + small + g) - 18, h, r, c.a),
          bar(left, y + 2 * (h + g), right - left - small - g, h, r, c.d),
          bar(right - small, y + 2 * (h + g), small, h, r, c.c),
        ].join("");
      },
    },
    prompt: {
      name: "Prompt",
      says: "The command line, turned into something to click",
      draw(c, o) {
        const w = 84 + o.weight * 0.8, x = -225, tip = 25, top = -190, cap = o.round > 30 ? "round" : "butt";
        const arm = (y, fill) =>
          `<path d="M${x} ${y}L${tip} 0" stroke="${fill}" stroke-width="${n(w)}" stroke-linecap="${cap}" fill="none"/>`;
        return arm(top, c.a) + arm(-top, c.b) +
          `<circle cx="${tip}" cy="0" r="${n(w / 2)}" fill="${c.c}"/>` +
          bar(tip + 20 + o.gap, 190 - w / 2, 250 - o.gap, w, o.round / 100, c.d);
      },
    },
    bucket: {
      name: "Bucket",
      says: "Storage, with its handle and a level of files",
      draw(c, o) {
        const t = 60 + o.weight * 0.45, g = o.gap, top = -205 + t + g, r = 70 * o.round / 100;
        const side = (y) => 235 - (y - top) * 0.2, end = 265, cut = top + (end - top) * 0.42;
        const body = `M${-side(top)} ${n(top)}H${side(top)}L${n(side(end - r))} ${n(end - r)}Q${n(side(end))} ${end} ${n(side(end) - r)} ${end}H${n(-side(end) + r)}Q${n(-side(end))} ${end} ${n(-side(end - r))} ${n(end - r)}Z`;
        return `<clipPath id="body"><path d="${body}"/></clipPath>` +
          bar(-275, -205, 550, t, o.round / 100, c.b) +
          `<g clip-path="url(#body)"><rect x="-300" y="-300" width="600" height="700" fill="${c.a}"/>` +
          `<path d="M-300 ${n(cut + 60)}Q-140 ${n(cut - 40)} 0 ${n(cut + 40)}T300 ${n(cut + 10)}V400H-300Z" fill="${c.d}"/>` +
          `<path d="M-300 ${n(cut + 190)}Q-120 ${n(cut + 90)} 40 ${n(cut + 170)}T300 ${n(cut + 120)}V400H-300Z" fill="${c.c}"/></g>`;
      },
    },
    panes: {
      name: "Panes",
      says: "The window of the app: tools, list and data",
      draw(c, o) {
        const s = 265, g = o.gap, rail = 110 + o.weight * 0.7, head = 120 + o.weight * 0.5, r = o.round / 100 * 0.75;
        const x = -s + rail + g, w = s - x, y = -s + head + g, h = s - y, small = h * 0.42;
        return bar(-s, -s, rail, 2 * s, r, c.a) + bar(x, -s, w, head, r, c.b) +
          bar(x, y, w, h - small - g, r * 0.7, c.c) + bar(x, s - small, w, small, r, c.d);
      },
    },
  };

  const FIRST = { mark: "console", colour: "green", ground: "white", weight: 75, gap: 14, round: 100, size: 100 };

  // The shape of an app on a Mac: 824 of 1024, so that it stands as large in the Dock as the others.
  function tile() {
    const a = 412, k = 5, out = [];
    for (let i = 0; i < 180; i++) {
      const t = (i / 180) * 2 * Math.PI, c = Math.cos(t), s = Math.sin(t);
      out.push(`${n(512 + a * Math.sign(c) * Math.abs(c) ** (2 / k))} ${n(512 + a * Math.sign(s) * Math.abs(s) ** (2 / k))}`);
    }
    return `M${out.join("L")}Z`;
  }

  function icon(choice, extra) {
    cuts = 0;
    const o = { ...FIRST, ...choice }, ground = GROUNDS[o.ground], shape = tile();
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">` +
      `<defs><linearGradient id="ground" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${ground.from}"/><stop offset="1" stop-color="${ground.to}"/></linearGradient></defs>` +
      `<path d="${shape}" transform="translate(0 10)" fill="#000" opacity=".16"/>` +
      `<path d="${shape}" fill="url(#ground)"/>` +
      `<g transform="translate(512 512) scale(${n(o.size / 100)})">${MARKS[o.mark].draw(COLOURS[o.colour], o)}</g>${extra || ""}</svg>`;
  }

  const all = { COLOURS, GROUNDS, MARKS, FIRST, icon };
  if (typeof module !== "undefined") module.exports = all;
  else root.Icon = all;
})(this);
