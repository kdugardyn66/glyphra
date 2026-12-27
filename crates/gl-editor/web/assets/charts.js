/* Glyphra — the Chart gallery (all the chart types of ONLYOFFICE, in groups with a picture of each) and the
 * SmartArt menu. 2D charts are Chart.js blocks, 3D columns/bars/lines/pies are ```chart3d blocks (SVG),
 * stock and 3D scatter/surface charts are Plotly blocks. */
(function () {
  'use strict';
  const MD = window.MD;
  const E = MD.editor;
  const { h } = MD;
  const C = (id, spec) => { spec.id = id; spec.editing = true; MD.commands.set(id, spec); return spec; };

  const L4 = ['Q1', 'Q2', 'Q3', 'Q4'];
  const SA = [12, 19, 15, 22], SB = [8, 14, 18, 16], SC = [5, 9, 7, 12];
  const json = (o) => JSON.stringify(o, null, 2);
  const pct = (arrs) => L4.map((_, i) => { const t = arrs.reduce((a, s) => a + s[i], 0); return arrs.map((s) => Math.round((s[i] / t) * 1000) / 10); }).reduce((acc, col) => col.map((v, k) => (acc[k] || []).concat(v)), []);

  // ------------------------------------------------------------------ the code of every chart type
  const ds = (arrs, extra, names) => arrs.map((d, i) => Object.assign({ label: (names || ['2025', '2026', '2027'])[i], data: d }, typeof extra === 'function' ? extra(i) : extra || {}));
  const chartjs = (type, datasets, options) => json({ type, data: { labels: L4, datasets }, options: options || {} });
  const stackedScales = (extra) => ({ scales: Object.assign({ x: { stacked: true }, y: { stacked: true } }, extra || {}) });
  const percentScales = (horizontal) => Object.assign({ scales: { x: { stacked: true, max: horizontal ? 100 : undefined }, y: { stacked: true, max: horizontal ? undefined : 100 } } }, horizontal ? { indexAxis: 'y' } : {});

  const column = (mode, horizontal) => {
    const two = [SA, SB];
    const opt = horizontal ? { indexAxis: 'y' } : {};
    if (mode === 'stacked') return chartjs('bar', ds(two), Object.assign({}, stackedScales(), opt));
    if (mode === 'percent') return chartjs('bar', ds(pct(two)), percentScales(horizontal));
    return chartjs('bar', ds(two), opt);
  };
  const line = (mode, markers) => {
    const two = [SA, SB], pr = markers ? 4 : 0;
    const sets = (arrs) => ds(arrs, { pointRadius: pr, fill: false, tension: 0 });
    if (mode === 'stacked') return chartjs('line', sets(two), stackedScales());
    if (mode === 'percent') return chartjs('line', sets(pct(two)), { scales: { y: { stacked: true, max: 100 } } });
    return chartjs('line', sets(two));
  };
  const area = (mode) => {
    const three = [SA, SB, SC];
    if (mode === 'stacked') return chartjs('line', ds(three, { fill: true, tension: 0.2 }), stackedScales());
    if (mode === 'percent') return chartjs('line', ds(pct(three), { fill: true, tension: 0.2 }), { scales: { y: { stacked: true, max: 100 } } });
    return chartjs('line', ds([SA, SB], { fill: true, tension: 0.2 }).map((d, i) => Object.assign(d, { backgroundColor: i ? 'rgba(242,142,43,.45)' : 'rgba(78,121,167,.45)' })));
  };
  const pie = (kind) => json({ type: kind, data: { labels: ['Product', 'Services', 'Licences', 'Other'], datasets: [{ data: [45, 25, 20, 10] }] } });
  const radar = (markers, filled) => json({ type: 'radar', data: { labels: ['Speed', 'Quality', 'Cost', 'Scope', 'Risk'], datasets: [{ label: 'Plan A', data: [4, 5, 3, 4, 2], fill: filled, pointRadius: markers ? 4 : 0 }, { label: 'Plan B', data: [3, 4, 5, 3, 4], fill: filled, pointRadius: markers ? 4 : 0 }] } });
  const pts = [[1, 2], [2, 4.5], [3, 3], [4, 6], [5, 5], [6, 8]].map(([x, y]) => ({ x, y }));
  const pts2 = [[1, 5], [2, 3], [3, 5.5], [4, 2.5], [5, 4], [6, 3.5]].map(([x, y]) => ({ x, y }));
  const scatter = (lines, smooth, markers) => json({ type: 'scatter', data: { datasets: [{ label: 'Series 1', data: pts, showLine: lines, tension: smooth ? 0.4 : 0, pointRadius: markers ? 4 : 0 }, { label: 'Series 2', data: pts2, showLine: lines, tension: smooth ? 0.4 : 0, pointRadius: markers ? 4 : 0 }] }, options: { scales: { x: { type: 'linear' } } } });
  const combo = (kind) => {
    if (kind === 'secondary') return json({ type: 'bar', data: { labels: L4, datasets: [{ type: 'bar', label: 'Revenue', data: [120, 190, 150, 220], yAxisID: 'y' }, { type: 'line', label: 'Margin %', data: [12, 18, 15, 24], yAxisID: 'y1', tension: 0.3 }] }, options: { scales: { y: { position: 'left' }, y1: { position: 'right', grid: { drawOnChartArea: false } } } } });
    if (kind === 'area') return json({ type: 'bar', data: { labels: L4, datasets: [{ type: 'line', label: 'Target', data: [20, 22, 24, 26], fill: true, tension: 0.2, order: 2 }, { type: 'bar', label: 'Actual', data: SA, order: 1 }] } });
    if (kind === 'custom') return json({ type: 'bar', data: { labels: L4, datasets: [{ type: 'bar', label: 'Sales', data: SA }, { type: 'line', label: 'Trend', data: SB, tension: 0.3 }, { type: 'line', label: 'Range', data: SC, fill: true, tension: 0.3 }] } });
    return json({ type: 'bar', data: { labels: L4, datasets: [{ type: 'bar', label: 'Sales', data: SA }, { type: 'line', label: 'Target', data: SB, tension: 0.3 }] } });
  };
  const c3 = (kind, mode, title) => json({ kind, mode, title, labels: L4, series: kind === 'pie' ? [{ name: 'Share', data: [45, 25, 20, 10] }] : [{ name: '2025', data: SA }, { name: '2026', data: SB }, { name: '2027', data: SC }] }).replace(/\n\s+/g, (m, o, s) => m);
  const c3pie = () => json({ kind: 'pie', labels: ['Product', 'Services', 'Licences', 'Other'], series: [{ name: 'Share', data: [45, 25, 20, 10] }] });
  const stock = () => {
    const x = ['2026-03-02', '2026-03-03', '2026-03-04', '2026-03-05', '2026-03-06', '2026-03-09', '2026-03-10'];
    return json({ data: [{ type: 'candlestick', x, open: [100, 104, 103, 108, 107, 111, 109], high: [106, 108, 109, 112, 113, 114, 113], low: [98, 101, 100, 105, 104, 108, 106], close: [104, 103, 108, 107, 111, 109, 112] }], layout: { xaxis: { rangeslider: { visible: false } }, yaxis: { title: 'Price' } } });
  };
  const sc3 = (mode) => {
    const xs = [1, 2, 3, 4, 5, 6, 7, 8], ys = xs.map((v) => Math.round(Math.sin(v / 1.5) * 10) / 10), zs = xs.map((v) => Math.round(Math.cos(v / 2) * 10) / 10);
    return json({ data: [{ type: 'scatter3d', mode, x: xs, y: ys, z: zs, marker: { size: 4 } }], layout: { scene: { xaxis: { title: 'X' }, yaxis: { title: 'Y' }, zaxis: { title: 'Z' } }, margin: { l: 0, r: 0, t: 10, b: 0 } } });
  };
  const surface = () => {
    const a = Array.from({ length: 15 }, (_, i) => -3 + i * 0.4286);
    const z = a.map((y) => a.map((x) => Math.round(Math.sin(Math.sqrt(x * x + y * y)) * 100) / 100));
    return json({ data: [{ type: 'surface', x: a.map((v) => Math.round(v * 10) / 10), y: a.map((v) => Math.round(v * 10) / 10), z }], layout: { margin: { l: 0, r: 0, t: 10, b: 0 } } });
  };

  // ------------------------------------------------------------------ the groups, as in ONLYOFFICE
  const T = (id, name, thumb, lang, code) => ({ id, name, thumb, lang, code });
  MD.chartGroups = [
    ['Column', [
      T('col', 'Clustered column', 'col', 'chart', column('clustered')),
      T('col-stacked', 'Stacked column', 'col-stacked', 'chart', column('stacked')),
      T('col-pct', '100% stacked column', 'col-pct', 'chart', column('percent')),
      T('col3d', '3-D clustered column', 'col3d', 'chart3d', c3('column', 'clustered')),
      T('col3d-stacked', '3-D stacked column', 'col3d-stacked', 'chart3d', c3('column', 'stacked')),
      T('col3d-pct', '3-D 100% stacked column', 'col3d-pct', 'chart3d', c3('column', 'percent')),
      T('col3d-depth', '3-D column', 'col3d-depth', 'chart3d', c3('column', 'depth')),
    ]],
    ['Line', [
      T('line', 'Line', 'line', 'chart', line('plain', false)),
      T('line-stacked', 'Stacked line', 'line-stacked', 'chart', line('stacked', false)),
      T('line-pct', '100% stacked line', 'line-pct', 'chart', line('percent', false)),
      T('line-m', 'Line with markers', 'line-m', 'chart', line('plain', true)),
      T('line-stacked-m', 'Stacked line with markers', 'line-stacked-m', 'chart', line('stacked', true)),
      T('line-pct-m', '100% stacked line with markers', 'line-pct-m', 'chart', line('percent', true)),
      T('line3d', '3-D line', 'line3d', 'chart3d', c3('line', 'depth')),
    ]],
    ['Pie', [
      T('pie', 'Pie', 'pie', 'chart', pie('pie')),
      T('donut', 'Doughnut', 'donut', 'chart', pie('doughnut')),
      T('pie3d', '3-D pie', 'pie3d', 'chart3d', c3pie()),
    ]],
    ['Bar', [
      T('bar', 'Clustered bar', 'bar', 'chart', column('clustered', true)),
      T('bar-stacked', 'Stacked bar', 'bar-stacked', 'chart', column('stacked', true)),
      T('bar-pct', '100% stacked bar', 'bar-pct', 'chart', column('percent', true)),
      T('bar3d', '3-D clustered bar', 'bar3d', 'chart3d', c3('bar', 'clustered')),
      T('bar3d-stacked', '3-D stacked bar', 'bar3d-stacked', 'chart3d', c3('bar', 'stacked')),
      T('bar3d-pct', '3-D 100% stacked bar', 'bar3d-pct', 'chart3d', c3('bar', 'percent')),
    ]],
    ['Area', [
      T('area', 'Area', 'area', 'chart', area('plain')),
      T('area-stacked', 'Stacked area', 'area-stacked', 'chart', area('stacked')),
      T('area-pct', '100% stacked area', 'area-pct', 'chart', area('percent')),
    ]],
    ['Stock', [T('stock', 'Stock (open-high-low-close)', 'stock', 'plotly', stock())]],
    ['XY (Scatter)', [
      T('scatter', 'Scatter', 'scatter', 'chart', scatter(false, false, true)),
      T('scatter-sm-m', 'Scatter with smooth lines and markers', 'scatter-sm-m', 'chart', scatter(true, true, true)),
      T('scatter-sm', 'Scatter with smooth lines', 'scatter-sm', 'chart', scatter(true, true, false)),
      T('scatter-l-m', 'Scatter with straight lines and markers', 'scatter-l-m', 'chart', scatter(true, false, true)),
      T('scatter-l', 'Scatter with straight lines', 'scatter-l', 'chart', scatter(true, false, false)),
      T('scatter3d', '3-D scatter', 'scatter3d', 'plotly', sc3('markers')),
      T('scatter3d-l', '3-D scatter with lines', 'scatter3d-l', 'plotly', sc3('lines+markers')),
      T('surface', '3-D surface', 'surface', 'plotly', surface()),
    ]],
    ['Radar', [
      T('radar', 'Radar', 'radar', 'chart', radar(false, false)),
      T('radar-m', 'Radar with markers', 'radar-m', 'chart', radar(true, false)),
      T('radar-f', 'Filled radar', 'radar-f', 'chart', radar(false, true)),
    ]],
    ['Combo', [
      T('combo', 'Clustered column – line', 'combo', 'chart', combo('plain')),
      T('combo-2', 'Clustered column – line on secondary axis', 'combo-2', 'chart', combo('secondary')),
      T('combo-area', 'Stacked area – clustered column', 'combo-area', 'chart', combo('area')),
      T('combo-custom', 'Custom combination', 'combo-custom', 'chart', combo('custom')),
    ]],
  ];
  // the flat list the Chart command looks in
  MD.charts = MD.chartGroups.flatMap(([g, items]) => items.map((d) => Object.assign({ group: g, icon: 'chart' }, d)));

  // ------------------------------------------------------------------ the pictures (grey, like ONLYOFFICE's)
  const DK = '#3b3b3b', MID = '#9b9b9b', LT = '#c9c9c9';
  const svg = (inner) => '<svg viewBox="0 0 48 40" width="48" height="40" aria-hidden="true">' + inner + '</svg>';
  const axes = '<path d="M5 4v31h39" fill="none" stroke="' + DK + '" stroke-width="1.5"/>';
  const R = (x, y, w, hh, f) => '<rect x="' + x + '" y="' + y + '" width="' + w + '" height="' + hh + '" fill="' + f + '"/>';
  const P = (pts, f, extra) => '<polygon points="' + pts + '" fill="' + f + '"' + (extra || '') + '/>';
  const PL = (pts, c, w, dash) => '<polyline points="' + pts + '" fill="none" stroke="' + c + '" stroke-width="' + (w || 1.6) + '" stroke-linejoin="round"' + (dash ? ' stroke-dasharray="' + dash + '"' : '') + '/>';
  const dot = (x, y, c, r) => '<circle cx="' + x + '" cy="' + y + '" r="' + (r || 1.8) + '" fill="' + c + '"/>';
  /** Bars; mode clustered|stacked|pct; horizontal; d = 3D depth in px. */
  function bars(mode, horizontal, d) {
    const n = 4, a = [0.3, 0.5, 0.7, 0.95], b = [0.3, 0.3, 0.3, 0.3];
    let s = horizontal ? '<path d="M6 4v31h38" fill="none" stroke="' + DK + '" stroke-width="1.5"/>' : axes;
    const x0 = 8, y0 = 34, W = 34, Hh = 28;
    for (let i = 0; i < n; i++) {
      const frac = mode === 'pct' ? 1 : a[i], top = mode === 'stacked' ? a[i] * 0.7 : frac;
      const dark = mode === 'pct' ? 0.55 : mode === 'stacked' ? 0.7 : 1;
      const face = (cx, cy, w, hh, c) => (d ? P([cx + w + ',' + cy, cx + w + d + ',' + (cy - d), cx + w + d + ',' + (cy + hh - d), cx + w + ',' + (cy + hh)].join(' '), shadeG(c, -0.25)) + P([cx + ',' + cy, cx + d + ',' + (cy - d), cx + w + d + ',' + (cy - d), cx + w + ',' + cy].join(' '), shadeG(c, 0.25)) : '') + R(cx, cy, w, hh, c);
      if (!horizontal) {
        const bw = 6, x = x0 + i * 8;
        if (mode === 'clustered') s += face(x, y0 - a[i] * Hh, bw, a[i] * Hh, DK);
        else { const h1 = dark * Hh * (mode === 'pct' ? 1 : a[i]), h2 = mode === 'pct' ? Hh * 0.45 : (a[i] * 0.45) * Hh, hh1 = mode === 'pct' ? Hh : a[i] * Hh;
          s += face(x, y0 - hh1, bw, hh1 - (mode === 'pct' ? Hh * 0.5 : h2), LT) + face(x, y0 - (mode === 'pct' ? Hh * 0.5 : h2), bw, mode === 'pct' ? Hh * 0.5 : h2, DK); void h1; void top; void frac; }
      } else {
        const bh = 6, y = 8 + i * 6.5, w = (horizontal && mode === 'clustered') ? W * [0.95, 0.7, 0.5, 0.3][i] : W * (mode === 'pct' ? 1 : [0.95, 0.7, 0.5, 0.3][i]);
        if (mode === 'clustered') s += face(7, y, w, bh - 1, DK);
        else { const w2 = mode === 'pct' ? W * 0.5 : w * 0.55; s += face(7 + w2, y, w - w2, bh - 1, LT) + face(7, y, w2, bh - 1, DK); }
      }
    }
    return svg(s);
  }
  function shadeG(hex, f) { const n = parseInt(hex.slice(1), 16); const m = (c) => Math.round(f >= 0 ? c + (255 - c) * f : c * (1 + f)); return '#' + [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => m(v).toString(16).padStart(2, '0')).join(''); }
  function lines(mode, markers, d3) {
    const x = [8, 17, 26, 35, 42];
    const a = [28, 22, 25, 16, 13], b = [20, 17, 12, 10, 8];
    let s = axes;
    if (d3) {
      for (const [dy, c] of [[0, MID], [-6, DK]]) s += PL(x.map((v, i) => (v + (dy ? 4 : 0)) + ',' + ((dy ? b[i] : a[i]) + (dy ? 0 : 4))).join(' '), c, 4);
      return svg(s);
    }
    const aa = mode === 'plain' ? a : mode === 'stacked' ? a.map((v, i) => v - b[i] * 0.5) : a.map(() => 6), bb = mode === 'plain' ? b : mode === 'stacked' ? b.map((v) => v + 8) : b.map((v) => v + 8);
    s += PL(x.map((v, i) => v + ',' + (mode === 'plain' ? aa[i] : mode === 'stacked' ? 14 - i : 7)).join(' '), MID);
    s += PL(x.map((v, i) => v + ',' + (mode === 'plain' ? bb[i] : 18 - i * 1.5 + (mode === 'pct' ? 8 : 6))).join(' '), DK);
    if (markers) { x.forEach((v, i) => { s += dot(v, mode === 'plain' ? aa[i] : mode === 'stacked' ? 14 - i : 7, MID, 1.7) + dot(v, mode === 'plain' ? bb[i] : 18 - i * 1.5 + (mode === 'pct' ? 8 : 6), DK, 1.7); }); }
    return svg(s);
  }
  const arc = (cx, cy, r, a0, a1) => { const p = (a) => (cx + r * Math.cos(a)).toFixed(1) + ',' + (cy + r * Math.sin(a)).toFixed(1); return cx + ',' + cy + ' ' + Array.from({ length: 14 }, (_, k) => p(a0 + ((a1 - a0) * k) / 13)).join(' '); };
  const THUMBS = {
    col: () => bars('clustered', false, 0), 'col-stacked': () => bars('stacked', false, 0), 'col-pct': () => bars('pct', false, 0),
    col3d: () => bars('clustered', false, 3), 'col3d-stacked': () => bars('stacked', false, 3), 'col3d-pct': () => bars('pct', false, 3),
    'col3d-depth': () => svg(axes + [0, 1, 2].map((r) => [0, 1, 2].map((i) => P(((9 + i * 9 + (2 - r) * 3) + ',' + (30 - (2 - r) * 3)) + ' ' + ((9 + i * 9 + 6 + (2 - r) * 3) + ',' + (30 - (2 - r) * 3)) + ' ' + ((9 + i * 9 + 6 + (2 - r) * 3) + ',' + (30 - (2 - r) * 3 - 6 - i * 4 - r)) + ' ' + ((9 + i * 9 + (2 - r) * 3) + ',' + (30 - (2 - r) * 3 - 6 - i * 4 - r)), [DK, MID, LT][r])).join('')).join('')),
    bar: () => bars('clustered', true, 0), 'bar-stacked': () => bars('stacked', true, 0), 'bar-pct': () => bars('pct', true, 0),
    bar3d: () => bars('clustered', true, 3), 'bar3d-stacked': () => bars('stacked', true, 3), 'bar3d-pct': () => bars('pct', true, 3),
    line: () => lines('plain', false), 'line-stacked': () => lines('stacked', false), 'line-pct': () => lines('pct', false),
    'line-m': () => lines('plain', true), 'line-stacked-m': () => lines('stacked', true), 'line-pct-m': () => lines('pct', true), line3d: () => lines('plain', false, true),
    pie: () => svg(P(arc(24, 20, 16, -Math.PI / 2, Math.PI), DK) + P(arc(24, 20, 16, Math.PI, Math.PI * 1.5), MID)),
    donut: () => svg('<circle cx="24" cy="20" r="12" fill="none" stroke="' + DK + '" stroke-width="7"/><path d="M12 20a12 12 0 0 1 12-12" fill="none" stroke="' + MID + '" stroke-width="7"/>'),
    pie3d: () => svg('<ellipse cx="24" cy="26" rx="17" ry="8" fill="' + LT + '"/><rect x="7" y="20" width="34" height="6" fill="' + LT + '"/>' + '<ellipse cx="24" cy="20" rx="17" ry="8" fill="' + DK + '"/>' + P('24,20 24,12 36,14 41,20', MID)),
    area: () => svg(axes + P('8,34 8,24 17,14 26,22 35,12 42,8 42,34', LT) + P('8,34 8,30 17,24 26,28 35,20 42,16 42,34', DK)),
    'area-stacked': () => svg(axes + P('8,34 8,16 17,10 26,16 35,8 42,6 42,34', LT) + P('8,34 8,24 17,19 26,24 35,17 42,15 42,34', DK)),
    'area-pct': () => svg(P('8,4 42,4 42,34 8,34', LT) + P('8,34 8,20 17,16 26,22 35,14 42,12 42,34', DK) + axes),
    stock: () => svg(axes + [[12, 12, 24, 28], [23, 8, 20, 26], [34, 6, 18, 24]].map(([x, t, bo, hi], i) => '<path d="M' + x + ' ' + (t - 2) + 'V' + (hi + 4) + '" stroke="' + DK + '" stroke-width="1.5"/>' + R(x - 3, t + 4, 6, bo - t - 2, i === 1 ? '#fff' : DK) + (i === 1 ? '<rect x="' + (x - 3) + '" y="' + (t + 4) + '" width="6" height="' + (bo - t - 2) + '" fill="#fff" stroke="' + DK + '"/>' : '')).join('')),
    scatter: () => svg(axes + [[10, 28], [14, 18], [19, 24], [23, 12], [28, 20], [33, 10], [39, 16]].map(([x, y], i) => dot(x, y, i % 2 ? MID : DK, 2.1)).join('')),
    'scatter-sm-m': () => svg(axes + '<path d="M8 28C14 4 18 34 24 20S36 4 42 12" fill="none" stroke="' + DK + '" stroke-width="1.4"/><path d="M8 12C14 30 20 6 26 24S38 30 42 22" fill="none" stroke="' + MID + '" stroke-width="1.4"/>' + [[8, 28], [24, 20], [42, 12]].map(([x, y]) => dot(x, y, DK, 1.8)).join('') + [[8, 12], [26, 24], [42, 22]].map(([x, y]) => dot(x, y, MID, 1.8)).join('')),
    'scatter-sm': () => svg(axes + '<path d="M8 28C14 4 18 34 24 20S36 4 42 12" fill="none" stroke="' + DK + '" stroke-width="1.4"/><path d="M8 12C14 30 20 6 26 24S38 30 42 22" fill="none" stroke="' + MID + '" stroke-width="1.4"/>'),
    'scatter-l-m': () => svg(axes + PL('8,28 15,10 22,26 30,8 42,20', DK, 1.4) + PL('8,12 16,30 24,14 33,28 42,24', MID, 1.4) + [[8, 28], [15, 10], [22, 26], [30, 8], [42, 20]].map(([x, y]) => dot(x, y, DK, 1.8)).join('')),
    'scatter-l': () => svg(axes + PL('8,28 15,10 22,26 30,8 42,20', DK, 1.4) + PL('8,12 16,30 24,14 33,28 42,24', MID, 1.4)),
    scatter3d: () => svg('<path d="M8 32h28l5-6M8 32V6M36 32l5-6V4" fill="none" stroke="' + DK + '" stroke-width="1.3"/>' + [[14, 24], [20, 16], [26, 22], [31, 12], [22, 28], [36, 18]].map(([x, y], i) => dot(x, y, i % 2 ? MID : DK, 2.1)).join('')),
    'scatter3d-l': () => svg('<path d="M8 32h28l5-6M8 32V6M36 32l5-6V4" fill="none" stroke="' + DK + '" stroke-width="1.3"/>' + PL('14,24 20,16 26,22 31,12 36,18', DK, 1.3) + [[14, 24], [20, 16], [26, 22], [31, 12], [36, 18]].map(([x, y]) => dot(x, y, DK, 1.8)).join('')),
    surface: () => svg(P('6,28 20,32 42,22 28,16', LT) + P('6,28 6,20 20,24 20,32', MID) + P('20,32 20,24 42,14 42,22', DK) + P('6,20 20,24 42,14 28,8', LT, ' stroke="' + DK + '" stroke-width=".5"')),
    radar: () => svg('<polygon points="24,5 40,16 34,34 14,34 8,16" fill="none" stroke="' + MID + '"/><polygon points="24,12 33,18 30,28 18,28 14,19" fill="none" stroke="' + DK + '" stroke-width="1.5"/><path d="M24 5v29M40 16 14 34M8 16l26 18M24 20 8 16M24 20l16-4" stroke="' + LT + '" stroke-width=".8"/>'),
    'radar-m': () => svg('<polygon points="24,5 40,16 34,34 14,34 8,16" fill="none" stroke="' + MID + '"/><polygon points="24,12 33,18 30,28 18,28 14,19" fill="none" stroke="' + DK + '" stroke-width="1.5"/>' + [[24, 12], [33, 18], [30, 28], [18, 28], [14, 19]].map(([x, y]) => R(x - 1.8, y - 1.8, 3.6, 3.6, DK)).join('')),
    'radar-f': () => svg('<polygon points="24,5 40,16 34,34 14,34 8,16" fill="' + LT + '" stroke="' + MID + '"/><polygon points="24,12 33,18 30,28 18,28 14,19" fill="' + DK + '" fill-opacity=".8"/>'),
    combo: () => svg(axes + R(9, 24, 6, 10, LT) + R(18, 16, 6, 18, LT) + R(27, 20, 6, 14, LT) + R(36, 12, 6, 22, LT) + PL('12,20 21,12 30,22 39,8', DK, 1.8)),
    'combo-2': () => svg(axes + R(9, 24, 6, 10, LT) + R(18, 16, 6, 18, LT) + R(27, 20, 6, 14, LT) + R(36, 12, 6, 22, LT) + PL('12,20 21,12 30,22 39,8', DK, 1.8) + '<path d="M45 4v30" stroke="' + DK + '" stroke-dasharray="1.5 1.5"/>'),
    'combo-area': () => svg(axes + P('8,34 8,18 17,10 26,16 35,8 42,12 42,34', LT) + R(11, 24, 6, 10, DK) + R(20, 18, 6, 16, DK) + R(29, 22, 6, 12, DK) + R(38, 14, 5, 20, DK)),
    'combo-custom': () => svg(axes + R(9, 24, 6, 10, LT) + R(18, 16, 6, 18, LT) + R(27, 20, 6, 14, LT) + R(36, 12, 6, 22, LT) + PL('12,20 21,12 30,22 39,8', DK, 1.8) + '<g transform="translate(30 2)">' + P('0,0 8,0 8,8 0,8', 'none') + '<path d="M6 10l6-6 2 2-6 6-3 1z" fill="' + DK + '" transform="translate(4 8)"/></g>'),
    vega: () => svg(axes + R(10, 18, 6, 16, DK) + R(20, 10, 6, 24, MID) + R(30, 22, 6, 12, DK)),
  };
  MD.chartThumb = (id) => (THUMBS[id] ? THUMBS[id]() : THUMBS.col());

  // ------------------------------------------------------------------ the gallery (Insert › Chart)
  MD.chartGallery = (anchor) => {
    const panel = h('div.md-chart-gallery');
    for (const [name, items] of MD.chartGroups) {
      const grid = h('div.md-chart-grid');
      for (const t of items) {
        const b = h('button.md-chart-cell', { title: t.name, type: 'button', 'aria-label': t.name });
        b.innerHTML = MD.chartThumb(t.thumb);
        b.addEventListener('click', () => { MD.closeMenu(); MD.run('insert.chart', { id: t.id }); });
        grid.append(b);
      }
      panel.append(h('div.md-chart-group', name), grid);
    }
    MD.popup(anchor, panel, { cls: 'md-chart-pop' });
  };
  // the command keeps its name: insert.chart { id }; without an id the gallery opens
  const chartCmd = MD.commands.get('insert.chart');
  chartCmd.run = (a) => {
    if (!(a && a.id)) { MD.chartGallery(document.querySelector('[data-cmd="insert.chart"]') || { x: 200, y: 140 }); return; }
    const d = MD.charts.find((x) => x.id === a.id);
    if (d) E.insertBlock('```' + (d.lang || 'chart') + ' {tabs=table}\n' + d.code + '\n```');
  };

  // ------------------------------------------------------------------ SmartArt (Insert › SmartArt)
  MD.smartart = [
    { type: 'list', name: 'Vertical list', icon: 'sa-list', code: '- First\n- Second\n- Third' },
    { type: 'blocks', name: 'Blocks', icon: 'sa-smartart', code: '- Idea\n- Plan\n- Build\n- Launch\n- Learn\n- Grow' },
    { type: 'process', name: 'Process', icon: 'sa-process', code: '- Plan\n- Build\n- Test\n- Ship' },
    { type: 'steps', name: 'Steps (staircase)', icon: 'sa-smartart', code: '- Start\n- Grow\n- Scale\n- Lead' },
    { type: 'cycle', name: 'Cycle', icon: 'sa-cycle', code: '- Plan\n- Do\n- Check\n- Act' },
    { type: 'hierarchy', name: 'Hierarchy (organisation chart)', icon: 'sa-hierarchy', code: '- Director\n  - Manager A\n    - Team 1\n    - Team 2\n  - Manager B\n    - Team 3' },
    { type: 'pyramid', name: 'Pyramid', icon: 'sa-pyramid', code: '- Vision\n- Strategy\n- Tactics\n- Operations' },
    { type: 'funnel', name: 'Funnel', icon: 'sa-funnel', code: '- Visitors\n- Leads\n- Trials\n- Customers' },
    { type: 'matrix', name: 'Matrix (2×2)', icon: 'sa-matrix', code: '- Strengths\n- Weaknesses\n- Opportunities\n- Threats' },
    { type: 'venn', name: 'Venn diagram', icon: 'sa-venn', code: '- Design\n- Code\n- Data' },
    { type: 'relationship', name: 'Relationship (hub)', icon: 'sa-relationship', code: '- Product\n- Users\n- Team\n- Market\n- Money' },
  ];
  C('insert.smartart', { label: 'SmartArt', icon: 'sa-smartart', keywords: 'smart art graphic list process cycle hierarchy pyramid matrix venn funnel', run: (a) => {
    const d = MD.smartart.find((x) => x.type === ((a && a.type) || 'process'));
    E.insertBlock('```smartart {type=' + d.type + ' tabs=table}\n' + d.code + '\n```');
  } });
})();
