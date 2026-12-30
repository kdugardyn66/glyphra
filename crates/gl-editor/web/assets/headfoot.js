/* Header & Footer (0.3.3).
 *
 * The texts live in the front matter (header-left / -center / -right, footer-left / -center / -right):
 * Markdown with inline HTML (bold, fonts, colours, pictures) and the fields $title, $subtitle, $author,
 * $document date, $page, $pages, $sectionpage and $sectionpages. The server renders them into a hidden
 * block at the top of the page (.ml-hf-defs); this file
 *   - cuts the document into pages (whole blocks, never in the middle of a paragraph) and puts the header
 *     and the footer on every page: in the preview as bands between the pages, in the printed copy as
 *     real sheets,
 *   - gives the Header & Footer dialog (three columns each, text formatting, pictures, fields).
 * The pagination is shared by the preview and the print page (the print page gets this code as text). */
(function (ML, MD) {
  'use strict';
  const E = MD.editor;

  // ------------------------------------------------------------------ the pagination (also runs inside the print page)
  function makeCore() {
    const MMPX = 96 / 25.4;
    const SIDES = ['left', 'center', 'right'];
    const isBlock = (el) => !el.matches('.ml-hf-defs, style, script, .ml-hf-gap, .ml-hf-edge, .ml-hf-sheet, .ml-split-orig, [hidden]');
    const decode = (html) => { const d = document.createElement('div'); d.innerHTML = html; return d.textContent; };

    /** The settings and texts of the page (hidden block at its top): header and footer texts as HTML, the rest as it is written. */
    function defsOf(root) {
      const d = {};
      root.querySelectorAll(':scope > .ml-hf-defs > [data-hf]').forEach((e) => { d[e.dataset.hf] = e.innerHTML; });
      return d;
    }
    const raw = (defs, key) => (defs[key] == null ? '' : decode(defs[key]).trim());
    const goodColor = (c) => (/^[#\w(),.% -]{1,40}$/.test(c || '') ? c : '');

    // ---- number types (the same as Home › Numbering › Define new number format)
    const LAT = [...'abcdefghijklmnopqrstuvwxyz'];
    const TABLES = {
      la: LAT, ua: LAT.map((c) => c.toUpperCase()), grl: [...'αβγδεζηθικλμνξοπρστυφχψω'], gru: [...'ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ'],
      cyl: [...'абвгдежзиклмнопрстуфхцчшщэюя'], cyu: [...'АБВГДЕЖЗИКЛМНОПРСТУФХЦЧШЩЭЮЯ'],
      kal: Array.from({ length: 33 }, (_, i) => String.fromCodePoint(0x10d0 + i)), kau: Array.from({ length: 33 }, (_, i) => String.fromCodePoint(0x1c90 + i)),
    };
    function roman(n, up) {
      const t = [[1000, 'm'], [900, 'cm'], [500, 'd'], [400, 'cd'], [100, 'c'], [90, 'xc'], [50, 'l'], [40, 'xl'], [10, 'x'], [9, 'ix'], [5, 'v'], [4, 'iv'], [1, 'i']];
      let r = '', x = Math.max(1, n);
      for (const [v, sym] of t) while (x >= v) { r += sym; x -= v; }
      return up ? r.toUpperCase() : r;
    }
    function letters(n, tab) {
      let r = '', x = Math.max(1, n);
      while (x > 0) { r = tab[(x - 1) % tab.length] + r; x = Math.floor((x - 1) / tab.length); }
      return r;
    }
    const numText = (type, n) => (type === 'lr' ? roman(n, false) : type === 'ur' ? roman(n, true) : TABLES[type] ? letters(n, TABLES[type]) : String(n));
    const LEGACY = { decimal: 'dec', roman: 'lr', Roman: 'ur', alpha: 'la', Alpha: 'ua' };
    /** A page number in the format of its section (decimal, roman, Roman, alpha, Alpha). */
    const fmtNum = (n, f) => numText(LEGACY[f] || 'dec', n);
    /** "ur|Page <type>." : the number type and the text around the number. */
    function withFormat(spec, n) {
      const [type, tpl] = String(spec).split('|');
      const t = tpl == null || tpl === '' ? '{n}' : tpl;
      return t.replace('{n}', numText(type || 'dec', n)).replace('<type>', numText(type || 'dec', n));
    }

    /** What a page says about itself: the orientation and the colour of a page come from its own marker, else from its section, else from the document. */
    function propsOf(defs, name, setup, doc) {
      const s = setup || {};
      const orientation = s.orientation || raw(defs, name + '-orientation') || doc.orientation || 'portrait';
      const color = goodColor(s.color) || goodColor(raw(defs, name + '-pagecolor')) || goodColor(doc.color) || '';
      return { orientation: orientation === 'landscape' ? 'landscape' : 'portrait', color };
    }


    // ---- a block taller than the room left on a page is cut into parts (the original stays, hidden, and comes back with unsplit)
    const outerH = (el) => { const c = getComputedStyle(el); return el.offsetHeight + (parseFloat(c.marginTop) || 0) + (parseFloat(c.marginBottom) || 0); };
    const TEXTY = /^(P|UL|OL|PRE|BLOCKQUOTE|TABLE|H[1-6])$/;
    /** The pieces a block can be cut between: list items, table rows, lines of code, the children of a quote, the words of a paragraph. */
    function unitsOf(el) {
      const t = el.tagName;
      if (t === 'UL' || t === 'OL') return [...el.children];
      if (t === 'TABLE') { const tb = el.querySelector(':scope > tbody'); return [...(tb ? tb.children : el.querySelectorAll(':scope > tr'))]; }
      if (t === 'PRE') { const c = el.querySelector(':scope > code'); return c ? c.innerHTML.replace(/\n$/, '').split('\n') : null; }
      if (t === 'BLOCKQUOTE') return [...el.children];
      if (t === 'DIV') { const k = [...el.children]; return k.length > 1 && k.every((x) => TEXTY.test(x.tagName)) ? k : null; }
      if (t === 'P') return [...el.childNodes];
      return null;
    }
    const canSplit = (el) => { const u = unitsOf(el); return !!u && u.length > 0; };
    function shell(el, from) {
      const r = el.cloneNode(false);
      r.removeAttribute('id');
      r.classList.add('ml-split-part');
      let host = r;
      if (el.tagName === 'TABLE') {
        const th = el.querySelector(':scope > thead');
        if (th) r.append(th.cloneNode(true));
        const tb = el.querySelector(':scope > tbody');
        if (tb) { host = tb.cloneNode(false); r.append(host); }
      } else if (el.tagName === 'PRE') {
        host = el.querySelector(':scope > code').cloneNode(false);
        r.append(host);
      } else if (el.tagName === 'OL') r.setAttribute('start', String((parseInt(el.getAttribute('start') || '1', 10) || 1) + from));
      return { r, host };
    }
    const addUnit = (host, u) => { if (typeof u === 'string') host.insertAdjacentHTML('beforeend', u + '\n'); else host.append(u.cloneNode(true)); };
    /** Cuts `el` (in the page, visible) into a head of at most `room` px and a tail; both are put in the page, `el` is hidden. null when it cannot be cut. */
    function splitNode(el, room, root) {
      const units = unitsOf(el);
      if (!units || !units.length) return null;
      const { r: head, host } = shell(el, 0);
      el.before(head);
      const over = () => outerH(head) > room;
      let n = 0, rest = null;
      for (; n < units.length; n++) {
        const u = units[n];
        if (u.nodeType === 3) {
          const toks = u.textContent.match(/\S+\s*/g) || [];
          const t = document.createTextNode(u.textContent);
          host.append(t);
          if (!over()) continue;
          let lo = 0, hi = toks.length - 1;
          while (lo < hi) { const mid = Math.ceil((lo + hi) / 2); t.data = toks.slice(0, mid).join(''); if (over()) hi = mid - 1; else lo = mid; }
          if (lo === 0 && n > 0) { t.remove(); break; }
          if (lo === 0) lo = 1;
          if (lo >= toks.length) { t.data = u.textContent; n++; break; }
          t.data = toks.slice(0, lo).join('');
          rest = document.createTextNode(toks.slice(lo).join(''));
          n++;
          break;
        }
        addUnit(host, u);
        if (over()) { if (n === 0) { n = 1; } else host.lastChild.remove(); break; }
      }
      if (n >= units.length && !rest) { head.remove(); return null; }   // it fits after all
      const { r: tail, host: th } = shell(el, n);
      if (rest) th.append(rest);
      for (let i = n; i < units.length; i++) addUnit(th, units[i]);
      head.after(tail);
      head.style.marginBottom = '0';
      tail.style.marginTop = '0';
      el.classList.add('ml-split-orig');
      el.style.display = 'none';
      root._splits = (root._splits || []).concat([{ el, parts: [head, tail] }]);
      return { head, tail };
    }
    /** Puts the cut blocks back together. */
    function unsplit(root) {
      for (const sp of root._splits || []) {
        sp.el.classList.remove('ml-split-orig');
        sp.el.style.display = '';
        if (!sp.el.getAttribute('style')) sp.el.removeAttribute('style');
        sp.parts.forEach((x) => x.remove());
      }
      root._splits = [];
      // parts that a later cut made of an earlier part are gone with them
      root.querySelectorAll(':scope > .ml-split-part').forEach((x) => x.remove());
    }

    /** Pages: arrays of blocks. `cap(orientation)` is the height of a page's text in px. A page break (or a section break) ends
     *  the page, two in a row make an empty page. A section break starts a new section, whose first page can restart the numbering
     *  or change its format; a page marker (`.ml-page-setup`) says something about the page of the next block. */
    function paginate(root, cap, doc) {
      unsplit(root);
      const defs = defsOf(root);
      const blocks = [...root.children].filter(isBlock);
      const tops = blocks.map((b) => b.offsetTop);
      const isSection = (b) => b.classList.contains('ml-section-break');
      const isSetup = (b) => b.classList.contains('ml-page-setup');
      // a marker has no height: a page with nothing but markers is still empty
      const marker = (b) => (isSection(b) && !b.classList.contains('ml-page-break')) || isSetup(b);
      const real = (p) => p.some((b) => !marker(b));
      const pages = [[]], used = [0], setups = [{}], names = [''], idx = [0];
      const secData = [{ start: null, format: null, name: '' }];
      let sec = 0, pending = null;
      const startPage = () => { pages.push([]); used.push(0); setups.push({}); names.push(secData[sec].name); idx.push(sec); };
      const take = (k) => { if (pending) { Object.assign(setups[k], pending.set); pages[k].push(...pending.els); pending = null; } };
      blocks.forEach((b, i) => {
        if (isSection(b)) {
          sec++;
          secData[sec] = { start: b.dataset.start ? +b.dataset.start : null, format: b.dataset.format || null, name: b.dataset.name || '' };
          if (!real(pages[pages.length - 1])) { names[pages.length - 1] = secData[sec].name; idx[pages.length - 1] = sec; }
        }
        if (b.classList.contains('ml-page-break')) { startPage(); return; }
        if (marker(b)) {
          if (isSetup(b)) {
            pending = pending || { set: {}, els: [] };
            if (b.dataset.color) pending.set.color = b.dataset.color;
            if (b.dataset.orientation) pending.set.orientation = b.dataset.orientation;
            pending.els.push(b);
          } else pages[pages.length - 1].push(b);
          return;
        }
        let cur = b;
        let ext = i < blocks.length - 1 ? Math.max(0, tops[i + 1] - tops[i]) : b.offsetHeight;
        for (let guard = 0; guard < 400; guard++) {
          const k = pages.length - 1;
          if (!real(pages[k])) { names[k] = secData[sec].name; idx[k] = sec; }
          take(k);
          const hc = cap(propsOf(defs, names[k], setups[k], doc).orientation);
          const fresh = !real(pages[k]);
          if (used[k] + ext <= hc * 0.99) { pages[k].push(cur); used[k] += ext; break; }
          // does not fit: cut it where the page ends (a block can be longer than a page), or move it to the next page
          const room = hc - used[k];
          if (canSplit(cur) && (fresh || room >= hc * 0.12)) {
            const r = splitNode(cur, fresh ? hc : room, root);
            if (r) {
              r.head._orig = b;
              pages[k].push(r.head);
              used[k] += outerH(r.head);
              startPage();
              cur = r.tail;
              ext = outerH(r.tail);
              continue;
            }
          }
          if (!fresh) { startPage(); continue; }
          pages[k].push(cur);
          used[k] += ext;
          break;
        }
      });
      if (pending) take(pages.length - 1);
      while (pages.length > 1 && !real(pages[pages.length - 1]) && !pages[pages.length - 1].length) { pages.pop(); used.pop(); setups.pop(); names.pop(); idx.pop(); }
      const info = [];
      let num = 0, fmt = 'decimal', prevSec = -1;
      pages.forEach((p, k) => {
        const sd = secData[idx[k]] || {};
        if (idx[k] !== prevSec) {
          num = sd.start != null ? sd.start : num + 1;
          if (sd.format) fmt = sd.format;
          prevSec = idx[k];
        } else num++;
        const same = idx.map((x, j) => (x === idx[k] ? j : -1)).filter((j) => j >= 0);
        info.push({ n: { page: num, pages: pages.length, sectionpage: same.indexOf(k) + 1, sectionpages: same.length }, fmt, section: names[k], ...propsOf(defs, names[k], setups[k], doc) });
      });
      return { pages, info, used };
    }

    /** The texts of the header and the footer of a page of the named section: its own when the section has
     *  its own header and footer (`<name>-hf`), else those of the whole document. */
    function eff(defs, name) {
      if (!name || !defs[name + '-hf']) return defs;
      const o = {};
      for (const kind of ['header', 'footer']) for (const side of SIDES) o[kind + '-' + side] = defs[name + '-' + kind + '-' + side];
      return o;
    }
    /** The line under the header or above the footer of a page: from the section when it has its own header and footer, else from the document. */
    function lineOf(defs, kind, name) {
      const pre = name && defs[name + '-hf'] ? name + '-' : '';
      const style = raw(defs, pre + kind + '-line');
      if (!style || style === 'none') return null;
      const w = parseFloat(raw(defs, pre + kind + '-line-width')) || 1;
      return { style: style === 'dashed' || style === 'dotted' ? style : 'solid', width: Math.min(8, Math.max(0.25, w)), color: goodColor(raw(defs, pre + kind + '-line-color')) || '#000000' };
    }
    /** Whether the document has a header or a footer anywhere (the whole document or one of its sections). */
    const anyHf = (defs) => Object.keys(defs).some((k) => /(^|-)(header|footer)-(left|center|right)$/.test(k) && defs[k]);
    /** Whether the printed copy needs a sheet for every page: a header or footer, or a colour or an orientation of a section or a page. */
    const needsSheets = (root, defs) => anyHf(defs) || !!root.querySelector(':scope > .ml-page-setup') || Object.keys(defs).some((k) => /-(pagecolor|orientation)$/.test(k) && defs[k]);

    /** The text of a field for the page described by `info`. */
    function fieldText(name, info, defs, today) {
      if (name === 'today') return today;
      const n = info.n[name];
      if (n == null) return '';
      const pre = info.section && defs[info.section + '-hf'] ? info.section + '-' : '';   // a section with its own header and footer has its own formats
      const spec = raw(defs, pre + name + '-format');
      if (spec) return withFormat(spec, n);
      return name === 'page' || name === 'sectionpage' ? fmtNum(n, info.fmt) : String(n);
    }

    /** One band (header or footer) for page k: its three cells with the page fields filled in, and its line. */
    function band(kind, defs0, info, today) {
      const defs = eff(defs0, info.section);
      const el = document.createElement('div');
      el.className = 'ml-hf-band ml-hf-' + kind;
      for (const side of SIDES) {
        const c = document.createElement('div');
        c.className = 'ml-hf-cell ml-hf-' + side;
        c.innerHTML = defs[kind + '-' + side] || '';
        c.querySelectorAll('.ml-f').forEach((f) => { f.textContent = fieldText(f.dataset.f, info, defs0, today); });
        el.append(c);
      }
      const ln = lineOf(defs0, kind, info.section);
      if (ln) { el.style.setProperty(kind === 'header' ? 'border-bottom' : 'border-top', ln.width + 'pt ' + ln.style + ' ' + ln.color); }
      return el;
    }
    const has = (defs, kind) => SIDES.some((s) => defs[kind + '-' + s]);

    /** The printed copy: every page a sheet of its paper's size, with the header and the footer in its margins. */
    function applyPrint(root, cfg) {
      const defs = defsOf(root);
      if (!needsSheets(root, defs)) return;
      const { m, base } = cfg.geom;
      const dims = (o) => (o === 'landscape' ? [base[1], base[0]] : [base[0], base[1]]);
      const doc = cfg.doc;
      const [dw, dh] = dims(doc.orientation);
      root.style.width = (dw - 2 * m) + 'mm';
      root.style.padding = '0';
      root.style.position = 'relative';
      const { pages, info } = paginate(root, (o) => (dims(o)[1] - 2 * m) * MMPX, doc);
      const any = anyHf(defs);
      const sheets = pages.map((blocks, k) => {
        const [sw, sh] = dims(info[k].orientation);
        const sheet = document.createElement('div');
        sheet.className = 'ml-hf-sheet';
        sheet.style.cssText = 'width:' + sw + 'mm;height:' + (sh - 0.4) + 'mm;padding:' + m + 'mm;--hf-m:' + m + 'mm;page:' + (info[k].orientation === 'landscape' ? 'pg-land' : 'pg-port')
          + (info[k].color ? ';background:' + info[k].color + ';-webkit-print-color-adjust:exact;print-color-adjust:exact' : '');
        const real = blocks.filter((b) => !b.classList.contains('ml-section-break') && !b.classList.contains('ml-page-setup') && !b.classList.contains('ml-page-break'));
        const tall = real.length === 1 && real[0].offsetHeight > (dh - 2 * m) * MMPX;
        if (tall) sheet.style.cssText += ';height:auto;min-height:' + (sh - 0.4) + 'mm';
        if (any) { const b = band('header', defs, info[k], cfg.today); b.style.cssText += ';position:absolute;left:' + m + 'mm;right:' + m + 'mm;top:0;height:' + m + 'mm'; sheet.append(b); }
        sheet.append(...real);
        if (any) { const b = band('footer', defs, info[k], cfg.today); b.style.cssText += ';position:absolute;left:' + m + 'mm;right:' + m + 'mm;bottom:0;height:' + m + 'mm'; sheet.append(b); }
        return sheet;
      });
      // what is left in the page (forced breaks, empty pages) goes away
      [...root.children].filter((c) => !c.matches('.ml-hf-defs, style, script')).forEach((c) => c.remove());
      root.append(...sheets);
      root.style.width = '';
    }
    return { paginate, unsplit, band, has, anyHf, needsSheets, eff, lineOf, propsOf, defsOf, applyPrint, raw, MMPX };
  }
  const core = makeCore();

  // ------------------------------------------------------------------ page geometry
  /** Paper, orientation and margin of the document in millimetres. */
  function geom() {
    const fm = E.frontMatter ? E.frontMatter() : {};
    const [w, h] = MD.PAPERS[MD.paperOf(fm.paper)].mm;   // portrait
    const orientation = String(fm.orientation || '').toLowerCase() === 'landscape' ? 'landscape' : 'portrait';
    return { w, h, m: MD.MARGINS[MD.marginOf(fm.margins)].mm, base: [w, h], orientation, color: fm.pagecolor || '' };
  }
  const todayText = () => { try { return new Date().toLocaleDateString(undefined, { year: 'numeric', month: 'long', day: 'numeric' }); } catch (e) { return new Date().toISOString().slice(0, 10); } };

  // ------------------------------------------------------------------ the preview
  const hf = (ML.hf = { pages: null, blockPage: null });
  const SEP = 28; // the height of the space between two sheets in the preview
  const gone = (root) => { core.unsplit(root); root.querySelectorAll(':scope > .ml-hf-gap, :scope > .ml-hf-edge').forEach((e) => e.remove()); };

  hf.reset = () => { const r = document.getElementById('ml-content'); if (r) gone(r); };

  /** Shows the header and the footer on every page of the preview (the pages are an estimate: whole blocks). */
  hf.update = function () {
    try { hf.update0(); } finally { if (obs) obs.takeRecords(); }
  };
  /** The preview shows separate sheets (with a space between) in the page and booklet views; in the split and read
   *  views it is one continuous page with a dashed line where a page ends. */
  const sheets = () => ['page', 'booklet'].includes(MD.view && MD.view());
  hf.update0 = function () {
    const root = document.getElementById('ml-content');
    if (!root || MD.isDeck()) { dropBooklet(); if (root) core.unsplit(root); return; }
    gone(root);
    hf.pages = null;
    hf.blockPage = null;
    const booklet = MD.view() === 'booklet';
    const defs = core.defsOf(root);
    const any = core.anyHf(defs);
    const cs = getComputedStyle(root);
    const g = geom();
    const m = g.m;
    const land = g.orientation === 'landscape';
    const w = land ? g.h : g.w, h = land ? g.w : g.h;
    const k0 = root.offsetWidth / (w * core.MMPX);   // the preview page is that much wider (or narrower) than the paper
    const hcPage = (h - 2 * m) * core.MMPX * k0;
    const dimsMM = (o) => (o === 'landscape' ? [g.h, g.w] : [g.w, g.h]);
    const stacked = ['page', 'booklet'].includes(MD.view());
    // the split and read views are one continuous page: only what the whole document says counts
    const { pages, info, used } = core.paginate(root, stacked ? (o) => (dimsMM(o)[1] - 2 * m) * core.MMPX * k0 : () => hcPage, { orientation: g.orientation, color: g.color });
    const custom = info.some((i) => i.orientation !== g.orientation || (i.color || '') !== (g.color || ''));
    hf.pages = pages;
    hf.blockPage = new Map();
    pages.forEach((p, k) => p.forEach((b) => { hf.blockPage.set(b, k + 1); if (b._orig && !hf.blockPage.has(b._orig)) hf.blockPage.set(b._orig, k + 1); }));
    const today = todayText();
    const mp = m * core.MMPX * k0 + 'px';
    if (booklet || (MD.view() === 'page' && custom)) { buildBooklet(root, cs, pages, info, defs, any, today, k0, dimsMM, m * core.MMPX * k0, booklet); return; }
    dropBooklet();
    const desk = sheets() ? SEP : 0;
    const edge = (kind, k, pos) => { const b = core.band(kind, defs, info[k], today); b.classList.add('ml-hf-edge'); b.style.cssText += ';position:absolute;left:' + cs.paddingLeft + ';right:' + cs.paddingRight + ';' + pos + ':0;height:' + mp; return b; };
    root.style.position = 'relative';
    if (any) root.prepend(edge('header', 0, 'top'));
    if (any) root.append(edge('footer', pages.length - 1, 'bottom'));
    // the rest of the last page is filled, too (the footer sits at the bottom of the page)
    const rest = Math.max(0, hcPage - used[pages.length - 1]);
    if (rest > 1) { const fill = document.createElement('div'); fill.className = 'ml-hf-gap ml-hf-last'; fill.style.height = rest + 'px'; root.append(fill); }
    // between two pages: what is left of the page, the footer of the one, a line (or the desk), and the header of the next
    for (let k = 1; k < pages.length; k++) {
      const first = pages[k].find((b) => !b.classList.contains('ml-section-break') || b.classList.contains('ml-page-break')) || pages[k][0];
      if (!first) continue;
      const gap = document.createElement('div');
      gap.className = 'ml-hf-gap';
      gap.style.height = 2 * m * core.MMPX * k0 + Math.max(0, hcPage - used[k - 1]) + desk + 'px';
      if (any) { const b = core.band('footer', defs, info[k - 1], today); b.style.height = mp; gap.append(b); }
      else gap.append(Object.assign(document.createElement('div'), { style: 'height:' + mp }));
      gap.append(Object.assign(document.createElement('div'), desk
        ? { className: 'ml-hf-sep ml-hf-desk', style: 'height:' + desk + 'px;margin:0 -' + cs.paddingRight + ' 0 -' + cs.paddingLeft }
        : { className: 'ml-hf-sep' }));
      if (any) { const b = core.band('header', defs, info[k], today); b.style.height = mp; gap.append(b); }
      else gap.append(Object.assign(document.createElement('div'), { style: 'height:' + mp }));
      first.before(gap);
    }
  };

  // ------------------------------------------------------------------ the booklet: two pages next to each other, like a book
  let bk = { spread: 0, count: 0 };
  function dropBooklet() {
    const old = document.getElementById('ml-booklet');
    if (old) old.remove();
    document.querySelectorAll('.ml-bk-nav, .ml-bk-label').forEach((e) => e.remove());
    const root = document.getElementById('ml-content');
    if (root) root.classList.remove('ml-bk-source');
  }
  function buildBooklet(root, cs, pages, info, defs, any, today, k0, dimsMM, marginPx, book) {
    const existed = !!document.getElementById('ml-booklet');
    dropBooklet();
    root.classList.add('ml-bk-source');
    const px = (o) => dimsMM(o).map((v) => v * core.MMPX * k0);
    const pageW = Math.max(...pages.map((_, k) => px(info[k].orientation)[0]));
    const pageH = Math.max(...pages.map((_, k) => px(info[k].orientation)[1]));
    const host = document.createElement('div');
    host.id = 'ml-booklet';
    // the generated style of the document (fonts, colours) applies to the copies of the pages, too
    root.querySelectorAll(':scope > style').forEach((st) => host.append(st.cloneNode(true)));
    const pageEls = pages.map((blocks, k) => {
      const el = document.createElement('div');
      el.className = root.className.replace('ml-bk-source', '').trim() + ' ml-bk-page';
      const [pw, ph] = px(info[k].orientation);
      el.style.cssText = (root.getAttribute('style') || '') + ';position:relative;box-sizing:border-box;overflow:hidden;margin:0;width:' + pw + 'px;height:' + ph + 'px;padding:' + cs.padding
        + (info[k].color ? ';background:' + info[k].color + ';--canvas:' + info[k].color : '');
      for (const b of blocks) if (!b.classList.contains('ml-page-break') && !b.classList.contains('ml-section-break') && !b.classList.contains('ml-page-setup')) el.append(b.cloneNode(true));
      if (any) for (const kind of ['header', 'footer']) {
        const bd = core.band(kind, defs, info[k], today);
        bd.style.cssText += ';position:absolute;left:' + cs.paddingLeft + ';right:' + cs.paddingRight + ';' + (kind === 'header' ? 'top' : 'bottom') + ':0;height:' + marginPx + 'px';
        el.append(bd);
      }
      return el;
    });
    const spread = document.createElement('div');
    spread.className = 'ml-bk-spread' + (book ? '' : ' ml-pg-stack');
    const label = document.createElement('div');
    label.className = 'ml-bk-label';
    const prev = Object.assign(document.createElement('button'), { className: 'ml-bk-nav ml-bk-prev', title: 'Previous two pages (←)', innerHTML: MDIcons.icon('arrow-left', 22) });
    const next = Object.assign(document.createElement('button'), { className: 'ml-bk-nav ml-bk-next', title: 'Next two pages (→)', innerHTML: MDIcons.icon('arrow-right', 22) });
    const stage = document.createElement('div');
    stage.className = 'ml-bk-stage';
    stage.append(spread);
    host.append(stage);
    // the arrows and the label stay on the window, outside the scaled page area
    if (book) (document.getElementById('md-preview-pane') || document.body).append(prev, next, label);
    bk.count = pageEls.length;
    bk.spread = Math.min(bk.spread, Math.max(0, Math.ceil(pageEls.length / 2) - 1));
    const show = () => {
      if (!book) { spread.replaceChildren(...pageEls); stage.style.width = ''; stage.style.height = ''; return; }
      spread.replaceChildren(...pageEls.slice(bk.spread * 2, bk.spread * 2 + 2));
      prev.disabled = bk.spread === 0;
      next.disabled = (bk.spread + 1) * 2 >= pageEls.length;
      const a = bk.spread * 2 + 1, z = Math.min(pageEls.length, a + 1);
      label.textContent = (z > a ? 'Pages ' + a + '–' + z : 'Page ' + a) + ' of ' + pageEls.length;
      // the pages have their real size; the zoom of the window (and its scrollbars) does the rest
      const sc = 1;
      spread.style.transform = 'scale(' + sc + ')';
      stage.style.height = pageH * sc + 'px';
      stage.style.width = 2 * pageW * sc + 'px';
    };
    hf.bookletGo = (d) => { bk.spread = Math.max(0, Math.min(Math.ceil(pageEls.length / 2) - 1, bk.spread + d)); show(); };
    prev.addEventListener('click', () => hf.bookletGo(-1));
    next.addEventListener('click', () => hf.bookletGo(1));
    root.parentElement.append(host);
    show();
    const scroller = document.getElementById('ml-scroller');
    if (!existed && scroller) scroller.scrollTop = 0;
  }
  document.addEventListener('keydown', (e) => {
    if (MD.view && MD.view() !== 'booklet') return;
    if (!hf.bookletGo) return;
    const t = e.target;
    if (t && (t.matches('input, textarea, select, [contenteditable="true"]') || t.closest('.cm-editor'))) return;
    if (e.key === 'ArrowLeft' || e.key === 'PageUp') { hf.bookletGo && hf.bookletGo(-1); e.preventDefault(); }
    else if (e.key === 'ArrowRight' || e.key === 'PageDown') { hf.bookletGo && hf.bookletGo(1); e.preventDefault(); }
  });
  /** The page (1, 2, …) a rendered element is on, when the document has a header or footer; else null. */
  hf.pageOf = (el) => {
    if (!hf.blockPage) return null;
    for (const [b, k] of hf.blockPage) if (b === el || b.contains(el)) return k;
    return null;
  };
  /** The CSS rule for the paper of the printed copy; with a header or footer the margins are the sheets'. */
  hf.pageCss = (withSheets) => {
    const g = geom();
    const [w, h] = g.orientation === 'landscape' ? [g.h, g.w] : [g.w, g.h];
    // named pages: a sheet can be landscape in a portrait document, and the other way round
    const named = withSheets ? '@page pg-port{size:' + g.w + 'mm ' + g.h + 'mm;margin:0}@page pg-land{size:' + g.h + 'mm ' + g.w + 'mm;margin:0}' : '';
    return '@page{size:' + w + 'mm ' + h + 'mm;margin:' + (withSheets ? '0' : g.m + 'mm') + '}' + named;
  };
  /** The code and data that paginate the printed copy (null when the document has no header or footer). */
  hf.printParts = (clone) => {
    const defs = core.defsOf(clone);
    if (!core.needsSheets(clone, defs)) return null;
    const g = geom();
    const cfg = { geom: { m: g.m, base: g.base }, doc: { orientation: g.orientation, color: g.color }, today: todayText() };
    const src = '(' + makeCore.toString() + ')()';
    const run = 'window.__hfPaginate=1;(async()=>{try{await document.fonts.ready;await Promise.all([...document.images].map(i=>i.complete?0:new Promise(r=>{i.onload=i.onerror=r})));'
      + 'const core=' + src + ';core.applyPrint(document.querySelector("article"),' + JSON.stringify(cfg) + ')}catch(e){}window.__printReady=true})()';
    return '<script>' + run.replace(/<\//g, '<\\/') + '</script>';
  };

  // the preview follows the text, the zoom and the window
  let timer = null;
  const later = () => { clearTimeout(timer); timer = setTimeout(() => { try { hf.update(); ML.updatePages && ML.updatePages(); } catch (e) { MD.toast('header/footer: ' + e.message, 6000); } }, 300); };
  hf.later = later;
  const rootEl = document.getElementById('ml-content');
  let obs = null;
  if (rootEl) {
    obs = new MutationObserver((records) => {
      // the page numbers filled in by references.js do not count (our own changes are dropped in update())
      if (records.every((r) => r.target.closest && r.target.closest('.ml-hnum, [data-pageof]'))) return;
      later();
    });
    obs.observe(rootEl, { childList: true, subtree: true });
  }
  window.addEventListener('resize', later);
  if (rootEl && window.ResizeObserver) {
    let lastW = 0;
    new ResizeObserver(() => { if (Math.abs(rootEl.offsetWidth - lastW) > 1) { lastW = rootEl.offsetWidth; later(); } }).observe(rootEl);
  }

  // ------------------------------------------------------------------ the dialog
  const h = MD.h;
  const FIELDS = [['Title', '$title'], ['Subtitle', '$subtitle'], ['Author', '$author'], ['Document date', '$document date'], ['Page', '$page'], ['Pages (total)', '$pages'], ['Section page', '$sectionpage'], ['Section pages', '$sectionpages']];
  const esc = (t) => t.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;').replace(/'/g, '&#39;');
  const clean = (v) => String(v).replace(/["'<>;]/g, '').trim();
  const LB = '\u0001';

  /** What a cell shows in the editor: the stored HTML, pictures as little labels. */
  function toEditor(value) {
    const box = document.createElement('div');
    box.innerHTML = value || '';
    box.querySelectorAll('img').forEach((img) => {
      const src = img.getAttribute('src') || '';
      const chip = document.createElement('span');
      chip.className = 'md-hf-img';
      chip.contentEditable = 'false';
      chip.dataset.src = src;
      chip.textContent = '🖼 ' + decodeURIComponent(src.split('/').pop() || 'picture');
      img.replaceWith(chip);
    });
    return box.innerHTML;
  }
  /** The text of a cell as it is stored: Markdown/HTML on one line, no double quotes. */
  function fromEditor(cell) {
    const style = (n) => {
      const s = n.style || {};
      const parts = [];
      if (s.fontFamily) parts.push('font-family:' + clean(s.fontFamily));
      if (s.fontSize) parts.push('font-size:' + clean(s.fontSize));
      if (s.color) parts.push('color:' + clean(s.color));
      if (s.backgroundColor) parts.push('background-color:' + clean(s.backgroundColor));
      if (s.fontWeight && (s.fontWeight === 'bold' || +s.fontWeight >= 600)) parts.push('font-weight:bold');
      if (s.fontStyle === 'italic') parts.push('font-style:italic');
      const dec = s.textDecorationLine || s.textDecoration || '';
      if (/underline/.test(dec)) parts.push('text-decoration:underline');
      return parts.join(';');
    };
    const ser = (n) => {
      if (n.nodeType === 3) return esc(n.nodeValue.replace(/\u00a0/g, ' '));
      if (n.nodeType !== 1) return '';
      const tag = n.tagName.toLowerCase();
      if (tag === 'br') return LB;
      if (tag === 'div' || tag === 'p') return LB + [...n.childNodes].map(ser).join('');
      if (n.classList.contains('md-hf-img')) return "<img src='" + clean(n.dataset.src) + "' alt=''>";
      const inner = [...n.childNodes].map(ser).join('');
      if (tag === 'b' || tag === 'strong') return '<b>' + inner + '</b>';
      if (tag === 'i' || tag === 'em') return '<i>' + inner + '</i>';
      if (tag === 'u') return '<u>' + inner + '</u>';
      if (tag === 'sub' || tag === 'sup') return '<' + tag + '>' + inner + '</' + tag + '>';
      const st = style(n);
      return st ? "<span style='" + st + "'>" + inner + '</span>' : inner;
    };
    // a line break is <br> on the one line of the front matter; no break at the start or the end of the text
    return [...cell.childNodes].map(ser).join('').replace(/\s+/g, ' ').replace(new RegExp('\\s*' + LB + '\\s*', 'g'), '<br>').replace(/^(<br>)+|(<br>)+$/g, '').trim();
  }

  /** `start`: the tab to open on ('' = the whole document, or the id of a section). */
  async function dialog(start) {
    const fm = E.frontMatter();
    const cells = {};
    let saved = null;   // the selection last seen in a cell
    const mk = (key, side) => {
      const c = h('div.md-hf-edit.md-hf-' + side, { contenteditable: 'true', spellcheck: 'false', dataset: { key } });
      c.innerHTML = toEditor(fm[key]);
      cells[key] = c;
      return c;
    };
    document.addEventListener('selectionchange', () => {
      const s = getSelection();
      if (s.rangeCount && Object.values(cells).some((c) => c.contains(s.anchorNode))) saved = s.getRangeAt(0).cloneRange();
    });
    const active = () => (saved && Object.values(cells).find((c) => c.isContentEditable && c.contains(saved.startContainer))) || null;
    const run = (fn) => {
      const cell = active();
      if (!cell) { MD.toast('Click in a cell first'); return; }
      cell.focus();
      const s = getSelection();
      s.removeAllRanges();
      s.addRange(saved);
      try { document.execCommand('styleWithCSS', false, true); } catch (e) { /* ignore */ }
      fn(cell);
      saved = s.rangeCount ? s.getRangeAt(0).cloneRange() : saved;
    };
    const btn = (label, title, fn, cls) => {
      const b = h('button.md-hf-btn' + (cls || ''), { type: 'button', title }, label);
      b.addEventListener('mousedown', (e) => e.preventDefault());
      b.addEventListener('click', fn);
      return b;
    };
    const fonts = (await MD.fonts()).map((f) => f.family);
    const family = h('select.md-input.md-hf-sel', { title: 'Font' }, h('option', { value: '' }, 'Theme font'), ...fonts.map((f) => h('option', { value: f }, f)));
    family.addEventListener('change', () => { const v = family.value; run(() => v && document.execCommand('fontName', false, v)); family.value = ''; });
    const size = h('select.md-input.md-hf-sel.md-hf-size', { title: 'Size' }, h('option', { value: '' }, 'Size'), ...MD.fontSizes.map((n) => h('option', { value: n + 'pt' }, String(n))));
    size.addEventListener('change', () => {
      const v = size.value;
      if (v) run((cell) => {
        document.execCommand('fontSize', false, '7');
        cell.querySelectorAll('font[size="7"], span[style*="xxx-large"]').forEach((n) => { n.removeAttribute('size'); n.style.fontSize = v; });
      });
      size.value = '';
    });
    const color = h('input.md-hf-color', { type: 'color', value: '#000000', title: 'Text color' });
    color.addEventListener('input', () => run(() => document.execCommand('foreColor', false, color.value)));
    const field = h('select.md-input.md-hf-sel', { title: 'Insert a field' }, h('option', { value: '' }, 'Field…'), ...FIELDS.map(([n, v]) => h('option', { value: v }, n + '  ' + v)));
    field.addEventListener('change', () => { const v = field.value; run(() => v && document.execCommand('insertText', false, v)); field.value = ''; });
    const picture = btn('🖼', 'Insert a picture', async () => {
      if (!active()) { MD.toast('Click in a cell first'); return; }
      const keep = saved;
      const p = await MD.pickFile({ title: 'Insert a picture', filter: 'image', extensions: MD.imageTypes });
      if (!p) return;
      const rel = await MD.relativeAsset(p, true);
      saved = keep;
      run(() => document.execCommand('insertHTML', false, '<span class="md-hf-img" contenteditable="false" data-src="' + esc(rel) + '">🖼 ' + esc(decodeURIComponent(rel.split('/').pop())) + '</span>&nbsp;'));
    });
    // from the left: bold, italic, underline, font, size, colour; from the right: fields (the last one), picture
    const bar = h('div.md-hf-bar',
      btn('B', 'Bold', () => run(() => document.execCommand('bold')), '.md-hf-b'), btn('I', 'Italic', () => run(() => document.execCommand('italic')), '.md-hf-i'), btn('U', 'Underline', () => run(() => document.execCommand('underline')), '.md-hf-u'),
      family, size, color, h('span.md-hf-push'), picture, field);
    const TABS = [['', 'Document'], ...MD.SECTIONS];
    const own = {};
    const lines = {};   // the line controls of a header or a footer, by front matter prefix
    const reg = {};     // every control of a tab that a section can take over from the document: reg[prefix][name]
    const sel = (opts, cur) => { const e = h('select.md-input.md-hf-sel', ...opts.map(([v, l]) => h('option', { value: v }, l))); e.value = cur || opts[0][0]; return e; };
    const lineControls = (prefix, kind) => {
      const key = prefix + kind + '-line';
      const style = sel([['none', 'No line'], ['full', 'Full'], ['dashed', 'Dashed'], ['dotted', 'Dotted']], ({ solid: 'full' })[fm[key]] || fm[key] || 'none');
      const width = h('input.md-input.md-hf-num', { type: 'number', min: '0.25', max: '8', step: '0.25', value: fm[key + '-width'] || '1', title: 'Line thickness (pt)' });
      const col = h('input.md-hf-color', { type: 'color', value: /^#[0-9a-f]{6}$/i.test(fm[key + '-color'] || '') ? fm[key + '-color'] : '#000000', title: 'Line color' });
      lines[key] = { style, width, col };
      Object.assign(reg[prefix] = reg[prefix] || {}, { [kind + '-style']: style, [kind + '-width']: width, [kind + '-col']: col });
      return h('div.md-hf-line', h('label', kind === 'header' ? 'Line under header' : 'Line above footer'), style, h('label', 'Thickness'), width, h('label', 'Color'), col);
    };
    const section = (title, prefix, kind) => h('div.md-hf-section', h('div.md-hf-title', title),
      h('div.md-hf-row', ...['left', 'center', 'right'].map((sd) => mk(prefix + kind + '-' + sd, sd))), lineControls(prefix, kind));
    // the formats of the page fields and of the date (of the document, and of each section with its own header and footer)
    const fmts = {};
    const dateList = MD.api('/api/datetime').then((r) => r.formats || []).catch(() => []);
    const formatBlock = (prefix) => {
      reg[prefix] = reg[prefix] || {};
      const rows = [['page', 'Page'], ['pages', 'Pages (total)'], ['sectionpage', 'Section page'], ['sectionpages', 'Section pages']].map(([k, label]) => {
        const [type, tpl] = String(fm[prefix + k + '-format'] || 'dec|{n}').split('|');
        const f = MD.numberFields({ num: type || 'dec', format: (tpl || '{n}').replace('{n}', '<type>') });
        fmts[prefix + k] = f;
        reg[prefix][k + '-num'] = f.num;
        reg[prefix][k + '-fmt'] = f.format;
        f.format.title = 'Text before and after the first number, e.g. Page 1 of';
        return h('div.md-hf-fmt', h('div.md-hf-fmt-name', label), f.num, f.format);
      });
      const dateSel = h('select.md-input.md-hf-sel.md-hf-date', h('option', { value: '' }, 'Today, in the format of Settings › Region'));
      fmts[prefix + 'date'] = dateSel;
      reg[prefix].date = dateSel;
      dateList.then((list) => { list.forEach((t, i) => dateSel.append(h('option', { value: String(i) }, t))); dateSel.value = fm[prefix + 'date-format'] != null ? String(fm[prefix + 'date-format']) : ''; syncAll(); });
      return h('div.md-hf-formats', h('div.md-hf-title', 'Field formats'), ...rows, h('div.md-hf-fmt', h('div.md-hf-fmt-name', 'Document date'), dateSel), h('div.md-hint', 'Number type and the text around the number (for example Page 1). The date format is used when the document has no date of its own.'));
    };
    // A section without its own header and footer shows (and cannot change) those of the document.
    const stash = {}, touched = {};
    const cellsOf = (id) => Object.entries(cells).filter(([k]) => k.startsWith(id + '-'));
    function sync(id) {
      const isOwn = own[id].checked;
      const mine = reg[id + '-'] || {};
      for (const [k, c] of cellsOf(id)) {
        const docCell = cells[k.slice(id.length + 1)];
        if (!isOwn) {
          if (!c.classList.contains('md-hf-ro')) stash[k] = c.innerHTML;
          c.innerHTML = docCell.innerHTML;
        } else if (c.classList.contains('md-hf-ro')) c.innerHTML = touched[id] ? stash[k] || '' : docCell.innerHTML;
        c.classList.toggle('md-hf-ro', !isOwn);
        c.contentEditable = isOwn ? 'true' : 'false';
      }
      for (const [name, el] of Object.entries(mine)) {
        const docEl = reg[''][name];
        const sk = id + ':' + name;
        if (!isOwn) {
          if (!el.disabled) stash[sk] = el.value;
          el.value = docEl.value;
        } else if (el.disabled) el.value = touched[id] ? stash[sk] : docEl.value;
        el.disabled = !isOwn;
      }
      if (isOwn) touched[id] = true;
    }
    const syncAll = () => MD.SECTIONS.forEach(([id]) => own[id] && sync(id));
    const panels = TABS.map(([id, label]) => {
      const prefix = id ? id + '-' : '';
      const extra = [];
      if (id) {
        const on = h('input', { type: 'checkbox', checked: fm[id + '-hf'] === 'true' || fm[id + '-hf'] === true });
        own[id] = on;
        touched[id] = on.checked;
        on.addEventListener('change', () => sync(id));
        extra.push(h('label.md-hf-own', on, ' This section has its own header and footer (empty = none). Without it the header and footer of the document are used.'));
      } else extra.push(h('div.md-hint', 'The header and footer of every page, unless a section has its own (see the other tabs).'));
      const panel = h('div.md-hf-panel', { dataset: { tab: id } }, ...extra, section('Header', prefix, 'header'), section('Footer', prefix, 'footer'),
        h('div.md-hint', 'Left, centre and right column. Press Enter for a new line.'), formatBlock(prefix));
      return panel;
    });
    const tabBtns = TABS.map(([id, label], i) => {
      const b = h('button.md-hf-tab' + (i === 0 ? '.on' : ''), { type: 'button' }, label);
      b.addEventListener('mousedown', (e) => e.preventDefault());
      b.addEventListener('click', () => { syncAll(); tabBtns.forEach((x, j) => x.classList.toggle('on', x === b)); panels.forEach((p, j) => { p.hidden = TABS[j][0] !== id; }); });
      return b;
    });
    syncAll();
    const first = Math.max(0, TABS.findIndex(([id]) => id === (start || '')));
    panels.forEach((p, i) => { p.hidden = i !== first; });
    tabBtns.forEach((b, i) => b.classList.toggle('on', i === first));
    const body = h('div.md-hf-dialog', bar, h('div.md-hf-tabs', ...tabBtns), ...panels,
      h('p.md-hint', 'Fields: $title, $subtitle, $author, $document date, $page, $pages, $sectionpage, $sectionpages. The text starts in the theme font; change the font, size and colour of any part. The header and footer are shown on every page; the page borders in the preview are an estimate, the printed pages are exact.'));
    const v = await MD.dialog({
      title: 'Header & Footer', width: 860, body,
      buttons: [{ label: 'Cancel', value: null }, { label: 'Remove all', value: () => 'remove' }, { label: 'OK', primary: true, value: () => 'ok' }],
    });
    if (!v) return;
    const upd = {};
    const inherits = (key) => { const sec = MD.SECTIONS.find(([id]) => key.startsWith(id + '-')); return !!sec && !own[sec[0]].checked; };
    for (const [key, c] of Object.entries(cells)) upd[key] = v === 'remove' || inherits(key) ? null : fromEditor(c) || null;
    for (const [id, on] of Object.entries(own)) upd[id + '-hf'] = v !== 'remove' && on.checked ? 'true' : null;
    for (const [key, c] of Object.entries(lines)) {
      const none = v === 'remove' || inherits(key) || c.style.value === 'none';
      upd[key] = none ? null : c.style.value === 'full' ? 'solid' : c.style.value;
      upd[key + '-width'] = none || +c.width.value === 1 ? null : String(Math.min(8, Math.max(0.25, +c.width.value || 1)));
      upd[key + '-color'] = none || c.col.value.toLowerCase() === '#000000' ? null : c.col.value;
    }
    for (const [k, f] of Object.entries(fmts)) {
      const off = v === 'remove' || inherits(k);
      if (k.endsWith('date')) { upd[k + '-format'] = off || f.value === '' ? null : f.value; continue; }
      const tpl = f.template().replace('<type>', '{n}');
      upd[k + '-format'] = off || (f.num.value === 'dec' && tpl === '{n}') ? null : f.num.value + '|' + tpl;
    }
    E.setFrontMatter(upd);
    later();
  }
  MD.headerFooterDialog = dialog;

  // ------------------------------------------------------------------ Page color and Orientation: a popup with the tabs of Header & Footer
  const HEX = /^#[0-9a-f]{6}$/i;
  const isLand = (v) => String(v || '').toLowerCase() === 'landscape';
  /** A page as an icon: portrait or landscape, in the colour of the page. */
  const pageIcon = (land, color) => {
    const e = MD.h('div.md-pg-icon' + (land ? '.land' : ''));
    e.style.background = color && color !== 'none' ? color : '';
    return e;
  };
  /** The shell of both popups: tabs (Document and the six sections), a "Same as document" box on the section tabs.
   *  `make(id, same, redraw)` returns the body of a tab. Resolves with 'ok', 'remove' or null. */
  async function setupDialog(title, start, make) {
    const { h } = MD;
    const TABS = [['', 'Document'], ...MD.SECTIONS];
    const redraws = [];
    const redrawAll = () => redraws.forEach((f) => f());
    const same = {};
    const panels = TABS.map(([id]) => {
      const holder = h('div.md-pg-body');
      const draw = () => holder.replaceChildren(make(id, id ? same[id].checked : false, redrawAll));
      redraws.push(draw);
      const head = [];
      if (id) {
        same[id] = h('input', { type: 'checkbox' });
        same[id].addEventListener('change', () => { make.toggled(id, same[id].checked); redrawAll(); });
        head.push(h('label.md-hf-own', same[id], ' Same as document'));
      }
      return { id, el: h('div.md-hf-panel', { dataset: { tab: id } }, ...head, holder), draw };
    });
    make.init(same);
    redrawAll();
    const first = Math.max(0, TABS.findIndex(([id]) => id === (start || '')));
    const tabBtns = TABS.map(([id, label], i) => {
      const b = h('button.md-hf-tab' + (i === first ? '.on' : ''), { type: 'button' }, label);
      b.addEventListener('click', () => { tabBtns.forEach((x) => x.classList.toggle('on', x === b)); panels.forEach((p, j) => { p.el.hidden = j !== i; }); });
      return b;
    });
    panels.forEach((p, i) => { p.el.hidden = i !== first; });
    return MD.dialog({
      title, width: 700, body: h('div.md-hf-dialog', h('div.md-hf-tabs', ...tabBtns), ...panels.map((p) => p.el)),
      buttons: [{ label: 'Cancel', value: null }, { label: 'Remove all', value: () => 'remove' }, { label: 'OK', primary: true, value: () => 'ok' }],
    });
  }

  /** Page color: a big page in the colour of the tab, and the Color button (the dropdown of the ribbon). */
  MD.pageColorDialog = async function (start) {
    const { h } = MD;
    const fm = E.frontMatter();
    const st = {};   // st[id] = { color: '' (none) | css colour }
    for (const id of ['', ...MD.SECTIONS.map(([x]) => x)]) {
      const raw = fm[(id ? id + '-' : '') + 'pagecolor'];
      st[id] = { color: !raw || raw === 'none' ? '' : raw, own: !!raw };
    }
    const land = (id) => isLand(fm[id ? id + '-orientation' : 'orientation'] || fm.orientation);
    const make = (id, same, redraw) => {
      const shown = same ? st[''].color : st[id].color;
      const btn = h('button.md-btn.md-pg-color', { type: 'button', disabled: same }, MD.icon('palette', 18), ' Color');
      btn.addEventListener('click', () => MD.pageColorDropdown(btn, (c) => { st[id].color = c === 'none' ? '' : c; redraw(); }));
      return h('div.md-pg-row', pageIcon(land(id), shown), h('div.md-pg-side', btn, h('div.md-hint', shown ? shown : 'No color')));
    };
    let boxes = null;
    make.init = (same) => { boxes = same; for (const [id] of MD.SECTIONS) same[id].checked = !st[id].own; };
    make.toggled = (id, on) => { if (!on && !st[id].own) { st[id].color = st[''].color; st[id].own = true; } };
    const v = await setupDialog('Page color', start, make);
    if (!v) return;
    const upd = {};
    upd.pagecolor = v === 'remove' || !st[''].color ? null : st[''].color;
    for (const [id] of MD.SECTIONS) upd[id + '-pagecolor'] = v === 'remove' || boxes[id].checked ? null : st[id].color || 'none';
    E.setFrontMatter(upd);
    later();
  };

  /** Orientation: a portrait and a landscape page; the chosen one has a frame. */
  MD.orientationDialog = async function (start) {
    const { h } = MD;
    const fm = E.frontMatter();
    const st = {};
    for (const id of ['', ...MD.SECTIONS.map(([x]) => x)]) {
      const raw = fm[(id ? id + '-' : '') + 'orientation'];
      st[id] = { land: id ? (raw ? isLand(raw) : isLand(fm.orientation)) : isLand(raw), own: !!raw };
    }
    const colorOf = (id) => { const c = fm[(id ? id + '-' : '') + 'pagecolor'] || fm.pagecolor; return c && c !== 'none' ? c : ''; };
    const make = (id, same, redraw) => {
      const land = same ? st[''].land : st[id].land;
      const opt = (isL, label) => {
        const b = h('button.md-pg-opt' + (land === isL ? '.on' : ''), { type: 'button', disabled: same }, pageIcon(isL, colorOf(id)), h('span', label));
        b.addEventListener('click', () => { st[id].land = isL; redraw(); });
        return b;
      };
      return h('div.md-pg-row', opt(false, 'Portrait'), opt(true, 'Landscape'));
    };
    let boxes = null;
    make.init = (same) => { boxes = same; for (const [id] of MD.SECTIONS) same[id].checked = !st[id].own; };
    make.toggled = (id, on) => { if (!on && !st[id].own) { st[id].land = st[''].land; st[id].own = true; } };
    const v = await setupDialog('Orientation', start, make);
    if (!v) return;
    const upd = {};
    upd.orientation = v === 'remove' || !st[''].land ? null : 'landscape';
    for (const [id] of MD.SECTIONS) upd[id + '-orientation'] = v === 'remove' || boxes[id].checked ? null : st[id].land ? 'landscape' : 'portrait';
    E.setFrontMatter(upd);
    later();
  };

})(window.ML, window.MD);
