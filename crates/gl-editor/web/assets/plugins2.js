/* Glyphra — more renderers: 3D charts (```chart3d, drawn as SVG in an oblique view, like the 3D charts of
 * Office) and SmartArt (```smartart {type=process}: a list of items shown as a graphic). Both are plain SVG,
 * so they print, export and need no library. */
(function (ML) {
  'use strict';
  const { errorBox, escapeHtml, theme } = ML;
  const NS = 'http://www.w3.org/2000/svg';

  function srcOf(el) {
    if (el.dataset.src == null) {
      let t = el.querySelector('pre.ml-src')?.textContent ?? '';
      if (el.dataset.b64) {
        try { t = new TextDecoder().decode(Uint8Array.from(atob(t.trim()), (c) => c.charCodeAt(0))); } catch (e) { /* keep */ }
      }
      el.dataset.src = t;
    }
    return el.dataset.src;
  }
  function opts(el) { try { return JSON.parse(el.dataset.opts || '{}'); } catch (e) { return {}; } }
  function colors() {
    const dark = theme() === 'dark';
    return { dark, fg: dark ? '#d1d7e0' : '#1f2328', muted: dark ? '#9198a1' : '#59636e', grid: dark ? '#3d444d' : '#d1d9e0', wall: dark ? '#161b22' : '#f3f5f7' };
  }
  const PALETTE = ['#4e79a7', '#f28e2b', '#e15759', '#76b7b2', '#59a14f', '#edc948', '#b07aa1', '#ff9da7'];
  const esc = (s) => escapeHtml(String(s));
  /** A colour mixed with white (f > 0) or black (f < 0). */
  function shade(hex, f) {
    const n = parseInt(hex.slice(1), 16);
    const mix = (c) => Math.round(f >= 0 ? c + (255 - c) * f : c * (1 + f));
    const r = mix((n >> 16) & 255), g = mix((n >> 8) & 255), b = mix(n & 255);
    return '#' + [r, g, b].map((v) => v.toString(16).padStart(2, '0')).join('');
  }
  const num = (v) => Math.round(v * 10) / 10;
  const poly = (pts, fill, extra) => '<polygon points="' + pts.map((p) => num(p[0]) + ',' + num(p[1])).join(' ') + '" fill="' + fill + '"' + (extra || '') + '/>';
  const text = (x, y, s, o) => {
    o = o || {};
    return '<text x="' + num(x) + '" y="' + num(y) + '" text-anchor="' + (o.anchor || 'middle') + '" font-size="' + (o.size || 12) + '" fill="' + (o.fill || 'currentColor') + '"' + (o.weight ? ' font-weight="' + o.weight + '"' : '') + (o.dy ? ' dy="' + o.dy + '"' : '') + '>' + esc(s) + '</text>';
  };
  function relaxed(src) {
    // plain JSON with the usual relaxations (comments are not needed here): unquoted keys and trailing commas
    try { return JSON.parse(src); } catch (e) { /* try the relaxed form */ }
    const fixed = src.replace(/\/\/[^\n]*/g, '').replace(/([{,]\s*)([A-Za-z_]\w*)\s*:/g, '$1"$2":').replace(/'/g, '"').replace(/,\s*([}\]])/g, '$1');
    return JSON.parse(fixed);
  }

  // =================================================================== 3D charts
  /** Draws a box whose front face is x,y,w,h; (dx,dy) is the oblique depth shift (dy up). */
  function box(x, y, w, h, dx, dy, color) {
    return poly([[x, y], [x + dx, y - dy], [x + w + dx, y - dy], [x + w, y]], shade(color, 0.28)) // top
      + poly([[x + w, y], [x + w + dx, y - dy], [x + w + dx, y + h - dy], [x + w, y + h]], shade(color, -0.28)) // right
      + '<rect x="' + num(x) + '" y="' + num(y) + '" width="' + num(Math.max(w, 0.5)) + '" height="' + num(Math.max(h, 0.5)) + '" fill="' + color + '"/>';
  }
  function niceMax(v) {
    if (v <= 0) return 1;
    const p = Math.pow(10, Math.floor(Math.log10(v)));
    for (const m of [1, 2, 2.5, 5, 10]) if (v <= m * p) return m * p;
    return 10 * p;
  }

  function chart3d(cfg, c) {
    const kind = cfg.kind || 'column';
    const mode = cfg.mode || 'clustered'; // clustered | stacked | percent | depth
    const labels = cfg.labels || [];
    let series = (cfg.series || []).map((s, i) => ({ name: s.name || 'Series ' + (i + 1), data: s.data || [], color: s.color || PALETTE[i % PALETTE.length] }));
    if (!series.length) throw new Error('no series');
    const n = Math.max(labels.length, ...series.map((s) => s.data.length));
    const W = 680, legendH = 30, titleH = cfg.title ? 30 : 8;
    let out = '';
    const unit = mode === 'percent' ? '%' : '';
    if (mode === 'percent') {
      series = series.map((s) => ({ ...s, data: s.data.slice() }));
      for (let i = 0; i < n; i++) {
        const tot = series.reduce((a, s) => a + Math.max(0, +s.data[i] || 0), 0) || 1;
        for (const s of series) s.data[i] = (Math.max(0, +s.data[i] || 0) / tot) * 100;
      }
    }
    // ---------------------------------------------------------------- pie
    if (kind === 'pie') {
      const s = series[0];
      const total = s.data.reduce((a, v) => a + Math.max(0, +v || 0), 0) || 1;
      const H = 340 + titleH;
      const cx = W / 2 - 60, cy = titleH + 150, rx = 190, ry = 95, th = 34;
      let a0 = -Math.PI / 2;
      const slices = s.data.map((v, i) => { const a = (Math.max(0, +v || 0) / total) * Math.PI * 2; const r = { a0, a1: a0 + a, color: PALETTE[i % PALETTE.length], v, i }; a0 += a; return r; });
      const pt = (a, z) => [cx + rx * Math.cos(a), cy + ry * Math.sin(a) + z];
      const arc = (u, v, z, steps) => { const p = []; for (let k = 0; k <= steps; k++) p.push(pt(u + ((v - u) * k) / steps, z)); return p; };
      // side walls (only the front half is seen), then the tops
      for (const sl of slices) {
        const lo = Math.max(sl.a0, 0), hi = Math.min(sl.a1, Math.PI);
        for (const [u, v] of [[lo, hi], [Math.max(sl.a0, 2 * Math.PI), Math.min(sl.a1, 3 * Math.PI)], [Math.max(sl.a0, -2 * Math.PI), Math.min(sl.a1, -Math.PI)]]) {
          if (v <= u + 1e-6) continue;
          const steps = Math.max(2, Math.ceil(((v - u) / Math.PI) * 30));
          out += poly([...arc(u, v, 0, steps), ...arc(v, u, th, steps)], shade(sl.color, -0.3));
        }
      }
      for (const sl of slices) {
        const steps = Math.max(2, Math.ceil(((sl.a1 - sl.a0) / Math.PI) * 40));
        out += poly([[cx, cy], ...arc(sl.a0, sl.a1, 0, steps)], sl.color, ' stroke="' + c.wall + '" stroke-width="1"');
      }
      // labels in the slices, legend on the right
      for (const sl of slices) {
        const am = (sl.a0 + sl.a1) / 2, p = [cx + rx * 0.62 * Math.cos(am), cy + ry * 0.62 * Math.sin(am)];
        if (sl.a1 - sl.a0 > 0.25) out += text(p[0], p[1] + 4, Math.round(((Math.max(0, +sl.v) || 0) / total) * 100) + '%', { fill: '#fff', weight: 600 });
      }
      labels.forEach((l, i) => { const y = titleH + 70 + i * 24; out += '<rect x="' + (W - 150) + '" y="' + (y - 10) + '" width="12" height="12" fill="' + PALETTE[i % PALETTE.length] + '"/>' + text(W - 132, y, l, { anchor: 'start' }); });
      return wrap(W, H, cfg.title, out, c);
    }
    // ---------------------------------------------------------------- column / bar / line
    const horizontal = kind === 'bar';
    const H = 380 + titleH;
    const L = horizontal ? 90 : 56, R = 30 + 40, T = titleH + 18, B = 46 + legendH;
    const pw = W - L - R, ph = H - T - B;
    const stacked = mode === 'stacked' || mode === 'percent';
    const depthMode = mode === 'depth' || kind === 'line';
    const maxVal = mode === 'percent' ? 100 : niceMax(stacked ? Math.max(...Array.from({ length: n }, (_, i) => series.reduce((a, s) => a + Math.max(0, +s.data[i] || 0), 0))) : Math.max(...series.flatMap((s) => s.data.map((v) => +v || 0))));
    const rows = depthMode ? series.length : 1;
    const D = depthMode ? Math.min(46, 150 / rows) : 34; // depth of the floor
    const dx = depthMode ? D * rows * 0.55 : D * 0.6, dy = depthMode ? D * rows * 0.4 : D * 0.5;
    // the front plane of the plot: x0..x1, y0 (top)..y1 (bottom)
    const x0 = L, x1 = L + pw - dx, y0 = T + dy, y1 = T + ph;
    const fw = x1 - x0, fh = y1 - y0;
    const val = (v) => (v / maxVal);
    // walls and grid
    out += poly([[x0 + dx, y0 - dy], [x1 + dx, y0 - dy], [x1 + dx, y1 - dy], [x0 + dx, y1 - dy]], c.wall); // back wall
    out += poly([[x0, y1], [x1, y1], [x1 + dx, y1 - dy], [x0 + dx, y1 - dy]], shade(c.wall, c.dark ? 0.08 : -0.06)); // floor
    out += poly([[x0, y0], [x0 + dx, y0 - dy], [x0 + dx, y1 - dy], [x0, y1]], shade(c.wall, c.dark ? 0.04 : -0.03)); // left wall
    for (let t = 0; t <= 5; t++) {
      const v = (maxVal * t) / 5;
      if (!horizontal) {
        const y = y1 - val(v) * fh;
        out += '<path d="M' + num(x0) + ' ' + num(y) + 'L' + num(x0 + dx) + ' ' + num(y - dy) + 'L' + num(x1 + dx) + ' ' + num(y - dy) + '" stroke="' + c.grid + '" fill="none"/>';
        out += text(x0 - 6, y + 4, num(v) + unit, { anchor: 'end', size: 11, fill: c.muted });
      } else {
        const x = x0 + val(v) * fw;
        out += '<path d="M' + num(x) + ' ' + num(y1) + 'L' + num(x + dx) + ' ' + num(y1 - dy) + 'L' + num(x + dx) + ' ' + num(y0 - dy) + '" stroke="' + c.grid + '" fill="none"/>';
        out += text(x, y1 + 16, num(v) + unit, { size: 11, fill: c.muted });
      }
    }
    const band = (horizontal ? fh : fw) / Math.max(n, 1);
    // category labels
    for (let i = 0; i < n; i++) {
      const lab = labels[i] != null ? labels[i] : String(i + 1);
      if (!horizontal) out += text(x0 + band * (i + 0.5) + dx * 0.0, y1 + 16 + (depthMode ? 0 : 0), lab, { size: 11, fill: c.muted });
      else out += text(x0 - 8, y0 + band * (i + 0.5) + 4, lab, { anchor: 'end', size: 11, fill: c.muted });
    }
    if (kind === 'line') {
      // ribbons: the first series in front
      for (let si = series.length - 1; si >= 0; si--) {
        const s = series[si], k = depthMode ? (rows - 1 - si) / Math.max(rows - 1, 1) : 0;
        const ox = dx * (rows > 1 ? k * (1 - 0.18) : 0) * 0.9, oy = dy * (rows > 1 ? k * (1 - 0.18) : 0) * 0.9;
        const pts = Array.from({ length: n }, (_, i) => [x0 + band * (i + 0.5) + ox, y1 - val(+s.data[i] || 0) * fh - oy]);
        const t = 7;
        let g = '';
        for (let i = 0; i + 1 < n; i++) {
          const [p, q] = [pts[i], pts[i + 1]];
          g += poly([p, q, [q[0] + dx * 0.16, q[1] - dy * 0.16], [p[0] + dx * 0.16, p[1] - dy * 0.16]], shade(s.color, 0.3));
          g += poly([[p[0], p[1]], [q[0], q[1]], [q[0], q[1] + t], [p[0], p[1] + t]], s.color);
        }
        out += g;
      }
    } else {
      const order = depthMode ? [...series.keys()].reverse() : [...series.keys()];
      for (const si of order) {
        const s = series[si];
        for (let i = 0; i < n; i++) {
          const v = Math.max(0, +s.data[i] || 0);
          if (horizontal) {
            const grp = depthMode || stacked ? 1 : series.length, bh = (band * 0.66) / grp;
            const yTop = y0 + band * i + band * 0.17 + (depthMode || stacked ? 0 : si * bh);
            const prev = stacked ? series.slice(0, si).reduce((a, q) => a + Math.max(0, +q.data[i] || 0), 0) : 0;
            const bx = x0 + val(prev) * fw, bw = val(v) * fw;
            const k = depthMode ? (rows - 1 - si) : 0;
            out += box(bx + dx * 0.12 * k, yTop - dy * 0.12 * k, bw, bh, dx * 0.4, dy * 0.4, s.color);
          } else {
            const grp = depthMode || stacked ? 1 : series.length, bw = (band * 0.66) / grp;
            const bx = x0 + band * i + band * 0.17 + (depthMode || stacked ? 0 : si * bw);
            const prev = stacked ? series.slice(0, si).reduce((a, q) => a + Math.max(0, +q.data[i] || 0), 0) : 0;
            const top = y1 - val(prev + v) * fh, bh = val(v) * fh;
            const k = depthMode ? (rows - 1 - si) / Math.max(rows - 1, 1) : 0;
            const sx = dx * 0.78 * k, sy = dy * 0.78 * k, ds = depthMode ? 0.18 : 0.6;
            out += box(bx + sx, top - sy, bw, bh, dx * ds + (depthMode ? 0 : 0), dy * ds, s.color);
          }
        }
      }
    }
    // legend
    let lx = L;
    series.forEach((s) => { out += '<rect x="' + lx + '" y="' + (H - 22) + '" width="12" height="12" fill="' + s.color + '"/>' + text(lx + 17, H - 12, s.name, { anchor: 'start', size: 12 }); lx += 38 + s.name.length * 7; });
    return wrap(W, H, cfg.title, out, c);
  }
  function wrap(W, H, title, inner, c) {
    return '<svg xmlns="' + NS + '" viewBox="0 0 ' + W + ' ' + H + '" style="width:100%;max-width:' + W + 'px;height:auto;color:' + c.fg + ';font-family:inherit" role="img">'
      + (title ? text(W / 2, 20, title, { size: 15, weight: 600 }) : '') + inner + '</svg>';
  }
  ML.register({
    name: 'chart3d', selector: '.ml-diagram[data-kind="chart3d"]', themed: true, key: (el) => el.dataset.h,
    async load() {},
    async render(el) {
      const c = colors();
      try {
        const cfg = relaxed(srcOf(el));
        el.innerHTML = chart3d(cfg, c);
      } catch (e) {
        el.innerHTML = '<pre class="ml-src">' + escapeHtml(el.dataset.src || '') + '</pre>';
        errorBox(el, '3D chart: ' + (e && e.message ? e.message : e));
      }
    },
  });
  ML.chart3d = chart3d;

  // =================================================================== Include file: a file symbol with its name
  const KINDS = [
    ['file-doc', /^(doc|docx|odt|rtf|txt|pages|dotx)$/], ['file-sheet', /^(xls|xlsx|ods|csv|tsv|numbers|xlsm)$/], ['file-pres', /^(ppt|pptx|odp|key|potx)$/],
    ['pdf', /^pdf$/], ['file-md', /^(md|markdown|mdd|mds|mdp|mtd|mts|mtp|mdt|mtt)$/], ['file-image', /^(png|jpe?g|gif|svg|webp|bmp|tiff?|heic|avif)$/],
    ['file-archive', /^(zip|gz|tgz|7z|rar|tar)$/], ['file-code', /^(js|ts|py|rs|go|java|c|cpp|h|cs|rb|php|sh|json|ya?ml|toml|xml|html|css|sql)$/],
  ];
  const ICON_SVG = {};
  function fileIcon(href) {
    const ext = (decodeURIComponent(String(href).split(/[?#]/)[0]).split('.').pop() || '').toLowerCase();
    const kind = (KINDS.find(([, re]) => re.test(ext)) || ['file'])[0];
    return { kind, ext };
  }
  ML.register({
    name: 'filelink', selector: 'a[title^="file:"]', key: (el) => (el.getAttribute('href') || '') + '|' + el.getAttribute('title') + '|' + (el.dataset.name ?? el.textContent),
    async load() {},
    async render(el) {
      const name = el.dataset.name ?? (el.dataset.name = el.textContent);
      const place = (el.getAttribute('title') || '').slice(5) || 'under';
      const { kind, ext } = fileIcon(el.getAttribute('href') || '');
      el.classList.add('ml-file', 'ml-file-' + place);
      const sym = window.MDIcons ? window.MDIcons.icon(kind, 44) : '<svg class="md-i" width="44" height="44" viewBox="0 0 24 24"><path d="M6 3h8l4 4v14H6z" fill="none" stroke="currentColor" stroke-width="1.4"/></svg>';
      el.innerHTML = '<span class="ml-file-sym">' + sym + (ext ? '<small>' + esc(ext.toUpperCase()) + '</small>' : '') + '</span><span class="ml-file-name">' + esc(name) + '</span>';
      ICON_SVG[kind] = 1;
    },
  });

  // =================================================================== SmartArt
  /** The items of the block: "- a", "  - b" (or plain lines) → [{ text, kids: [...] }]. */
  function parseItems(src) {
    const root = { kids: [], depth: -1 }, stack = [root];
    for (const raw of src.split('\n')) {
      if (!raw.trim()) continue;
      const m = /^(\s*)(?:[-*+]|\d+[.)])?\s*(.*)$/.exec(raw.replace(/\t/g, '  '));
      const depth = Math.floor(m[1].length / 2);
      const node = { text: m[2].trim(), kids: [], depth };
      while (stack.length > 1 && stack[stack.length - 1].depth >= depth) stack.pop();
      stack[stack.length - 1].kids.push(node);
      stack.push(node);
    }
    return root.kids;
  }
  function wrapText(s, max) {
    const words = String(s).split(/\s+/), lines = [];
    let cur = '';
    for (const w of words) {
      if (cur && (cur + ' ' + w).length > max) { lines.push(cur); cur = w; } else cur = cur ? cur + ' ' + w : w;
    }
    if (cur) lines.push(cur);
    return lines;
  }
  /** Text centred in a box of width w around (cx, cy); children smaller below. Returns SVG. */
  function label(cx, cy, w, item, o) {
    o = o || {};
    const fill = o.fill || '#fff', size = o.size || 15;
    const maxc = Math.max(4, Math.floor(w / (size * 0.56)));
    const lines = wrapText(item.text, maxc);
    const kids = (item.kids || []).flatMap((k) => wrapText('• ' + k.text, Math.floor(w / ((size - 3) * 0.56)))).slice(0, o.maxKids == null ? 6 : o.maxKids);
    const total = lines.length * (size + 3) + (kids.length ? 4 + kids.length * (size) : 0);
    let y = cy - total / 2 + size;
    let s = '';
    for (const l of lines) { s += text(cx, y, l, { size, fill, weight: 600 }); y += size + 3; }
    y += kids.length ? 4 : 0;
    for (const k of kids) { s += text(cx, y, k, { size: size - 3, fill }); y += size; }
    return s;
  }
  const rect = (x, y, w, h, fill, r, extra) => '<rect x="' + num(x) + '" y="' + num(y) + '" width="' + num(w) + '" height="' + num(h) + '" rx="' + (r == null ? 8 : r) + '" fill="' + fill + '"' + (extra || '') + '/>';

  const SMART = {
    list(items) { // vertical bars
      const bh = 62, gap = 12, W = 640, H = items.length * (bh + gap) + gap;
      let s = '';
      items.forEach((it, i) => {
        const y = gap + i * (bh + gap), col = PALETTE[i % PALETTE.length];
        s += rect(20, y, W - 40, Math.max(bh, 30 + it.kids.length * 14), col) + label(W / 2, y + Math.max(bh, 30 + it.kids.length * 14) / 2, W - 80, it);
      });
      return [W, Math.max(H, 60), s];
    },
    blocks(items) { // grid of blocks
      const cols = Math.min(4, Math.max(1, Math.ceil(Math.sqrt(items.length)))), bw = 150, bh = 90, gap = 14;
      const rows = Math.ceil(items.length / cols), W = cols * (bw + gap) + gap, H = rows * (bh + gap) + gap;
      let s = '';
      items.forEach((it, i) => { const x = gap + (i % cols) * (bw + gap), y = gap + Math.floor(i / cols) * (bh + gap); s += rect(x, y, bw, bh, PALETTE[i % PALETTE.length]) + label(x + bw / 2, y + bh / 2, bw - 14, it, { size: 14, maxKids: 2 }); });
      return [W, H, s];
    },
    process(items) { // chevrons, left to right
      const n = items.length, gap = 6, W = 680, cw = (W - 20) / n + 10, h = 110;
      let s = '';
      items.forEach((it, i) => {
        const x = 10 + i * (cw - 10 + gap), col = PALETTE[i % PALETTE.length], p = 26;
        s += poly(i === 0 ? [[x, 10], [x + cw - p, 10], [x + cw, 10 + h / 2], [x + cw - p, 10 + h], [x, 10 + h]] : [[x, 10], [x + cw - p, 10], [x + cw, 10 + h / 2], [x + cw - p, 10 + h], [x, 10 + h], [x + p, 10 + h / 2]], col);
        s += label(x + cw / 2, 10 + h / 2, cw - 2 * p - 4, it, { size: n > 4 ? 12 : 14, maxKids: 2 });
      });
      return [W, h + 20, s];
    },
    steps(items) { // ascending staircase
      const n = items.length, bw = 130, bh = 60, W = n * (bw + 8) + 16, H = n * 44 + bh + 20;
      let s = '';
      items.forEach((it, i) => { const x = 8 + i * (bw + 8), y = H - 10 - bh - i * 44; s += rect(x, y, bw, bh + i * 44, PALETTE[i % PALETTE.length], 6) + label(x + bw / 2, y + bh / 2, bw - 10, it, { size: 13, maxKids: 0 }); });
      return [W, H, s];
    },
    cycle(items) {
      const n = items.length, R = 130, W = 460, H = 380, cx = W / 2, cy = H / 2, rw = 118, rh = 50;
      let s = '';
      const pos = items.map((_, i) => { const a = -Math.PI / 2 + (i * 2 * Math.PI) / n; return [cx + R * Math.cos(a) * 1.3, cy + R * Math.sin(a)]; });
      pos.forEach((p, i) => {
        const q = pos[(i + 1) % n];
        const ang = Math.atan2(q[1] - p[1], q[0] - p[0]), m = [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2];
        s += '<path d="M' + num(p[0] + (q[0] - p[0]) * 0.3) + ' ' + num(p[1] + (q[1] - p[1]) * 0.3) + 'L' + num(p[0] + (q[0] - p[0]) * 0.7) + ' ' + num(p[1] + (q[1] - p[1]) * 0.7) + '" stroke="' + PALETTE[i % PALETTE.length] + '" stroke-width="3" fill="none" opacity=".8"/>';
        s += poly([[m[0] + 9 * Math.cos(ang), m[1] + 9 * Math.sin(ang)], [m[0] + 9 * Math.cos(ang + 2.5), m[1] + 9 * Math.sin(ang + 2.5)], [m[0] + 9 * Math.cos(ang - 2.5), m[1] + 9 * Math.sin(ang - 2.5)]], PALETTE[i % PALETTE.length]);
      });
      pos.forEach((p, i) => { s += rect(p[0] - rw / 2, p[1] - rh / 2, rw, rh, PALETTE[i % PALETTE.length], 25) + label(p[0], p[1], rw - 14, items[i], { size: 13, maxKids: 0 }); });
      return [W, H, s];
    },
    hierarchy(items) { // the nesting is the tree; several top items get a common (empty) root
      const root = items.length === 1 ? items[0] : { text: '', kids: items, hidden: true };
      let leaf = 0;
      const bw = 112, bh = 44, gx = 16, gy = 44;
      const place = (n, d) => { n.d = d; if (!n.kids.length) n.x = leaf++; else { n.kids.forEach((k) => place(k, d + 1)); n.x = (n.kids[0].x + n.kids[n.kids.length - 1].x) / 2; } };
      place(root, 0);
      let maxd = 0; (function f(n) { maxd = Math.max(maxd, n.d); n.kids.forEach(f); })(root);
      const W = Math.max(leaf, 1) * (bw + gx) + gx, H = (maxd + 1) * (bh + gy) + gy - 10;
      let s = '', k = 0;
      (function draw(n) {
        const x = gx + n.x * (bw + gx), y = 10 + n.d * (bh + gy);
        if (!n.hidden) s += rect(x, y, bw, bh, PALETTE[n.d % PALETTE.length], 6);
        const my = y + bh;
        for (const c of n.kids) {
          const cx = gx + c.x * (bw + gx), cy = 10 + c.d * (bh + gy);
          s += '<path d="M' + num(x + bw / 2) + ' ' + num(n.hidden ? y : my) + 'V' + num((my + cy) / 2) + 'H' + num(cx + bw / 2) + 'V' + num(cy) + '" stroke="#8b949e" fill="none" stroke-width="1.5"/>';
          draw(c);
        }
        if (!n.hidden) s += label(x + bw / 2, y + bh / 2, bw - 10, { text: n.text, kids: [] }, { size: 12 });
        k++;
      })(root);
      return [W, H, s];
    },
    pyramid(items) {
      const n = items.length, W = 560, h = 58, gap = 4, H = n * (h + gap);
      let s = '';
      items.forEach((it, i) => { // the first item is the top
        const w0 = (W * i) / n, w1 = (W * (i + 1)) / n, y = i * (h + gap), cx = W / 2;
        s += poly([[cx - w0 / 2 - (i === 0 ? 0 : 0), y], [cx + w0 / 2, y], [cx + w1 / 2, y + h], [cx - w1 / 2, y + h]], PALETTE[i % PALETTE.length]);
        s += label(cx, y + h / 2 + 4, Math.max(60, (w0 + w1) / 2 - 24), it, { size: 13, maxKids: 0 });
      });
      return [W, H, s];
    },
    funnel(items) {
      const n = items.length, W = 560, h = 56, gap = 4, H = n * (h + gap);
      let s = '';
      items.forEach((it, i) => {
        const w0 = W * (1 - i / (n + 0.6)), w1 = W * (1 - (i + 1) / (n + 0.6)), y = i * (h + gap), cx = W / 2;
        s += poly([[cx - w0 / 2, y], [cx + w0 / 2, y], [cx + w1 / 2, y + h], [cx - w1 / 2, y + h]], PALETTE[i % PALETTE.length]);
        s += label(cx, y + h / 2, w1 - 20, it, { size: 13, maxKids: 0 });
      });
      return [W, H, s];
    },
    matrix(items) { // up to four quadrants around a centre
      const W = 460, H = 360, g = 8, qw = 200, qh = 160;
      const cx = W / 2, cy = H / 2;
      const pos = [[cx - g / 2 - qw, cy - g / 2 - qh], [cx + g / 2, cy - g / 2 - qh], [cx - g / 2 - qw, cy + g / 2], [cx + g / 2, cy + g / 2]];
      let s = '';
      items.slice(0, 4).forEach((it, i) => { s += rect(pos[i][0], pos[i][1], qw, qh, PALETTE[i % PALETTE.length], 8) + label(pos[i][0] + qw / 2, pos[i][1] + qh / 2, qw - 24, it, { size: 14, maxKids: 4 }); });
      return [W, H, s];
    },
    venn(items) {
      const n = Math.min(items.length, 4), W = 520, H = 360, r = n <= 2 ? 120 : 105, cx = W / 2, cy = H / 2;
      const spots = n === 1 ? [[0, 0]] : n === 2 ? [[-70, 0], [70, 0]] : n === 3 ? [[0, -62], [-70, 50], [70, 50]] : [[-65, -55], [65, -55], [-65, 55], [65, 55]];
      let s = '';
      items.slice(0, n).forEach((it, i) => { s += '<circle cx="' + (cx + spots[i][0]) + '" cy="' + (cy + spots[i][1]) + '" r="' + r + '" fill="' + PALETTE[i % PALETTE.length] + '" fill-opacity=".55" stroke="' + PALETTE[i % PALETTE.length] + '"/>'; });
      items.slice(0, n).forEach((it, i) => { const k = n === 1 ? 0 : 0.6; s += label(cx + spots[i][0] * (1 + k), cy + spots[i][1] * (1 + k), 100, { text: it.text, kids: [] }, { size: 13, fill: 'currentColor' }); });
      return [W, H, s];
    },
    relationship(items) { // the first item in the middle, the others around it
      const [mid, ...rest] = items, n = rest.length, W = 520, H = 400, cx = W / 2, cy = H / 2;
      let s = '';
      rest.forEach((it, i) => {
        const a = -Math.PI / 2 + (i * 2 * Math.PI) / Math.max(n, 1), x = cx + 190 * Math.cos(a), y = cy + 140 * Math.sin(a);
        s += '<path d="M' + cx + ' ' + cy + 'L' + num(x) + ' ' + num(y) + '" stroke="' + PALETTE[(i + 1) % PALETTE.length] + '" stroke-width="2.5"/>';
      });
      rest.forEach((it, i) => {
        const a = -Math.PI / 2 + (i * 2 * Math.PI) / Math.max(n, 1), x = cx + 190 * Math.cos(a), y = cy + 140 * Math.sin(a);
        s += rect(x - 62, y - 28, 124, 56, PALETTE[(i + 1) % PALETTE.length], 28) + label(x, y, 106, it, { size: 12, maxKids: 0 });
      });
      if (mid) s += '<circle cx="' + cx + '" cy="' + cy + '" r="52" fill="' + PALETTE[0] + '"/>' + label(cx, cy, 90, { text: mid.text, kids: [] }, { size: 14 });
      return [W, H, s];
    },
  };
  ML.smartartTypes = Object.keys(SMART);
  ML.register({
    name: 'smartart', selector: '.ml-diagram[data-kind="smartart"]', themed: true, key: (el) => el.dataset.h,
    async load() {},
    async render(el) {
      const c = colors(), o = opts(el);
      try {
        const items = parseItems(srcOf(el));
        if (!items.length) throw new Error('no items: write one item per line, nested items indented');
        const fn = SMART[(o.type || 'list').toLowerCase()];
        if (!fn) throw new Error('unknown type “' + o.type + '” (' + Object.keys(SMART).join(', ') + ')');
        const [W, H, inner] = fn(items);
        el.innerHTML = '<svg xmlns="' + NS + '" viewBox="0 0 ' + W + ' ' + H + '" style="width:100%;max-width:' + W + 'px;height:auto;color:' + c.fg + ';font-family:inherit" role="img">' + inner + '</svg>';
      } catch (e) {
        el.innerHTML = '<pre class="ml-src">' + escapeHtml(el.dataset.src || '') + '</pre>';
        errorBox(el, 'SmartArt: ' + (e && e.message ? e.message : e));
      }
    },
  });

  // =================================================================== data tables: Chart | Table
  // The table view of a chart or SmartArt block ({tabs=table}), built from the block's own source.
  const cell = (v) => (v == null ? '' : typeof v === 'object' ? esc(JSON.stringify(v)) : esc(String(v)));
  const tbl = (head, rows) => '<table><thead><tr>' + head.map((x) => '<th>' + cell(x) + '</th>').join('') + '</tr></thead><tbody>' +
    rows.map((r) => '<tr>' + r.map((x) => '<td>' + cell(x) + '</td>').join('') + '</tr>').join('') + '</tbody></table>';
  function seriesTable(labels, series) {
    const n = Math.max(labels.length, ...series.map((s) => (s.data || []).length));
    const rows = [];
    for (let i = 0; i < n; i++) rows.push([labels[i] ?? i + 1, ...series.map((s) => { const v = (s.data || [])[i]; return v && typeof v === 'object' ? (v.y ?? JSON.stringify(v)) : v; })]);
    return tbl(['', ...series.map((s, i) => s.label ?? s.name ?? 'Series ' + (i + 1))], rows);
  }
  function pointTable(series) {
    return series.map((s, i) => {
      const pts = (s.data || []).map((p) => (p && typeof p === 'object' ? p : { y: p }));
      const keys = ['x', 'y', 'r'].filter((k) => pts.some((p) => p[k] !== undefined));
      return '<p><strong>' + cell(s.label ?? s.name ?? 'Series ' + (i + 1)) + '</strong></p>' + tbl(keys, pts.map((p) => keys.map((k) => p[k])));
    }).join('');
  }
  function dataTable(kind, src) {
    if (kind === 'smartart' || kind === 'smart-art') {
      const rows = [], stack = [];
      for (const line of src.split('\n')) {
        const m = /^(\s*)[-*+]\s+(.*\S)\s*$/.exec(line);
        if (!m) continue;
        const level = Math.floor(m[1].replace(/\t/g, '    ').length / 2);
        stack.length = level;
        stack[level] = m[2];
        rows.push([rows.length + 1, m[2], level + 1, level ? stack[level - 1] ?? '' : '']);
      }
      return rows.length ? tbl(['#', 'Item', 'Level', 'Parent'], rows) : null;
    }
    const o = ML.relaxedJson(src);
    if (kind === 'chart' || kind === 'chartjs' || kind === 'chart.js') {
      const d = o.data || {};
      const ds = d.datasets || [];
      if (!ds.length) return null;
      return d.labels ? seriesTable(d.labels, ds) : pointTable(ds);
    }
    if (kind === 'chart3d' || kind === 'chart-3d') return seriesTable(o.labels || [], o.series || []);
    if (kind === 'plotly') {
      const traces = Array.isArray(o) ? o : o.data || [];
      return traces.map((t, i) => {
        const name = '<p><strong>' + cell(t.name ?? 'Trace ' + (i + 1)) + (t.type ? ' (' + cell(t.type) + ')' : '') + '</strong></p>';
        if (Array.isArray(t.z) && Array.isArray(t.z[0])) return name + tbl(['', ...(t.x || t.z[0].map((_, k) => k + 1))], t.z.map((row, r) => [(t.y || [])[r] ?? r + 1, ...row]));
        // every list of values of the trace (x, y, open, high, low, close, values, labels, error bars, …), the usual ones first
        const first = ['x', 'y', 'z', 'open', 'high', 'low', 'close', 'values', 'labels', 'parents', 'ids', 'text', 'r', 'theta', 'lat', 'lon', 'a', 'b', 'c', 'u', 'v', 'w', 'measure', 'base', 'width'];
        const isCol = (k) => Array.isArray(t[k]) && !t[k].some((v) => Array.isArray(v));
        const cols = [...first.filter(isCol), ...Object.keys(t).filter((k) => !first.includes(k) && isCol(k))];
        const n = Math.max(0, ...cols.map((k) => t[k].length));
        return name + tbl(cols, Array.from({ length: n }, (_, r) => cols.map((k) => t[k][r])));
      }).join('');
    }
    if (kind === 'vega-lite' || kind === 'vega') {
      const vals = (o.data && o.data.values) || [];
      if (!vals.length) return null;
      const keys = [...new Set(vals.flatMap((r) => Object.keys(r)))];
      return tbl(keys, vals.map((r) => keys.map((k) => r[k])));
    }
    return null;
  }
  ML.fillDataTables = () => {
    for (const box of document.querySelectorAll('#ml-content .ml-datatable')) {
      const src = box.querySelector('pre.ml-tsrc')?.textContent ?? '';
      if (box.dataset.done === src) continue;
      let html = null;
      try { html = dataTable(box.dataset.kind, src); } catch (e) { html = '<p class="ml-chunk-note">The data of this block cannot be shown as a table: ' + esc(e.message || e) + '</p>'; }
      box.dataset.done = src;
      box.querySelector('table, p, .ml-tnone')?.remove();
      box.querySelectorAll('table, p, .ml-tnone').forEach((e) => e.remove());
      box.insertAdjacentHTML('beforeend', html || '<p class="ml-tnone">No data.</p>');
    }
  };
})(window.ML);
