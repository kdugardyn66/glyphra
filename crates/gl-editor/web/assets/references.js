/* Glyphra — the References ribbon: table of contents, captions and table of figures, cross-references,
 * table of authorities, footnotes and endnotes, citations and the bibliography.
 * The text conventions are described in crates/gl-editor/src/markdown_refs.rs. */
(function () {
  'use strict';
  const MD = window.MD;
  const ML = window.ML;
  const E = MD.editor;
  const { h } = MD;
  const C = (id, spec) => { spec.id = id; MD.commands.set(id, spec); return spec; };
  const ed = { editing: true };
  const menus = (MD.refMenus = {});
  MD.panes = MD.panes || {};

  // ------------------------------------------------------------------ the text of the document
  /** Lines with their number (1-based) and whether they are inside a fenced code block. */
  function scan(text) {
    const out = [];
    let fence = null;
    text.split('\n').forEach((l, i) => {
      const m = /^\s{0,3}(`{3,}|~{3,})/.exec(l);
      if (fence) { out.push({ n: i + 1, text: l, code: true }); if (m && m[1][0] === fence.ch && m[1].length >= fence.len) fence = null; return; }
      if (m) { fence = { ch: m[1][0], len: m[1].length }; out.push({ n: i + 1, text: l, code: true }); return; }
      out.push({ n: i + 1, text: l, code: false });
    });
    return out;
  }
  const docState = () => E.view.state.doc;
  const lineRange = (n) => { const l = docState().line(n); return { from: l.from, to: l.to, text: l.text }; };
  const dispatch = (changes, sel) => { E.view.dispatch({ changes, selection: sel, userEvent: 'input', scrollIntoView: true }); E.focus(); };

  // ------------------------------------------------------------------ marker lines ([TOC], [TOF …], [TOA], [BIBLIOGRAPHY])
  const markerRe = (kind) => new RegExp('^\\s*\\[' + kind + '(\\s[^\\]]*)?\\]\\s*$', 'i');
  function findMarker(kind) {
    const re = markerRe(kind);
    return scan(E.get()).find((l) => !l.code && re.test(l.text)) || null;
  }
  const HEADINGS = /^#{1,6}\s+(Contents|Table of Contents|Table of Figures|Table of Authorities|Bibliography|References|Reference list)\s*$/i;
  /** Puts the marker where the cursor is; an existing marker of the kind is changed in place. */
  function placeMarker(kind, marker, heading) {
    const m = findMarker(kind);
    if (m) { const r = lineRange(m.n); dispatch({ from: r.from, to: r.to, insert: marker }); return; }
    ensureBody();
    E.insertBlock((heading ? '## ' + heading + '\n\n' : '') + marker);
  }
  function removeMarker(kind) {
    const m = findMarker(kind);
    if (!m) { MD.toast('There is nothing to delete: the document has no such table.'); return; }
    const d = docState();
    let first = m.n;
    // the heading above it (written by Insert) goes too
    if (first >= 3 && d.line(first - 1).text.trim() === '' && HEADINGS.test(d.line(first - 2).text)) first -= 2;
    const from = d.line(first).from;
    const to = m.n < d.lines ? d.line(m.n + 1).from : d.line(m.n).to;
    dispatch({ from: m.n >= d.lines && from > 0 ? from - 1 : from, to, insert: '' });
  }

  // ------------------------------------------------------------------ Table of contents
  const TOC_SAMPLE = [['Heading 1', '2', 0], ['Heading 2', '5', 1], ['Heading 3', '15', 2]];
  menus.toc = (anchor) => {
    const pages = h('button.md-toc-sample', { title: 'With page numbers' }, ...TOC_SAMPLE.map(([t, p, l]) => h('div.md-toc-row', { style: { paddingLeft: l * 2 + 'ch' } }, h('span', t), h('i.md-toc-lead'), h('span', p))));
    const links = h('button.md-toc-sample.links', { title: 'Links only' }, ...TOC_SAMPLE.map(([t, , l]) => h('div.md-toc-row', { style: { paddingLeft: l * 2 + 'ch' } }, h('u', t))));
    const remove = h('button.md-menu-item', h('span.md-menu-label', 'Remove table of contents'));
    pages.addEventListener('click', () => { MD.closeMenu(); MD.run('ref.toc', { pages: true }); });
    links.addEventListener('click', () => { MD.closeMenu(); MD.run('ref.toc', { pages: false }); });
    remove.addEventListener('click', () => { MD.closeMenu(); MD.run('ref.tocDelete'); });
    MD.popup(anchor, h('div.md-toc-menu-panel', pages, links, remove), { cls: 'md-toc-menu' });
    return null;
  };
  C('ref.toc', { ...ed, label: 'Table of contents', icon: 'toc', keywords: 'contents index headings', run: (a) => placeMarker('TOC', a && a.pages ? '[TOC pages]' : '[TOC]', 'Contents') });
  C('ref.tocDelete', { ...ed, label: 'Delete table of contents', icon: 'toc-delete', run: () => removeMarker('TOC') });
  /** The heading level of the lines under the selection: 0 removes the heading. */
  function setLevel(level) {
    const st = E.view.state, d = st.doc;
    const a = d.lineAt(st.selection.main.from).number, z = d.lineAt(st.selection.main.to).number;
    const changes = [];
    for (let n = a; n <= z; n++) {
      const l = d.line(n);
      if (!l.text.trim()) continue;
      const m = /^(\s{0,3})(#{1,6}\s+|#{1,6}$)?/.exec(l.text);
      changes.push({ from: l.from + m[1].length, to: l.from + m[1].length + (m[2] || '').length, insert: level ? '#'.repeat(level) + ' ' : '' });
    }
    if (changes.length) dispatch(changes);
  }
  C('ref.tocText', { ...ed, label: 'Add text', icon: 'toc-text', keywords: 'heading level contents', run: (a) => setLevel(a && a.level ? a.level : 0) });
  C('ref.tocUpdate', { ...ed, label: 'Update table', icon: 'toc-update', keywords: 'refresh contents page numbers', run: async (a) => {
    if (!a || a.mode !== 'pages') document.getElementById('ml-btn-refresh') && document.getElementById('ml-btn-refresh').click();
    setTimeout(() => ML.updatePages && ML.updatePages(), 400);
  } });
  menus.addText = () => [{ label: 'Do not show in table of contents', icon: 'x', cmd: 'ref.tocText', args: { level: 0 } }, { sep: true }, ...[1, 2, 3, 4, 5, 6].map((n) => ({ label: 'Level ' + n, icon: 'toc-text', cmd: 'ref.tocText', args: { level: n } }))];
  menus.updateToc = () => [{ label: 'Update entire table', icon: 'toc-update', cmd: 'ref.tocUpdate', args: { mode: 'all' } }, { label: 'Update page numbers only', icon: 'toc-update', cmd: 'ref.tocUpdate', args: { mode: 'pages' } }];

  // ------------------------------------------------------------------ captions and the table of figures
  const LABELS = ['Figure', 'Table', 'Equation', 'Listing', 'Chart'];
  const PREFIX = { Figure: 'fig', Table: 'tab', Equation: 'eq', Listing: 'lst', Chart: 'cht' };
  const CAP_RE = /^(Figure|Table|Equation|Listing|Chart):\s*(.*?)\s*(?:\{#([\w:.-]+)\})?\s*$/;
  /** The captions of the document: label, number, text, id (explicit or what the preview gives) and line. */
  function captions() {
    const counts = {};
    const out = [];
    for (const l of scan(E.get())) {
      if (l.code) continue;
      const m = CAP_RE.exec(l.text);
      if (!m || (!m[2] && !m[3])) continue;
      const n = (counts[m[1]] = (counts[m[1]] || 0) + 1);
      out.push({ label: m[1], n, text: m[2], id: m[3] || null, auto: 'cap-' + m[1].toLowerCase() + '-' + n, line: l.n });
    }
    return out;
  }
  const slug = (t) => String(t).toLowerCase().normalize('NFKD').replace(/[\u0300-\u036f]/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '').slice(0, 24) || 'x';
  /** The block (paragraph, table, picture) the cursor is in: first and last line numbers. */
  function blockAt() {
    const d = docState();
    let a = d.lineAt(E.view.state.selection.main.head).number;
    // on an empty line: the block above it (the picture or table the caption is for)
    while (a > 1 && !d.line(a).text.trim()) a--;
    let z = a;
    if (!d.line(a).text.trim()) return { a, z };
    while (a > 1 && d.line(a - 1).text.trim()) a--;
    while (z < d.lines && d.line(z + 1).text.trim()) z++;
    return { a, z };
  }
  C('ref.caption', { ...ed, label: 'Caption', icon: 'caption', keywords: 'figure table equation label number', run: async () => {
    const b = blockAt();
    const d = docState();
    const first = d.line(b.a).text;
    const alt = (/!\[([^\]]*)\]/.exec(first) || [])[1] || '';
    const guess = /^\s*\|/.test(first) ? 'Table' : /^\s*\$\$/.test(first) ? 'Equation' : /^\s*```/.test(first) ? 'Listing' : 'Figure';
    const label = MD.select(LABELS.filter((x) => x !== 'Chart').map((x) => [x, x]), guess);
    const pos = MD.select([['below', 'Below the selected item'], ['above', 'Above the selected item']], guess === 'Table' ? 'above' : 'below');
    const text = h('input.md-input', { value: alt, placeholder: 'What the picture, table or equation shows', spellcheck: false });
    const preview = h('div.md-hint');
    const upd = () => { const n = captions().filter((c) => c.label === label.value).length + 1; preview.textContent = 'Becomes: ' + label.value + ' ' + n + (text.value ? ': ' + text.value : ''); };
    label.addEventListener('change', () => { pos.value = label.value === 'Table' ? 'above' : 'below'; upd(); });
    text.addEventListener('input', upd);
    upd();
    const v = await MD.dialog({ title: 'Caption', width: 440, body: h('div', MD.field('Label', label), MD.field('Caption', text), MD.field('Position', pos), preview), buttons: [{ label: 'Cancel', value: null }, { label: 'Insert', primary: true, value: () => ({ label: label.value, text: text.value.trim(), pos: pos.value }) }] });
    if (!v) return;
    const line = v.label + ': ' + (v.text || 'Caption');
    if (v.pos === 'above') {
      const from = d.line(b.a).from;
      dispatch({ from, insert: line + '\n\n' });
    } else {
      const to = d.line(b.z).to;
      dispatch({ from: to, insert: '\n\n' + line + (b.z < d.lines && d.line(b.z + 1).text.trim() === '' && b.z + 2 <= d.lines && d.line(b.z + 2).text.trim() !== '' ? '' : '') });
    }
  } });
  C('ref.tof', { ...ed, label: 'Insert table of figures', icon: 'tof', keywords: 'list of figures tables captions', run: async () => {
    const old = findMarker('TOF');
    const cur = old ? old.text.replace(/[\[\]]/g, '').trim().split(/\s+/).slice(1) : [];
    const label = MD.select([['', 'All captions'], ...LABELS.map((x) => [x, x + 's only'])], LABELS.find((x) => cur.includes(x)) || 'Figure');
    const pages = MD.checkbox('Show page numbers', !cur.includes('links'));
    const v = await MD.dialog({ title: 'Table of figures', width: 400, body: h('div', MD.field('Caption label', label), pages), buttons: [{ label: 'Cancel', value: null }, { label: 'Insert', primary: true, value: () => ({ label: label.value, pages: pages.input.checked }) }] });
    if (!v) return;
    const title = v.label === 'Table' ? 'Table of Tables' : v.label ? 'Table of ' + v.label + 's' : 'Table of Figures';
    placeMarker('TOF', '[TOF' + (v.label ? ' ' + v.label : '') + (v.pages ? ' pages' : ' links') + ']', v.label === 'Figure' || !v.label ? 'Table of Figures' : title);
  } });
  C('ref.tofUpdate', { ...ed, label: 'Update table of figures', icon: 'toc-update', run: () => { document.getElementById('ml-btn-refresh') && document.getElementById('ml-btn-refresh').click(); setTimeout(() => ML.updatePages && ML.updatePages(), 400); } });
  C('ref.tofDelete', { ...ed, label: 'Delete table of figures', icon: 'toc-delete', run: () => removeMarker('TOF') });

  // ------------------------------------------------------------------ cross-references
  /** What can be referred to, by type of reference. */
  function targets(type) {
    if (type === 'Heading') return (ML.state.headings || []).map((x) => ({ id: x.id, label: '  '.repeat(x.level - 1) + x.text, line: x.line }));
    if (LABELS.includes(type)) return captions().filter((c) => c.label === type).map((c) => ({ id: c.id, auto: c.auto, label: c.label + ' ' + c.n + (c.text ? ': ' + c.text : ''), line: c.line, caption: c }));
    const out = [];
    const want = type === 'Endnote';
    let n = 0;
    for (const l of scan(E.get())) {
      if (l.code) continue;
      const m = /^\[\^([^\]\s]+)\]:\s*(.*)$/.exec(l.text);
      if (!m) continue;
      const isEn = /^en\d+$/.test(m[1]);
      if (isEn !== want) continue;
      n++;
      out.push({ id: 'fn-' + m[1], label: (isEn ? 'Endnote ' : 'Footnote ') + n + ': ' + m[2], line: l.n });
    }
    return out;
  }
  const REF_TO = {
    // "Page number" gives the text and the page: "Introduction on page 4"
    Heading: [['text', 'Heading text'], ['text+onpage', 'Page number']],
    Note: [['label', 'Note number'], ['label+onpage', 'Page number']],
    Caption: [['caption', 'Entire caption'], ['caption+onpage', 'Page number']],
  };
  C('ref.crossref', { ...ed, label: 'Cross-reference', icon: 'crossref', keywords: 'reference link figure table heading footnote page number', run: async () => {
    const type = MD.select(['Heading', ...LABELS.filter((l) => l !== 'Chart'), 'Footnote', 'Endnote'], 'Heading');
    const to = MD.select(REF_TO.Heading, 'text');
    const asLink = MD.checkbox('Insert as link', true);
    const above = MD.checkbox('Include above/below', false);
    const list = h('select.md-input.md-xref-list', { size: 9 });
    const fill = () => {
      const t = type.value;
      const opts = t === 'Heading' ? REF_TO.Heading : LABELS.includes(t) ? REF_TO.Caption : REF_TO.Note;
      to.replaceChildren(...opts.map(([v, l]) => h('option', { value: v }, l)));
      list.replaceChildren(...targets(t).map((x, i) => h('option', { value: String(i) }, x.label)));
      if (list.options.length) list.selectedIndex = 0;
      sync();
    };
    const sync = () => { const off = to.value.endsWith('onpage'); above.input.disabled = off; if (off) above.input.checked = false; };
    type.addEventListener('change', fill);
    to.addEventListener('change', sync);
    fill();
    const v = await MD.dialog({
      title: 'Cross-reference', width: 560,
      body: h('div', h('div.md-form-row', MD.field('Reference type', type), MD.field('Insert reference to', to)), asLink, above, MD.field('For which item', list)),
      buttons: [{ label: 'Close', value: null }, { label: 'Insert', primary: true, value: () => ({ type: type.value, to: to.value, link: asLink.input.checked, pos: above.input.checked, i: list.selectedIndex }) }],
    });
    if (!v || v.i < 0) return;
    const item = targets(v.type)[v.i];
    if (!item) return;
    let id = item.id;
    if (item.caption && !id) {
      // the caption gets a name of its own, so that the reference survives renumbering
      const used = new Set(captions().map((c) => c.id).filter(Boolean));
      const base = PREFIX[item.caption.label] + '-' + slug(item.caption.text);
      id = base; for (let k = 2; used.has(id); k++) id = base + '-' + k;
      const r = lineRange(item.line);
      dispatch({ from: r.to, insert: ' {#' + id + '}' });
    }
    const what = v.to + (v.pos ? '+pos' : '') + (v.link ? '' : ' nolink');
    ensureBody();
    E.insert('[](#' + id + ' "' + what + '")');
  } });

  // ------------------------------------------------------------------ table of authorities
  const TOA_CATS = ['Cases', 'Statutes', 'Other Authorities', 'Rules', 'Treatises', 'Regulations', 'Constitutional Provisions'];
  C('ref.toaMark', { ...ed, label: 'Mark authority', icon: 'toa-mark', keywords: 'table of authorities citation case statute', run: async () => {
    const st = E.view.state, sel = st.selection.main;
    const selected = st.sliceDoc(sel.from, sel.to);
    if (!selected.trim()) { MD.toast('Select the text to mark first'); return; }
    const marked = h('input.md-input', { value: selected.replace(/\s+/g, ' ').trim(), readonly: true, spellcheck: false });
    const short = h('input.md-input', { placeholder: 'Short name, as it shows in the table', spellcheck: false });
    const cat = MD.select(TOA_CATS, 'Cases');
    const check = () => { if (!short.value.trim()) { MD.toast('Authority is required'); short.focus(); return false; } return true; };
    const v = await MD.dialog({
      title: 'Mark authority', width: 480,
      body: h('div', MD.field('Marked text', marked), MD.field('Authority', short, 'Required. The table lists this text.'), MD.field('Category', cat)),
      buttons: [{ label: 'Cancel', value: null }, { label: 'Mark all', validate: check, value: () => ({ all: true, authority: short.value.trim(), cat: cat.value }) }, { label: 'Mark', primary: true, validate: check, value: () => ({ all: false, authority: short.value.trim(), cat: cat.value }) }],
    });
    if (!v || !v.authority) return;
    const open = '<toa category="' + v.cat + '" authority="' + v.authority.replace(/["<>]/g, "'") + '">';
    if (!v.all) { dispatch([{ from: sel.from, insert: open }, { from: sel.to, insert: '</toa>' }]); return; }
    // every place of the document where the selected words stand (and are not marked yet)
    const full = E.get(), words = selected;
    const changes = [];
    let i = 0;
    while ((i = full.indexOf(words, i)) >= 0) {
      const end = i + words.length;
      if (full.lastIndexOf('<toa ', i) <= full.lastIndexOf('</toa>', i)) changes.push({ from: i, insert: open }, { from: end, insert: '</toa>' });
      i = end;
    }
    if (changes.length) dispatch(changes);
    MD.toast(changes.length / 2 + ' place' + (changes.length === 2 ? '' : 's') + ' marked');
  } });
  C('ref.toa', { ...ed, label: 'Insert table of authorities', icon: 'toa', keywords: 'legal cases statutes', run: () => placeMarker('TOA', '[TOA]', 'Table of Authorities') });
  C('ref.toaUpdate', { ...ed, label: 'Update table of authorities', icon: 'toc-update', run: () => { document.getElementById('ml-btn-refresh') && document.getElementById('ml-btn-refresh').click(); setTimeout(() => ML.updatePages && ML.updatePages(), 400); } });
  C('ref.toaDelete', { ...ed, label: 'Delete table of authorities', icon: 'toc-delete', run: () => removeMarker('TOA') });

  // ------------------------------------------------------------------ footnotes and endnotes
  const refRe = (end) => (end ? /\[\^(en\d+)\](?!:)/g : /\[\^((?!en\d+\])[^\]\s]+)\](?!:)/g);
  function noteReferences(end) {
    const out = [];
    for (const l of scan(E.get())) {
      if (l.code || /^\[\^[^\]\s]+\]:/.test(l.text)) continue;
      const re = refRe(end);
      let m;
      const from = docState().line(l.n).from;
      while ((m = re.exec(l.text))) out.push({ name: m[1], from: from + m.index, to: from + m.index + m[0].length });
    }
    return out;
  }
  function insertNote(end) {
    ensureBody();
    const doc = E.get();
    let n = 1;
    const name = () => (end ? 'en' + n : String(n));
    while (doc.includes('[^' + name() + ']')) n++;
    const label = name();
    const pos = E.view.state.selection.main.to;
    const len = doc.length;
    const tail = (doc.endsWith('\n') ? '' : '\n') + '\n[^' + label + ']: ';
    const text = end ? 'Endnote text.' : 'Footnote text.';
    const ref = '[^' + label + ']';
    dispatch([{ from: pos, insert: ref }, { from: len, insert: tail + text }], { anchor: len + ref.length + tail.length, head: len + ref.length + tail.length + text.length });
  }
  C('insert.footnote', { ...ed, label: 'Footnote', icon: 'footnote', key: 'Mod+Alt+F', keywords: 'reference note bottom of page', run: () => insertNote(false) });
  C('ref.endnote', { ...ed, label: 'Endnote', icon: 'endnote', key: 'Mod+Alt+D', keywords: 'reference note end of document', run: () => insertNote(true) });
  const go = (end, dir) => {
    const list = noteReferences(end);
    if (!list.length) { MD.toast('The document has no ' + (end ? 'endnotes' : 'footnotes')); return; }
    const pos = E.view.state.selection.main.head;
    let t = dir > 0 ? list.find((x) => x.from > pos) || list[0] : [...list].reverse().find((x) => x.to < pos) || list[list.length - 1];
    dispatch(undefined, { anchor: t.from, head: t.to });
  };
  C('ref.prevFootnote', { ...ed, label: 'Previous footnote', icon: 'note-prev', run: () => go(false, -1) });
  C('ref.nextFootnote', { ...ed, label: 'Next footnote', icon: 'note-next', run: () => go(false, 1) });
  C('ref.prevEndnote', { ...ed, label: 'Previous endnote', icon: 'note-prev', run: () => go(true, -1) });
  C('ref.nextEndnote', { ...ed, label: 'Next endnote', icon: 'note-next', run: () => go(true, 1) });
  async function deleteAll(end) {
    const refs = noteReferences(end);
    const word = end ? 'endnotes' : 'footnotes';
    if (!refs.length) { MD.toast('The document has no ' + word); return; }
    if (!(await MD.confirm('Delete all ' + word, 'Delete all ' + refs.length + ' ' + word + ' with their text?', 'Delete'))) return;
    const d = docState();
    const changes = refs.map((r) => ({ from: r.from, to: r.to, insert: '' }));
    const names = new Set(refs.map((r) => r.name));
    const defRe = /^\[\^([^\]\s]+)\]:/;
    for (let n = 1; n <= d.lines; n++) {
      const m = defRe.exec(d.line(n).text);
      if (!m || !(names.has(m[1]) || (end ? /^en\d+$/.test(m[1]) : !/^en\d+$/.test(m[1])))) continue;
      let z = n;
      while (z < d.lines && /^( {2,}|\t)\S/.test(d.line(z + 1).text)) z++;
      changes.push({ from: d.line(n).from, to: z < d.lines ? d.line(z + 1).from : d.line(z).to, insert: '' });
      n = z;
    }
    dispatch(changes);
  }
  C('ref.deleteFootnotes', { ...ed, label: 'Delete all footnotes', icon: 'toc-delete', run: () => deleteAll(false) });
  C('ref.deleteEndnotes', { ...ed, label: 'Delete all endnotes', icon: 'toc-delete', run: () => deleteAll(true) });
  menus.footnote = () => [{ label: 'Insert footnote', icon: 'footnote', cmd: 'insert.footnote', shortcut: 'Mod+Alt+F' }, { sep: true }, { label: 'Previous footnote', icon: 'note-prev', cmd: 'ref.prevFootnote' }, { label: 'Next footnote', icon: 'note-next', cmd: 'ref.nextFootnote' }, { sep: true }, { label: 'Delete all footnotes', icon: 'toc-delete', cmd: 'ref.deleteFootnotes' }];
  menus.endnote = () => [{ label: 'Insert endnote', icon: 'endnote', cmd: 'ref.endnote', shortcut: 'Mod+Alt+D' }, { sep: true }, { label: 'Previous endnote', icon: 'note-prev', cmd: 'ref.prevEndnote' }, { label: 'Next endnote', icon: 'note-next', cmd: 'ref.nextEndnote' }, { sep: true }, { label: 'Delete all endnotes', icon: 'toc-delete', cmd: 'ref.deleteEndnotes' }];

  // the options of notes are kept in the front matter
  const NUM = { foot: { number: 'footnote-number', format: 'footnote-format', start: 'footnote-start', numbering: 'footnote-numbering' }, end: { number: 'endnote-number', format: 'endnote-format', start: 'endnote-start', numbering: 'endnote-numbering' } };
  C('ref.noteOptions', { ...ed, label: 'Note options…', icon: 'note-options', keywords: 'footnote endnote numbering format location', run: async () => {
    const fm = E.frontMatter();
    const state = {
      loc: { foot: fm.footnotes || 'page', end: fm.endnotes || 'document' },
      fmt: {
        foot: { num: fm[NUM.foot.number] || 'dec', format: fm[NUM.foot.format] || '<type>', start: fm[NUM.foot.start] || '1', numbering: fm[NUM.foot.numbering] || 'continuous' },
        end: { num: fm[NUM.end.number] || 'lr', format: fm[NUM.end.format] || '<type>', start: fm[NUM.end.start] || '1', numbering: fm[NUM.end.numbering] || 'continuous' },
      },
    };
    let which = 'foot';
    const radio = (v, text) => h('label.md-check', h('input', { type: 'radio', name: 'md-note-kind', value: v, checked: v === which }), h('span', text));
    const rFoot = radio('foot', 'Footnotes'), rEnd = radio('end', 'Endnotes');
    const locFoot = MD.select([['page', 'Bottom of page'], ['text', 'Below text']], state.loc.foot);
    const locEnd = MD.select([['document', 'End of document'], ['section', 'End of section']], state.loc.end);
    const nf = MD.numberFields({ num: state.fmt.foot.num, format: state.fmt.foot.format });
    const start = h('input.md-input', { type: 'number', min: 1, value: state.fmt.foot.start });
    const numbering = MD.select([['continuous', 'Continuous'], ['section', 'Restart each section'], ['page', 'Restart each page']], state.fmt.foot.numbering);
    const save = () => { state.loc.foot = locFoot.value; state.loc.end = locEnd.value; state.fmt[which] = { num: nf.num.value, format: nf.template(), start: String(Math.max(1, parseInt(start.value, 10) || 1)), numbering: numbering.value }; };
    const load = () => { const f = state.fmt[which]; nf.set(f.num, f.format); start.value = f.start; numbering.value = f.numbering; locFoot.disabled = which !== 'foot'; locEnd.disabled = which !== 'end'; };
    for (const r of [rFoot, rEnd]) r.querySelector('input').addEventListener('change', (e) => { if (!e.target.checked) return; save(); which = e.target.value; load(); });
    load();
    const convert = h('button.md-btn', 'Convert…');
    convert.addEventListener('click', async () => {
      const how = MD.select([['fe', 'All footnotes to endnotes'], ['ef', 'All endnotes to footnotes'], ['swap', 'Swap footnotes and endnotes']], 'fe');
      const v = await MD.dialog({ title: 'Convert notes', width: 380, body: MD.field('Convert', how), buttons: [{ label: 'Cancel', value: null }, { label: 'Convert', primary: true, value: () => how.value }] });
      if (v) convertNotes(v);
    });
    const body = h('div.md-note-options',
      h('div.md-dlg-sect', 'Location'),
      h('div.md-form-row', rFoot, locFoot), h('div.md-form-row', rEnd, locEnd),
      h('div.md-field-btn', convert),
      h('div.md-dlg-sect', 'Format'),
      ...nf.nodes, MD.field('Start at', start), MD.field('Numbering', numbering));
    const apply = () => {
      save();
      E.setFrontMatter({
        footnotes: state.loc.foot === 'page' ? null : state.loc.foot,
        endnotes: state.loc.end === 'document' ? null : state.loc.end,
        [NUM.foot.number]: state.fmt.foot.num === 'dec' ? null : state.fmt.foot.num, [NUM.foot.format]: state.fmt.foot.format === '<type>' ? null : state.fmt.foot.format,
        [NUM.foot.start]: state.fmt.foot.start === '1' ? null : state.fmt.foot.start, [NUM.foot.numbering]: state.fmt.foot.numbering === 'continuous' ? null : state.fmt.foot.numbering,
        [NUM.end.number]: state.fmt.end.num === 'lr' ? null : state.fmt.end.num, [NUM.end.format]: state.fmt.end.format === '<type>' ? null : state.fmt.end.format,
        [NUM.end.start]: state.fmt.end.start === '1' ? null : state.fmt.end.start, [NUM.end.numbering]: state.fmt.end.numbering === 'continuous' ? null : state.fmt.end.numbering,
      });
    };
    const v = await MD.dialog({ title: 'Footnote and Endnote', width: 460, body, buttons: [{ label: 'Cancel', value: null }, { label: 'Apply', value: () => 'apply' }, { label: 'Insert', primary: true, value: () => 'insert' }] });
    if (!v) return;
    apply();
    if (v === 'insert') insertNote(which === 'end');
  } });
  /** Footnotes become endnotes (labels en1, en2, …) and the other way round. */
  function convertNotes(how) {
    const text = E.get();
    const names = [...new Set([...text.matchAll(/\[\^([^\]\s]+)\]/g)].map((m) => m[1]))];
    const isEn = (n) => /^en\d+$/.test(n);
    const foots = names.filter((n) => !isEn(n)), ens = names.filter(isEn);
    const map = new Map();
    const used = new Set(names);
    const fresh = (end) => { let k = 1; while (used.has(end ? 'en' + k : String(k))) k++; const v = end ? 'en' + k : String(k); used.add(v); return v; };
    if (how === 'fe' || how === 'swap') for (const n of foots) map.set(n, fresh(true));
    if (how === 'ef' || how === 'swap') for (const n of ens) map.set(n, fresh(false));
    if (!map.size) { MD.toast('Nothing to convert'); return; }
    const out = text.replace(/\[\^([^\]\s]+)\]/g, (m, n) => (map.has(n) ? '[^' + map.get(n) + ']' : m));
    E.view.dispatch({ changes: { from: 0, to: text.length, insert: out }, userEvent: 'input' });
  }

  /** A cursor inside the front matter (or before it) moves to the start of the text: nothing is inserted there. */
  function ensureBody() {
    const m = /^---\r?\n[\s\S]*?\r?\n(---|\.\.\.)\r?\n?/.exec(E.get());
    if (!m) return;
    const head = E.view.state.selection.main.head;
    if (head < m[0].length) E.view.dispatch({ selection: { anchor: m[0].length } });
  }

  // ------------------------------------------------------------------ sources, citations and the bibliography
  const STYLES = [
    ['apa', 'APA', 'General academic work. General university work', 'Brown, T. (2023). Documents as data. Journal of Examples.'],
    ['chicago', 'Chicago', 'Literature, Languages. History, Humanities', 'Brown, Tom. 2023. “Documents as data”. Journal of Examples.'],
    ['harvard', 'Harvard – Anglia', 'General university work. Social sciences', 'Brown, T., 2023. Documents as data. Journal of Examples.'],
    ['ieee', 'IEEE', 'Engineering, Computing', '[1] T. Brown, “Documents as data”, Journal of Examples, 2023.'],
    ['mca', 'MCA', 'Engineering, Computing', '[1] Tom Brown, “Documents as data”, Journal of Examples, 2023.'],
    ['iso690', 'ISO 690 (default)', 'General academic work', 'BROWN, Tom, 2023. Documents as data. Journal of Examples, ISBN 978-0-00-000000-2'],
    ['oscola', 'OSCOLA', 'Law', 'Tom Brown, ‘Documents as data’ (2023) Journal of Examples.'],
  ];
  const currentStyle = () => E.frontMatter()['citation-style'] || 'iso690';
  C('ref.style', { ...ed, label: 'Citation style', icon: 'cite-style', keywords: 'apa chicago harvard ieee iso oscola', run: (a) => { if (a && a.id) E.setFrontMatter({ 'citation-style': a.id === 'iso690' ? null : a.id }); } });
  menus.style = () => STYLES.map(([id, name, use, example]) => ({ label: name, sub: use + ' — ' + example, cmd: 'ref.style', args: { id }, checked: currentStyle() === id }));

  const TYPES = [['book', 'Book'], ['article', 'Journal article'], ['web', 'Web site'], ['report', 'Report'], ['misc', 'Miscellaneous']];
  // the extra fields of each type: [key, label, placeholder]
  const EXTRA = {
    book: [['publisher', 'Publisher', '']],
    article: [['container', 'Journal', 'Journal of Examples'], ['volume', 'Volume', ''], ['issue', 'Issue', ''], ['pages', 'Pages', '12-34']],
    web: [['container', 'Web site', 'Name of the site'], ['url', 'Address (URL)', 'https://']],
    report: [['publisher', 'Institution', ''], ['number', 'Report number', '']],
    misc: [['publisher', 'Publisher', '']],
  };
  const sourceLabel = (s) => (s.author ? String(s.author).split(';')[0].split(',')[0].trim() : s.title) + (s.year ? ' (' + s.year + ')' : '') + (s.author ? ' — ' + s.title : '');
  const sourceId = (s, list) => {
    const base = (slug((s.author || s.title).split(/[;,]/)[0]).replace(/-/g, '') || 'source') + (s.year || '');
    let id = base;
    for (let k = 'b'.charCodeAt(0); list.some((x) => x.id === id); k++) id = base + String.fromCharCode(k);
    return id;
  };
  /** The Create Source dialog; with `edit` (a source) it changes that one. Returns the source or null. */
  MD.sourceDialog = async (edit) => {
    const init = edit || { type: 'book' };
    const type = MD.select(TYPES, init.type || 'book');
    const author = h('input.md-input', { value: init.author || '', placeholder: 'Last, First (e.g. Smith, John); more authors: separate with ;', spellcheck: false });
    const title = h('input.md-input', { value: init.title || '', placeholder: 'Book / article title', spellcheck: false });
    const year = h('input.md-input', { value: init.year || '', placeholder: String(new Date().getFullYear()), spellcheck: false });
    const ident = h('input.md-input', { value: init.ident || '', placeholder: 'ISBN or DOI (optional)', spellcheck: false });
    const extra = h('div');
    let inputs = {};
    const drawExtra = () => {
      inputs = {};
      extra.replaceChildren(...EXTRA[type.value].map(([k, label, ph]) => { const i = h('input.md-input', { value: init[k] || '', placeholder: ph, spellcheck: false }); inputs[k] = i; return MD.field(label, i); }));
    };
    type.addEventListener('change', drawExtra);
    drawExtra();
    const v = await MD.dialog({
      title: edit ? 'Edit source' : 'Create source', width: 520,
      body: h('div', MD.field('Type of source', type), MD.field('Author', author), MD.field('Title', title), MD.field('Year', year), extra, MD.field('Identifier', ident)),
      buttons: [{ label: 'Cancel', value: null }, { label: edit ? 'Save' : 'Add', primary: true, validate: () => { if (!title.value.trim()) { MD.toast('Give the source a title'); title.focus(); return false; } return true; }, value: () => ({ type: type.value, author: author.value.trim(), title: title.value.trim(), year: year.value.trim(), ident: ident.value.trim(), ...Object.fromEntries(Object.entries(inputs).map(([k, i]) => [k, i.value.trim()])) }) }],
    });
    return v;
  };
  const saveSources = (list) => { E.setSources(list.map((s) => Object.fromEntries(Object.entries(s).filter(([, v]) => v !== '' && v != null)))); MD.panes.citations && MD.panes.citations.render(); };
  C('ref.addSource', { ...ed, label: 'Add new source…', icon: 'sources', keywords: 'bibliography book article', run: async (a) => {
    const list = E.sources();
    const v = await MD.sourceDialog(a && a.edit ? list.find((x) => x.id === a.edit) : null);
    if (!v) return;
    if (a && a.edit) { const i = list.findIndex((x) => x.id === a.edit); list[i] = { ...v, id: a.edit }; saveSources(list); return; }
    v.id = sourceId(v, list);
    saveSources([...list, v]);
    if (!a || a.cite !== false) { ensureBody(); E.insert('[@' + v.id + ']'); }
  } });
  C('ref.deleteSource', { ...ed, label: 'Delete source', icon: 'toc-delete', run: async (a) => {
    if (!a || !a.id) return;
    if (!(await MD.confirm('Delete source', 'Delete this source? Citations of it in the text show as unknown.', 'Delete'))) return;
    saveSources(E.sources().filter((x) => x.id !== a.id));
  } });
  C('ref.insertCitation', { ...ed, label: 'Insert citation', icon: 'cite', keywords: 'cite source reference', run: (a) => {
    if (!a || !a.id) return;
    ensureBody();
    // next to a citation: one more source in the same brackets
    const st = E.view.state, pos = st.selection.main.to;
    const before = st.sliceDoc(Math.max(0, pos - 80), pos);
    const m = /\[@[^\]\[]*\]$/.exec(before);
    if (m) { dispatch({ from: pos - 1, insert: '; @' + a.id }); return; }
    E.insert('[@' + a.id + ']');
  } });
  menus.cite = () => {
    const list = E.sources();
    return [
      ...list.map((s) => ({ label: sourceLabel(s), icon: 'cite', cmd: 'ref.insertCitation', args: { id: s.id } })),
      ...(list.length ? [{ sep: true }] : []),
      { label: 'Add new source…', icon: 'sources', cmd: 'ref.addSource' },
      { label: 'Manage sources…', icon: 'sources', run: () => MD.setPane('citations') },
    ];
  };
  C('ref.citations', { label: 'Citations', icon: 'sources', keywords: 'sources bibliography pane', run: () => MD.setPane(MD.pane() === 'citations' ? null : 'citations') });
  C('ref.bibliography', { ...ed, label: 'Bibliography', icon: 'bibliography', keywords: 'references works cited list', run: () => {
    const style = STYLES.find((s) => s[0] === currentStyle());
    const title = { apa: 'References', ieee: 'References', mca: 'References', harvard: 'Reference list' }[currentStyle()] || 'Bibliography';
    // an existing bibliography moves to the cursor; else a new one is added there
    const old = findMarker('BIBLIOGRAPHY');
    if (old) {
      const keep = old.text.trim();
      removeMarker('BIBLIOGRAPHY');
      E.insertBlock('# ' + title + '\n\n' + keep);
    } else E.insertBlock('# ' + title + '\n\n[BIBLIOGRAPHY]');
    void style;
  } });

  // ------------------------------------------------------------------ the Citations pane
  const lp = () => document.querySelector('#md-nav > .md-lp[data-pane="citations"]');
  MD.panes.citations = {
    open() { this.render(); },
    render() {
      const root = lp();
      if (!root) return;
      const list = E.sources();
      const text = E.get();
      const style = MD.select(STYLES.map(([id, name]) => [id, name]), currentStyle());
      style.addEventListener('change', () => MD.run('ref.style', { id: style.value }));
      const add = h('button.md-btn.md-btn-primary', MD.icon('plus', 14), ' Add source');
      add.addEventListener('click', () => MD.run('ref.addSource', { cite: false }));
      const body = h('div.md-lp-body', MD.field('Style', style), h('div.md-find-btns', add));
      if (!list.length) body.append(h('p.md-empty', 'No sources yet. Add a book, article or web page, then cite it in the text. The sources are kept in the front matter of this document.'));
      for (const s of list) {
        const n = text.split('@' + s.id).length - 1;
        const ins = h('button.md-icon-btn', { title: 'Cite in the text' }, MD.icon('cite', 14));
        const edit = h('button.md-icon-btn', { title: 'Edit' }, MD.icon('pencil', 14));
        const del = h('button.md-icon-btn', { title: 'Delete the source' }, MD.icon('trash', 14));
        ins.addEventListener('click', () => MD.run('ref.insertCitation', { id: s.id }));
        edit.addEventListener('click', () => MD.run('ref.addSource', { edit: s.id }));
        del.addEventListener('click', () => MD.run('ref.deleteSource', { id: s.id }));
        body.append(h('div.md-comment', h('div.md-comment-text', h('span.md-comment-line', (TYPES.find((t) => t[0] === s.type) || ['', ''])[1] + (n ? ' · cited ' + n + '×' : ' · not cited')), sourceLabel(s)), ins, edit, del));
      }
      root.replaceChildren(h('div.md-pane-head', h('strong.md-pane-title', 'Citations'), h('button.md-icon-btn', { title: 'Close', onclick: () => MD.setPane(null) }, MD.icon('x', 16))), body);
    },
  };

  // ------------------------------------------------------------------ page numbers (an estimate; the print is exact)
  const PAPER = Object.fromEntries(Object.entries(MD.PAPERS).map(([k, v]) => [k, v.mm]));
  PAPER.ledger = PAPER.tabloid;
  const MARGIN = Object.fromEntries(Object.entries(MD.MARGINS).map(([k, v]) => [k, v.mm]));
  // ------------------------------------------------------------------ numbers of headings in cross-references
  const alpha = (n, up) => { let r = ''; for (; n > 0; n = Math.floor((n - 1) / 26)) r = String.fromCharCode(97 + ((n - 1) % 26)) + r; return up ? r.toUpperCase() : r; };
  const roman = (n, up) => { const t = [[1000, 'm'], [900, 'cm'], [500, 'd'], [400, 'cd'], [100, 'c'], [90, 'xc'], [50, 'l'], [40, 'xl'], [10, 'x'], [9, 'ix'], [5, 'v'], [4, 'iv'], [1, 'i']]; let r = ''; for (const [v, l] of t) while (n >= v) { r += l; n -= v; } return up ? r.toUpperCase() : r; };
  const counterText = (n, style) => {
    switch (style) {
      case 'upper-roman': return roman(n, true);
      case 'lower-roman': return roman(n);
      case 'upper-alpha': case 'upper-latin': return alpha(n, true);
      case 'lower-alpha': case 'lower-latin': return alpha(n);
      case 'decimal-leading-zero': return (n < 10 ? '0' : '') + n;
      default: return String(n);
    }
  };
  /** The number the document gives a heading (as its own numbering definition says), by level. */
  function headingNumbers(root) {
    const fm = E.frontMatter ? E.frontMatter() : {};
    const raw = String(fm.numbered || '').toLowerCase();
    if (!raw || /^(false|no|off)$/.test(raw)) return null;
    const mode = /^(true|yes|on)$/.test(raw) ? 'true' : raw;
    const exprs = mode === 'custom' ? MD.headingExprs && MD.headingExprs(fm['numbered-levels']) : MD.headingPresets && MD.headingPresets[mode];
    if (!exprs) return null;
    const counters = [0, 0, 0, 0, 0, 0];
    const out = new Map();
    for (const el of root.querySelectorAll('h1, h2, h3, h4, h5, h6')) {
      if (el.closest('.cover')) continue;
      const lvl = +el.tagName[1];
      counters[lvl - 1]++;
      // a plain "numbered: true" counts the sections (level 2) over the whole document
      for (let k = lvl; k < 6; k++) if (!(mode === 'true' && k === 1)) counters[k] = 0;
      const expr = exprs[lvl - 1];
      if (!expr) continue;
      let text = '';
      const re = /counter\(n(\d)(?:\s*,\s*([\w-]+))?\)|'([^']*)'|"([^"]*)"/g;
      let m;
      while ((m = re.exec(expr))) text += m[1] ? counterText(counters[+m[1] - 1], m[2]) : m[3] !== undefined ? m[3] : m[4];
      if (el.id) out.set(el.id, text.trim());
    }
    return out;
  }
  ML.updateHeadingNumbers = function () {
    const root = document.getElementById('ml-content');
    if (!root) return;
    const spots = root.querySelectorAll('.ml-hnum[data-headingof]');
    if (!spots.length) return;
    const nums = headingNumbers(root);
    for (const sp of spots) {
      const n = nums && nums.get(sp.dataset.headingof);
      const t = n ? n + ' ' : '';
      if (sp.textContent !== t) sp.textContent = t;
    }
  };
  const MM = 96 / 25.4;
  /** The page of every element with data-pageof in the preview: from its place in the text, the paper size and margins and the page breaks. */
  ML.updatePages = function () {
    const root = document.getElementById('ml-content');
    if (!root) return;
    const spots = root.querySelectorAll('[data-pageof]');
    if (!spots.length) return;
    const fm = E.frontMatter ? E.frontMatter() : {};
    let [pw, ph] = PAPER[(fm.paper || 'a4').toLowerCase()] || PAPER.a4;
    if ((fm.orientation || '').toLowerCase() === 'landscape') [pw, ph] = [ph, pw];
    const m = MARGIN[(fm.margins || 'normal').toLowerCase()] || MARGIN.normal;
    const cs = getComputedStyle(root);
    const pad = parseFloat(cs.paddingLeft) + parseFloat(cs.paddingRight);
    // a line of the preview is wider than a line of the paper: a page holds that many more lines
    const wide = Math.max(200, root.clientWidth - pad);
    const paper = (pw - 2 * m) * MM;
    const pageH = Math.max(200, (ph - 2 * m) * MM * (wide / paper));
    const top = (el) => el.getBoundingClientRect().top - root.getBoundingClientRect().top;
    const breaks = [...root.querySelectorAll('.ml-page-break')].map(top);
    const pageOf = (el) => {
      const known = ML.hf && ML.hf.pageOf(el);
      if (known) return known;
      const y = top(el);
      let page = 1, start = 0;
      for (const b of breaks) if (b <= y) { page++; start = b; }
      return page + Math.floor(Math.max(0, y - start - (start ? 0 : parseFloat(cs.paddingTop))) / pageH);
    };
    for (const s of spots) {
      const pages = [...new Set(s.dataset.pageof.split(/\s+/).map((id) => { const t = document.getElementById(id); return t ? pageOf(t) : null; }).filter((x) => x != null))].sort((a, b) => a - b);
      const txt = pages.length ? pages.join(', ') : '?';
      if (s.textContent !== txt) s.textContent = txt;
    }
  };
  let pageTimer = null;
  new MutationObserver(() => { clearTimeout(pageTimer); pageTimer = setTimeout(() => { try { ML.updateHeadingNumbers(); ML.updatePages(); } catch (e) { MD.toast('pages: ' + e.message, 8000); } }, 250); }).observe(document.getElementById('ml-content') || document.body, { childList: true, subtree: true });
})();
