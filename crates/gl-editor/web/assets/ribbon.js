/* mdcraft — the ribbon (tabs, groups, galleries) and command search. */
(function () {
  'use strict';
  const MD = window.MD;
  const E = MD.editor;
  const { h } = MD;

  // ------------------------------------------------------------------ menus for split buttons
  const menus = {
    diagram: () => {
      // Mermaid, Graphviz, PlantUML (UML diagrams, Other diagrams), WaveDrom: each a submenu
      const top = { Mermaid: 'dg-flow', Graphviz: 'dg-graphviz', PlantUML: 'dg-plantuml', WaveDrom: 'dg-wavedrom' };
      const leaf = (d) => ({ label: d.name, icon: d.icon, cmd: 'insert.diagram', args: { id: d.id } });
      return Object.keys(top).map((g) => {
        const all = MD.diagrams.filter((d) => d.group === g);
        const subs = [...new Set(all.map((d) => d.sub).filter(Boolean))];
        const children = subs.length ? subs.map((s) => ({ label: s, icon: top[g], children: all.filter((d) => d.sub === s).map(leaf) })) : all.map(leaf);
        return { label: g, icon: top[g], children };
      });
    },
    toc: (anchor) => MD.refMenus.toc(anchor),
    addText: () => MD.refMenus.addText(),
    updateToc: () => MD.refMenus.updateToc(),
    footnote: () => MD.refMenus.footnote(),
    endnote: () => MD.refMenus.endnote(),
    cite: () => MD.refMenus.cite(),
    style: () => MD.refMenus.style(),
    image: () => [{ label: 'Image from file…', icon: 'picture', cmd: 'insert.picture' }, { label: 'Image from clipboard…', icon: 'picture-clipboard', cmd: 'insert.pictureClipboard' }],
    chart: (anchor) => { MD.chartGallery(anchor); return null; },
    include: () => [{ label: 'File as a symbol with its name…', icon: 'file-doc', cmd: 'insert.import' }, { label: 'Content of a file (@import)…', icon: 'file-text', cmd: 'insert.importContent' }],
    smartart: () => MD.smartart.map((d) => ({ label: d.name, icon: d.icon, cmd: 'insert.smartart', args: { type: d.type } })),
    callout: () => MD.callouts.map((c) => ({ label: c.name, icon: 'callout', sub: c.text, cmd: 'insert.callout', args: { id: c.id }, preview: h('span.md-callout-dot.md-co-' + c.id.toLowerCase()) })),
    code: () => [
      ...MD.codeGroups.map(([g, langs]) => ({ label: g, icon: 'code-block', children: langs.map(([id, name, ex]) => ({ label: name, icon: 'code-block', cmd: 'insert.code', args: { lang: id, example: ex || id } })) })),
    ],
    math: () => MD.equations.map((q) => {
      if (q.inline) return { label: q.name, icon: q.icon, cmd: 'insert.mathInline', shortcut: 'Mod+Shift+M' };
      return { label: q.name, icon: q.icon, cmd: 'insert.math', args: { tex: q.tex } };
    }),
    case: () => [['upper', 'UPPERCASE'], ['lower', 'lowercase'], ['title', 'Capitalize Each Word'], ['sentence', 'Sentence case.'], ['toggle', 'tOGGLE cASE']].map(([mode, label]) => ({ label, icon: 'text-case', cmd: 'format.case', args: { mode } })),
    badges: () => [['green', 'Green'], ['amber', 'Amber'], ['red', 'Red']].map(([color, label]) => ({ label, cmd: 'format.badge', args: { color }, preview: h('span.md-badge-dot', { style: { background: MD.badges[color]['background-color'], borderColor: MD.badges[color].color } }) }))
      .concat([{ sep: true }, { label: 'Remove badge', icon: 'x', cmd: 'format.badge', args: { color: 'none' } }]),
    bullets: (anchor) => { libraryMenu(anchor, 'Bullet library', BULLETS.map((b) => ({ text: b.glyph || '', label: b.label, cmd: 'format.bullet', args: { id: b.id }, none: b.id === 'none' })), [
      { label: 'Checklist', icon: 'list-check', cmd: 'format.list', args: { kind: 'task' } },
      { label: 'Define new bullet…', icon: 'plus', cmd: 'format.bullet', args: { id: 'custom' } }]); return null; },
    numbering: (anchor) => { libraryMenu(anchor, 'Numbering library', NUMBERINGS.map((n) => ({ text: n.sample, label: n.label, cmd: 'format.numbering', args: { id: n.id }, none: n.id === 'none' })), [
      { label: 'Define new number format…', icon: 'plus', cmd: 'format.numberFormat' },
      { label: 'Start at…', icon: 'list-number', cmd: 'format.listStart', args: { delim: '.' } }]); return null; },
    multilevel: (anchor) => { multilevelMenu(anchor); return null; },
    align: () => [['left', 'Align left', 'align-left'], ['center', 'Align center', 'align-center'], ['right', 'Align right', 'align-right'], ['justify', 'Justify', 'align-justify']].map(([mode, label, icon]) => ({ label, icon, cmd: 'format.align', args: { mode }, checked: (MD.command('format.align').checked || (() => false))({ mode }) })),
    shading: (anchor) => { colorPicker(anchor, 'shading'); return null; },
    codeBlock: () => {
      const lang = (id, name) => ({ label: name, icon: 'code-block', cmd: 'insert.code', args: { lang: id } });
      const other = (group) => ({ label: 'Other…', icon: 'code-block', run: async () => { const v = await MD.prompt('Code block', group + ' language', ''); if (v && String(v).trim()) MD.run('insert.code', { lang: String(v).trim().toLowerCase().replace(/\s+/g, '-') }); } });
      return [
        { label: 'Data', icon: 'file-text', children: [lang('json', 'JSON'), lang('sql', 'SQL'), lang('xml', 'XML'), lang('yaml', 'YAML'), other('Data')] },
        { label: 'Mobile Development', icon: 'file-text', children: [lang('dart', 'Dart'), lang('kotlin', 'Kotlin'), lang('swift', 'Swift'), other('Mobile development')] },
        { label: 'Programming language', icon: 'file-text', children: [lang('c', 'C'), lang('cpp', 'C++'), lang('csharp', 'C#'), lang('go', 'Go'), lang('python', 'Python'), lang('java', 'Java'), lang('javascript', 'JavaScript'), lang('php', 'PHP'), lang('rust', 'Rust'), lang('typescript', 'TypeScript'), other('Programming')] },
        { label: 'Statistical language', icon: 'file-text', children: [lang('fortran', 'Fortran'), lang('julia', 'Julia'), lang('r', 'R'), lang('scala', 'Scala'), other('Statistical')] },
        { label: 'Other', icon: 'file-text', children: [lang('css', 'CSS'), lang('html', 'HTML'), lang('text', 'Plain text'), lang('bash', 'Shell (Bash)'), other('Other')] },
      ];
    },
    fileNew: (anchor) => { fileNewMenu(anchor); return null; },
    fileRecent: (anchor) => { fileRecentMenu(anchor); return null; },
    table: (anchor) => tableGrid(anchor),
    newSlide: (anchor) => { slidePopup(anchor, 'new'); return null; },
    layout: (anchor) => { categoryMenu(anchor); return null; },
    // sizes and margins: MD.PAPERS and MD.MARGINS (commands.js); the default is marked by the document
    paper: () => Object.entries(MD.PAPERS).map(([id, p]) => ({ label: p.label, icon: 'page-size', cmd: 'design.paper', args: { id }, checked: MD.paperOf(E.frontMatter().paper) === id })),
    // orientation and colour: of the whole document, of one page (the one with the cursor) or of one section
    // orientation and colour: of one page (the one with the cursor), of the whole document or of one section (those two open Page setup)
    orientation: () => {
      const two = (cur) => [['portrait', 'Portrait'], ['landscape', 'Landscape']].map(([id, label]) => ({ label, icon: 'orientation', cmd: 'design.orientation', args: { id, scope: 'page' }, checked: cur === id }));
      return [
        { label: 'Page', icon: 'page-break', children: two(E.pageSetup().orientation || '') },
        { label: 'Document', icon: 'file-text', cmd: 'design.orientationSetup', args: { tab: '' } },
        { label: 'Section', icon: 'cover', children: MD.SECTIONS.map(([sid, label]) => ({ label, icon: 'cover', cmd: 'design.orientationSetup', args: { tab: sid } })) },
      ];
    },
    headerFooter: () => [
      { label: 'Document', icon: 'header-footer', cmd: 'design.headerFooter', args: { tab: '' } },
      { label: 'Section', icon: 'cover', children: MD.SECTIONS.map(([sid, label]) => ({ label, icon: 'header-footer', cmd: 'design.headerFooter', args: { tab: sid } })) },
    ],
    pageColor: (anchor) => {
      pageColorAnchor = anchor;
      return [
        { label: 'Page…', icon: 'shading', cmd: 'design.pageColor', args: { scope: 'page' }, checked: !!E.pageSetup().color },
        { label: 'Document', icon: 'file-text', cmd: 'design.pageColorSetup', args: { tab: '' } },
        { label: 'Section', icon: 'cover', children: MD.SECTIONS.map(([sid, label]) => ({ label, icon: 'cover', cmd: 'design.pageColorSetup', args: { tab: sid } })) },
      ];
    },
    themes: (anchor) => { themePopup(anchor); return null; },
    colors: (anchor) => { colorSchemePopup(anchor); return null; },
    watermark: () => [['DRAFT', 'Draft'], ['CONFIDENTIAL', 'Confidential'], ['DO NOT COPY', 'Do not copy'], ['SAMPLE', 'Sample'], ['URGENT', 'Urgent']].map(([text, label]) => ({ label, icon: 'watermark', cmd: 'design.watermark', args: { text }, checked: E.frontMatter().watermark === text }))
      .concat([{ sep: true }, { label: 'Custom watermark…', icon: 'watermark', cmd: 'design.watermark' }, { label: 'Remove watermark', icon: 'x', cmd: 'design.watermark', args: { text: '' } }]),
    present: () => [{ label: 'From beginning', icon: 'present', cmd: 'slides.present', shortcut: 'F5' }, { label: 'From current slide', icon: 'present-current', cmd: 'slides.presentCurrent', shortcut: 'Shift+F5' }],
    date: (anchor) => { MD.run('insert.date', { anchor }); return null; }, // the formats follow Settings › Region
    media: () => [{ label: 'Video or audio file…', icon: 'video', cmd: 'insert.video' }, { label: 'Online video (YouTube, Vimeo)…', icon: 'web', cmd: 'insert.online' }],
    highlight: (anchor) => { colorPicker(anchor, 'highlight'); return null; },
    fontColor: (anchor) => { colorPicker(anchor, 'fontColor'); return null; },
    chem: () => [{ label: '3D molecule (Mol*)', icon: 'ch-3d', cmd: 'insert.molecule' }, { label: 'Chemical structure (SMILES)', icon: 'ch-benzene', cmd: 'insert.smiles' }, { label: 'Chemical equation', icon: 'ch-reaction', cmd: 'insert.math', args: { tex: '\\ce{CH4 + 2O2 -> CO2 + 2H2O}' } }, { label: 'Protein (Mol*, PDB id)', icon: 'ch-protein', cmd: 'insert.molecule', args: { pdb: '1CRN' } }],
  };

  // ---- OnlyOffice-like libraries. A list's look is a few CSS properties on the <div> around it
  // (--md-b1 bullets, --md-n1..3 numbers); a heading numbering is a front matter value (numbered: dec).
  const BULLETS = [
    { id: 'none', label: 'None' }, { id: 'disc', glyph: '●', label: 'Filled round bullet' }, { id: 'circle', glyph: '○', label: 'Hollow round bullet' },
    { id: 'square', glyph: '■', label: 'Filled square bullet' }, { id: 'star', glyph: '✦', label: 'Star bullet' }, { id: 'arrow', glyph: '➢', label: 'Arrow bullet' },
    { id: 'check', glyph: '✓', label: 'Checkmark bullet' }, { id: 'dash', glyph: '–', label: 'Dash bullet' },
  ];
  const NUMBERINGS = [
    { id: 'none', sample: '', label: 'None' }, { id: 'dec', sample: '1.', label: '1. 2. 3.' }, { id: 'decp', sample: '1)', label: '1) 2) 3)' },
    { id: 'ua', sample: 'A.', label: 'A. B. C.' }, { id: 'lap', sample: 'a)', label: 'a) b) c)' }, { id: 'la', sample: 'a.', label: 'a. b. c.' },
    { id: 'lr', sample: 'i.', label: 'i. ii. iii.' }, { id: 'ur', sample: 'I.', label: 'I. II. III.' },
  ];
  MD.bulletCss = { disc: null, circle: 'circle', square: 'square', star: "'✦  '", arrow: "'➢  '", check: "'✓  '", dash: "'–  '" };
  MD.numberCss = { dec: null, decp: 'md-dec-paren', ua: 'md-upper-alpha', la: 'md-lower-alpha', lap: 'md-lower-alpha-paren', lr: 'md-lower-roman', ur: 'md-upper-roman' };
  const MULTI_LISTS = [
    { id: 'paren', label: '1) a) i)', lines: ['1) Level 1', 'a) Level 2', 'i) Level 3'] },
    { id: 'legal', label: '1. 1.1. 1.1.1.', lines: ['1. Level 1', '1.1. Level 2', '1.1.1. Level 3'] },
    { id: 'bullets', label: '● ○ ■', lines: ['● Level 1', '○ Level 2', '■ Level 3'] },
    { id: 'arrows', label: '➢ ✓ –', lines: ['➢ Level 1', '✓ Level 2', '– Level 3'] },
  ];
  const MULTI_HEADINGS = [
    { id: 'dec', label: '1 Heading 1 · 1.1 Heading 2 · 1.1.1 Heading 3', lines: ['1 Heading 1', '1.1 Heading 2', '1.1.1 Heading 3'] },
    { id: 'article', label: 'Article I. Heading 1 · Section 1.01. Heading 2 · (a) Heading 3', lines: ['Article I. Heading 1', 'Section 1.01. Heading 2', '(a) Heading 3'] },
    { id: 'chapter', label: 'Chapter 1 Heading 1 · 1.1 Heading 2 · 1.1.1 Heading 3', lines: ['Chapter 1 Heading 1', '1.1 Heading 2', '1.1.1 Heading 3'] },
    { id: 'outline', label: 'I. Heading 1 · A. Heading 2 · 1. Heading 3 · a) Heading 4', lines: ['I. Heading 1', 'A. Heading 2', '1. Heading 3', 'a) Heading 4'] },
  ];
  function libraryMenu(anchor, title, cells, extra) {
    const panel = h('div.md-libs');
    const grid = h('div.md-lib-grid');
    for (const c of cells) {
      const b = h('button.md-lib-cell' + (c.none ? '.md-lib-none' : ''), { title: c.label }, c.none ? MD.icon('x', 18) : h('span', c.text));
      b.addEventListener('click', () => { MD.closeMenu(); MD.run(c.cmd, c.args); });
      grid.append(b);
    }
    panel.append(h('div.md-menu-header', title), grid, h('div.md-menu-sep'));
    for (const x of extra) {
      const b = h('button.md-menu-item', MD.icon(x.icon, 18), h('span.md-menu-label', x.label));
      b.addEventListener('click', () => { MD.closeMenu(); MD.run(x.cmd, x.args); });
      panel.append(b);
    }
    MD.popup(anchor, panel, { cls: 'md-libs-menu', noFocus: true });
  }
  function multilevelMenu(anchor) {
    const panel = h('div.md-libs.md-libs-wide');
    const entry = (icon, label, run) => {
      const b = h('button.md-menu-item', MD.icon(icon, 18), h('span.md-menu-label', label));
      b.addEventListener('click', () => { MD.closeMenu(); run(); });
      return b;
    };
    const grid = (items, cmd, key) => {
      const row = h('div.md-ml-grid');
      for (const m of items) {
        const b = h('button.md-ml-cell', { title: m.label }, ...m.lines.map((l) => h('span', l)));
        b.addEventListener('click', () => { MD.closeMenu(); MD.run(cmd, { [key]: m.id }); });
        row.append(b);
      }
      return row;
    };
    // 1. a multilevel list: only for the selected list
    panel.append(h('div.md-menu-header', 'Multilevel list (the selected list)'),
      entry('x', 'None', () => MD.run('format.multilevelList', { preset: 'plain' })),
      entry('plus', 'Define new multilevel list…', () => MD.run('format.multilevelDefine')),
      grid(MULTI_LISTS, 'format.multilevelList', 'preset'));
    // 2. the numbering of the headings: the whole document, starting with Heading 1
    panel.append(h('div.md-menu-sep'), h('div.md-menu-header', 'Numbering of the headings (the whole document)'),
      entry('x', 'None', () => MD.run('format.multilevel', { mode: 'none' })),
      entry('plus', 'Define new heading numbering…', () => MD.run('format.headingNumberDefine')),
      grid(MULTI_HEADINGS, 'format.multilevel', 'heading'));
    MD.popup(anchor, panel, { cls: 'md-libs-menu', noFocus: true });
  }

  function isOnNumbered() { const v = E.frontMatter().numbered; return v === true || v === 'true' || v === 'yes'; }

  // File › New: the blank documents and every template, in a menu
  async function fileNewMenu(anchor) {
    let std = [], mine = [];
    try { std = await MD.api('/api/templates'); } catch (e) { /* none */ }
    try { mine = (await MD.api('/api/user-templates')).templates || []; } catch (e) { /* none */ }
    const icon = (k) => { k = String(k || '').toLowerCase(); return k.startsWith('pres') || k.startsWith('slide') ? 'file-slides' : k.startsWith('spread') ? 'csv' : 'file-md'; };
    const blank = ['blank', 'blank-deck'].map((id) => std.find((t) => t.id === id)).filter(Boolean);
    const items = [{ header: 'Blank' }, ...blank.map((t) => ({ label: t.id === 'blank' ? 'Blank document' : 'Blank presentation', icon: icon(t.kind), run: () => MD.uiNew(t.id) }))];
    if (mine.length) items.push({ sep: true }, { header: 'My templates' }, ...mine.map((t) => ({ label: t.name, sub: t.description && t.description !== t.name ? t.description : '', icon: icon(t.kind), run: () => MD.uiNewFromUserTemplate(t.path) })));
    const rest = std.filter((t) => !blank.includes(t));
    if (rest.length) items.push({ sep: true }, { header: 'Templates' }, ...rest.map((t) => ({ label: t.name, hint: t.description, icon: icon(t.kind), run: () => MD.uiNew(t.id) })));
    items.push({ sep: true }, { label: 'More templates…', icon: 'file-plus', run: () => MD.openBackstage('new') });
    MD.menu(anchor, items);
  }
  // File › Recent: the ten files opened last, and Open Recent for the whole list
  async function fileRecentMenu(anchor) {
    let rows = [];
    try { rows = await MD.native('recent', { max: 10 }); } catch (e) { rows = (MD.app.recent || []).slice(0, 10).map((r) => ({ name: r.name, location: r.folder, path: r.path, exists: !r.missing })); }
    const items = rows.length
      ? rows.map((r) => ({ label: r.name, sub: r.location, icon: MD.fileIcon(r.name), disabled: !r.exists, hint: r.path, run: () => MD.uiOpen(r.path) }))
      : [{ label: 'No recent files yet', disabled: true }];
    items.push({ sep: true }, { label: 'Open Recent', icon: 'clock', run: () => MD.showRecentPage() });
    MD.menu(anchor, items);
  }

  function tableGrid(anchor) {
    const N = 8, M = 10;
    const label = h('div.md-menu-header', 'Insert table');
    const grid = h('div.md-tgrid');
    for (let r = 0; r < M; r++) for (let c = 0; c < N; c++) { const cell = h('div.md-tcell'); cell.dataset.r = r; cell.dataset.c = c; grid.append(cell); }
    grid.addEventListener('mouseover', (e) => {
      const t = e.target.closest('.md-tcell'); if (!t) return;
      const R = +t.dataset.r, Cc = +t.dataset.c;
      grid.querySelectorAll('.md-tcell').forEach((x) => x.classList.toggle('on', +x.dataset.r <= R && +x.dataset.c <= Cc));
      label.textContent = (Cc + 1) + ' × ' + (R + 1) + ' table';
    });
    grid.addEventListener('click', (e) => { const t = e.target.closest('.md-tcell'); if (!t) return; MD.closeMenu(); MD.run('insert.table', { rows: +t.dataset.r + 1, cols: +t.dataset.c + 1 }); });
    const more = h('div.md-menu-list',
      menuButton('Insert table…', 'table', () => MD.run('insert.tableDialog')),
      menuButton('Table from a CSV file…', 'csv', () => MD.run('insert.csv')),
      menuButton('Tidy the table at the cursor', 'table', () => MD.run('table.format')));
    MD.popup(anchor, h('div', label, grid, h('div.md-menu-sep'), more));
    return null;
  }
  // ------------------------------------------------------------------ colour picker
  // Word's colours: theme colours with lighter and darker shades, standard colours, and for
  // highlighting Word's highlighter colours plus soft ones. "Custom colors" are the user's own
  // (More colors… or a #hex code), kept in the preferences; right-click one to remove it.
  const THEME = ['#FFFFFF', '#000000', '#E7E6E6', '#44546A', '#4472C4', '#ED7D31', '#A5A5A5', '#FFC000', '#5B9BD5', '#70AD47'];
  const STANDARD = ['#C00000', '#FF0000', '#FFC000', '#FFFF00', '#92D050', '#00B050', '#00B0F0', '#0070C0', '#002060', '#7030A0'];
  const HIGHLIGHT = ['yellow', '#00FF00', '#00FFFF', '#FF00FF', '#0000FF', '#FF0000', '#000080', '#008080', '#008000', '#800080', '#800000', '#808000', '#808080', '#C0C0C0', '#000000',
    '#FFF2CC', '#E2EFDA', '#DDEBF7', '#FCE4D6', '#EDE7F6', '#FFE699', '#C6E0B4', '#BDD7EE', '#F8CBAD', '#D9D2E9'];
  const mix = (hex, to, t) => { const n = parseInt(hex.slice(1), 16), c = [n >> 16, (n >> 8) & 255, n & 255].map((v) => Math.round(v + (to - v) * t)); return '#' + c.map((v) => v.toString(16).padStart(2, '0')).join('').toUpperCase(); };
  const shades = (hex) => [hex, mix(hex, 255, 0.8), mix(hex, 255, 0.6), mix(hex, 255, 0.4), mix(hex, 0, 0.25), mix(hex, 0, 0.5)];
  const PICKERS = {
    highlight: { cmd: 'format.highlight', pref: 'highlightColor', fallback: 'yellow', none: 'No color', title: 'Highlight color' },
    fontColor: { cmd: 'format.color', pref: 'fontColor', fallback: '#C00000', none: 'Automatic', title: 'Font color' },
    shading: { cmd: 'format.shading', pref: 'shadingColor', fallback: '#E7E6E6', none: 'No color', title: 'Shading' },
    pageColor: { cmd: 'design.pageColor', pref: 'pageColor', fallback: '#FFFFFF', none: 'No color', title: 'Page color' },
  };
  // ------------------------------------------------------------------ themes, colour schemes, style sets (Design)
  /** The six colours of a theme as little bars. */
  const bars = (colors) => h('span.md-theme-bars', ...colors.map((c) => h('i', { style: { background: c } })));
  /** The gallery of slide types (New slide, Layout): grouped, searchable, with the user's own at the end. */
  /** Insert slide type: the groups of slide types stay open; the types of the chosen group open beside it, at the same height. */
  let stPanel = null;
  const closePanel = () => { if (stPanel) { stPanel.remove(); stPanel = null; } };
  function categoryMenu(anchor, sel) {
    const ST = MD.slideTypes;
    const list = h('div.md-menu-list', { role: 'menu' });
    const items = new Map();
    const open = (c) => {
      for (const [id, el] of items) el.classList.toggle('on', id === c.id);
      slidePopup(anchor, 'new', c.id, { item: items.get(c.id), menu: menuEl });
    };
    for (const c of ST.categories) {
      const first = ST.list(c.id)[0];
      const b = h('button.md-menu-item.md-st-cat', { role: 'menuitem' });
      const th = h('span.md-st-cat-thumb');
      if (first) th.innerHTML = ST.thumb(first, 30, 17);
      b.append(th, h('span.md-menu-label', c.name), h('span.md-menu-key', MD.icon('chevron-right', 12)));
      b.addEventListener('click', () => open(c));
      items.set(c.id, b);
      list.append(b);
    }
    const menuEl = MD.popup(anchor, h('div.md-st-catpop', h('div.md-menu-header', 'Insert slide type'), list), { onClose: closePanel });
    const c0 = ST.categories.find((c) => c.id === sel);
    if (c0) open(c0);
  }
  function slidePopup(anchor, mode, only, host) {
    const ST = MD.slideTypes;
    const cmd = mode === 'new' ? 'slides.new' : 'slides.layout';
    const cur = mode === 'layout' && MD.isDeck() ? MD.currentSlideClass() : null;
    const search = h('input.md-input.md-st-search', { placeholder: 'Search slide types', spellcheck: false });
    const body = h('div.md-st-body');
    const draw = () => {
      const q = search.value.trim().toLowerCase();
      body.replaceChildren();
      for (const c of ST.categories) {
        if (only && c.id !== only) continue;
        const list = ST.list(c.id).filter((t) => !q || (t.name + ' ' + c.name).toLowerCase().includes(q));
        if (!list.length) continue;
        const grid = h('div.md-st-grid');
        for (const t of list) {
          const tile = h('button.md-st-tile' + (cur !== null && t.cls === cur ? '.on' : ''), { title: t.name + (t.user ? ' (your own — right-click to replace, move or remove)' : '') });
          tile.innerHTML = ST.thumb(t, 92, 52);
          tile.append(h('span.md-st-name', t.name.replace(/^(Cover|Comparison|Process|Timeline|Grid 3×2|Grid 2×2|Big numbers?): /, '')));
          tile.addEventListener('click', () => { MD.closeMenu(); MD.run(cmd, { layout: t.id }); });
          if (t.user) tile.addEventListener('contextmenu', (e) => { e.preventDefault(); ST.menu(t.id, { x: e.clientX, y: e.clientY }, () => (host ? categoryMenu(anchor, only) : slidePopup(anchor, mode, only))); });
          grid.append(tile);
        }
        if (!only) body.append(h('div.md-menu-header', c.name));
        body.append(grid);
      }
      if (!body.children.length) body.append(h('p.md-hint', only === 'mine' ? 'No slide types of your own yet. Save a slide with “Save this slide as a slide type…” and pick this group.' : 'No slide type matches “' + search.value + '”.'));
    };
    search.addEventListener('input', draw);
    draw();
    const save = h('button.md-menu-item', h('span.md-menu-label', 'Save this slide as a slide type…'));
    save.addEventListener('click', () => { MD.closeMenu(); MD.run('slides.saveType', { group: only || undefined }); });
    const where = ST.dir ? h('p.md-hint.md-st-dir', 'Your own slide types are files in ' + ST.dir) : null;
    const title = only ? (ST.categories.find((c) => c.id === only) || {}).name : (mode === 'new' ? 'Insert slide type' : 'Slide Layout');
    const content = h('div.md-st-pop' + (only ? '.one' : ''), h('div.md-menu-header', title), only ? null : search, body, h('div.md-menu-sep'), save, where);
    if (host) {
      // beside the list of groups, level with the chosen group
      closePanel();
      const el = h('div.md-popup.md-menu.md-submenu.md-rb-popup.md-st-popup', content);
      document.getElementById('md-menu-root').append(el);
      const m = host.menu.getBoundingClientRect(), r = host.item.getBoundingClientRect(), w = el.getBoundingClientRect();
      let x = m.right + 4;
      if (x + w.width > innerWidth - 8) x = Math.max(8, m.left - w.width - 4);
      el.style.left = x + 'px';
      el.style.top = Math.max(8, Math.min(r.top - 8, innerHeight - w.height - 8)) + 'px';
      stPanel = el;
      return;
    }
    MD.popup(anchor, content, { cls: 'md-rb-popup md-st-popup' });
    if (!only) setTimeout(() => search.focus(), 30);
  }
  function themePopup(anchor) {
    const deck = MD.isDeck();
    const cur = MD.currentTheme();
    const grid = h('div.md-theme-grid');
    for (const t of MD.themes.filter((x) => !x.hidden && (deck ? x.kind === 'deck' : x.kind === 'document'))) {
      const b = h('button.md-theme-tile' + (t.id === cur ? '.on' : ''), { title: t.name },
        h('span.md-theme-preview', { style: { background: t.kind === 'deck' ? t.colors[0] : '#fff', fontFamily: t.head || '"' + t.font + '", sans-serif' } },
          h('span.md-theme-aa', { style: { color: t.kind === 'deck' ? t.colors[2] : t.dk2 || t.colors[0] } }, 'Aa'), bars(t.colors.slice(0, 6))),
        h('span.md-theme-name', t.name));
      b.addEventListener('click', () => { MD.closeMenu(); MD.run('design.theme', { id: t.id }); });
      grid.append(b);
    }
    MD.popup(anchor, h('div.md-theme-pop', h('div.md-menu-header', deck ? 'Slide themes' : 'Themes'), grid));
  }
  function colorSchemePopup(anchor) {
    const cur = E.frontMatter().colors || 'theme';
    const theme = MD.themes.find((t) => t.id === MD.currentTheme());
    const list = h('div.md-scheme-list');
    const row = (id, name, colors) => {
      const b = h('button.md-menu-item.md-scheme' + (id === cur ? '.on' : ''), { title: name }, h('span.md-scheme-bars', ...colors.map((c) => h('i', { style: { background: c } }))), h('span.md-menu-label', name));
      b.addEventListener('click', () => { MD.closeMenu(); MD.run('design.colors', { id }); });
      return b;
    };
    if (theme && theme.dk2) list.append(row('theme', 'Theme colors', [theme.dk2, '#EEEEEE', ...theme.colors]));
    for (const c of MD.colorSchemes) list.append(row(c.id, c.name, c.colors));
    MD.popup(anchor, h('div', h('div.md-menu-header', 'Colors'), list));
  }

  let pageColorAnchor = null;
  /** The colour picker of the page colour for a scope (document, page or a section). */
  /** The colour dropdown of the page colour for a dialog: `onPick('none' | '#RRGGBB')`. */
  MD.pageColorDropdown = (anchor, onPick) => colorPicker(anchor, 'pageColor', { onPick });
  MD.pageColorPicker = (scope) => colorPicker(pageColorAnchor || document.body, 'pageColor', { scope });
  function colorPicker(anchor, kind, extra) {
    const P = PICKERS[kind];
    // `extra.onPick`: the caller wants the colour (a dialog), nothing is applied to the document
    const go = (color) => (extra && extra.onPick ? extra.onPick(color) : MD.run(P.cmd, { color, ...extra }));
    const pick = (color) => { MD.closeMenu(); go(color); };
    const swatch = (c, title) => {
      const b = h('button.md-swatch', { title: title || c, style: { background: c }, dataset: { color: c } });
      b.addEventListener('click', () => pick(c));
      return b;
    };
    const current = MD.pref(P.pref) || P.fallback;
    const panel = h('div.md-colors');
    const noneBtn = h('button.md-menu-item.md-colors-none', h('span.md-swatch.md-swatch-none'), h('span.md-menu-label', P.none));
    noneBtn.addEventListener('click', () => pick('none'));
    panel.append(h('div.md-menu-header', P.title), noneBtn);
    if (kind === 'highlight') {
      panel.append(h('div.md-colors-label', 'Highlighter colors'), h('div.md-colors-grid', HIGHLIGHT.map((c) => swatch(c))));
    } else {
      const cols = THEME.map(shades);
      const grid = h('div.md-colors-grid.md-colors-theme');
      for (let r = 0; r < 6; r++) for (let c = 0; c < 10; c++) grid.append(swatch(cols[c][r], r === 0 ? cols[c][0] : cols[c][r] + (r < 4 ? ' (lighter)' : ' (darker)')));
      panel.append(h('div.md-colors-label', 'Theme colors'), grid);
    }
    panel.append(h('div.md-colors-label', 'Standard colors'), h('div.md-colors-grid', STANDARD.map((c) => swatch(c))));
    // custom colours
    const custom = h('div.md-colors-grid.md-colors-custom');
    const drawCustom = () => {
      const list = MD.pref('customColors') || [];
      custom.replaceChildren(...list.map((c) => {
        const b = swatch(c, c + ' — right-click to remove');
        b.addEventListener('contextmenu', (e) => { e.preventDefault(); MD.setPref('customColors', (MD.pref('customColors') || []).filter((x) => x !== c)); drawCustom(); });
        return b;
      }));
      if (!list.length) custom.append(h('span.md-colors-empty', 'None yet'));
    };
    const addCustom = (c) => { const list = (MD.pref('customColors') || []).filter((x) => x.toLowerCase() !== c.toLowerCase()); list.unshift(c); MD.setPref('customColors', list.slice(0, 20)); };
    drawCustom();
    const apply = (c) => { c = c.toUpperCase(); addCustom(c); go(c); };
    // custom colour: the web view of macOS and Linux has no system colour window, so Glyphra draws its own
    const more = h('button.md-menu-item', MD.icon('palette', 18), h('span.md-menu-label', 'Custom color…'));
    more.addEventListener('click', async () => {
      MD.closeMenu();
      const c = await MD.colorDialog(/^#[0-9a-f]{6}$/i.test(current) ? current : '#FF0000');
      if (c) apply(c);
    });
    // the pipette: the eyedropper of the web view where it has one, else click any colour in the window
    const pipette = h('button.md-menu-item', MD.icon('pipette', 18), h('span.md-menu-label', 'Pipette'));
    pipette.addEventListener('click', async () => {
      MD.closeMenu();
      if (window.EyeDropper) { try { apply((await new window.EyeDropper().open()).sRGBHex); return; } catch (e) { return; } }
      const c = await MD.pickColor(kind === 'fontColor');
      if (c) apply(c);
    });
    panel.append(h('div.md-colors-label', 'Custom colors'), custom, h('div.md-menu-sep'), pipette, more);
    MD.popup(anchor, panel, { cls: 'md-colors-menu', noFocus: true });
  }

  // ------------------------------------------------------------------ font and size boxes
  /** The current font family / size for the boxes: at the cursor, else the document's. */
  function fontState() {
    let st = new Map();
    try { st = E.styleAt(); } catch (e) { /* no document */ }
    const fm = (MD.doc && MD.doc.open) ? E.frontMatter() : {};
    const clean = (v) => String(v || '').replace(/\s*\(.*$/, '').trim();
    // without a style of its own the text has the look of the document: the font and size the preview really uses
    // there (a heading, code or body text), named and in points, never "Theme font"
    const base = docLook();
    const pt = (px) => String(Math.round(parseFloat(px) * 0.75 * 10) / 10).replace(/\.0$/, '');
    const own = st.get('font-size');
    return {
      family: MD.plainFontName(st.get('font-family')) || base.family,
      size: own ? own.replace(/\s*pt$/, '').replace(/px$/, (m) => m) : base.size,
      docMain: clean(fm.mainfont), docMono: clean(fm.monofont), docSize: String(fm.fontsize || '').replace(/\s*pt$/, ''), docMonoSize: String(fm.monofontsize || '').replace(/\s*pt$/, ''),
      _pt: pt,
    };
  }
  /** The font and size (points) of the kind of text at the cursor, read from the rendered document. */
  function docLook(bodyOnly) {
    const root = document.getElementById('ml-content');
    if (!root) return { family: '', size: '' };
    let el = root;
    if (!bodyOnly) try {
      const lvl = E.currentHeading();
      if (lvl) el = root.querySelector('h' + lvl) || root;
      else if (E.activeFormats().has('code')) el = root.querySelector('code') || root;
    } catch (e) { /* keep the body */ }
    let cs = getComputedStyle(el);
    if (!parseFloat(cs.fontSize)) cs = getComputedStyle(root);
    let size = Math.round(parseFloat(cs.fontSize) * 0.75 * 10) / 10;
    // a heading is larger than the body text by its own factor
    return { family: realFontName(cs.fontFamily), size: String(size).replace(/\.0$/, '') };
  }
  // The name of the font the text really has: the first of the style's fonts that is installed (or loaded)
  const fontNameCache = new Map();
  let measureCtx = null;
  function fontInstalled(name) {
    if (fontNameCache.has(name)) return fontNameCache.get(name);
    if (!measureCtx) measureCtx = document.createElement('canvas').getContext('2d');
    const w = (f) => { measureCtx.font = '72px ' + f; return measureCtx.measureText('mmmmmmmmmmlliWW').width; };
    const q = '"' + name.replace(/"/g, '') + '"';
    let declared = false; // a font the app brings itself (@font-face)
    try { document.fonts.forEach((f) => { if (f.family.replace(/["']/g, '') === name) declared = true; }); } catch (e) { /* none */ }
    const ok = declared || w(q + ', monospace') !== w('monospace') || w(q + ', serif') !== w('serif');
    fontNameCache.set(name, ok);
    return ok;
  }
  function realFontName(stack) {
    const names = String(stack || '').split(',').map((s) => s.trim().replace(/^["']|["']$/g, '')).filter(Boolean);
    const mac = /Mac/i.test(navigator.platform || navigator.userAgent);
    for (const n of names) {
      if (/^(-apple-system|BlinkMacSystemFont|system-ui|ui-sans-serif)$/i.test(n)) { if (mac) return 'SF Pro'; continue; }
      if (/^(ui-monospace|SFMono-Regular|SF Mono)$/i.test(n)) { if (mac) return 'SF Mono'; continue; }
      if (/^(sans-serif|serif|monospace|cursive|fantasy)$/i.test(n)) return n[0].toUpperCase() + n.slice(1);
      if (fontInstalled(n)) return n;
    }
    return names[0] || '';
  }
  // fontFamily / fontSize: the selection (Home); docMain / docMono / docSize: the front matter (Design)
  const BOX = {
    fontFamily: { family: true, title: 'Font', placeholder: 'Theme font', state: 'family' },
    fontSize: { family: false, title: 'Font size (points)', placeholder: '—', state: 'size' },
    docMain: { family: true, title: 'Body font of the document (mainfont)', placeholder: 'Theme font', state: 'docMain', cmd: 'design.mainfont' },
    docMono: { family: true, mono: true, title: 'Code font of the document (monofont)', placeholder: 'Theme code font', state: 'docMono', cmd: 'design.monofont' },
    docSize: { family: false, title: 'Body font size of the document (fontsize)', placeholder: 'Theme', state: 'docSize', cmd: 'design.fontsize' },
    docMonoSize: { family: false, title: 'Code font size of the document (monofontsize)', placeholder: 'Theme', state: 'docMonoSize', cmd: 'design.monosize' },
  };
  function fontBox(kind) {
    const B = BOX[kind];
    const family = B.family;
    const input = h('input.md-font-input', { spellcheck: false, autocomplete: 'off', title: B.title, placeholder: B.placeholder, dataset: { fontbox: kind } });
    const arrow = h('button.md-rb-arrow.md-font-arrow', { title: family ? 'Fonts' : 'Font sizes', tabIndex: -1 }, MD.icon('caret', 12));
    const wrap = h('div.md-font-box.md-font-box-' + (family ? 'family' : 'size'), input, arrow);
    let typed = false;
    const apply = (v) => {
      typed = false; MD.closeMenu();
      if (B.cmd) MD.run(B.cmd, { value: v });
      else MD.run(family ? 'format.fontFamily' : 'format.fontSize', family ? { family: v } : { size: v });
    };
    const open = (filter) => (family ? fontList(wrap, filter, apply, B.mono) : sizeList(wrap, apply, B.state));
    arrow.addEventListener('mousedown', (e) => e.preventDefault());
    arrow.addEventListener('click', () => { input.focus(); open(''); });
    input.addEventListener('focus', () => input.select());
    input.addEventListener('input', () => { typed = true; if (family) open(input.value); });
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') { e.preventDefault(); const sel = document.querySelector('.md-font-menu .md-font-item.sel'); apply(sel && typed && family ? sel.dataset.family : input.value.trim()); }
      else if (e.key === 'Escape') { e.preventDefault(); typed = false; MD.closeMenu(); refreshFontBoxes(true); E.focus(); }
      else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        if (!document.querySelector('.md-font-menu')) { open(family && typed ? input.value : ''); return; }
        const items = [...document.querySelectorAll('.md-font-menu .md-font-item')];
        let i = items.findIndex((x) => x.classList.contains('sel'));
        i = Math.max(0, Math.min(items.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)));
        items.forEach((x, j) => x.classList.toggle('sel', j === i));
        items[i] && items[i].scrollIntoView({ block: 'nearest' });
        if (items[i]) { input.value = items[i].dataset.family ?? items[i].dataset.size; typed = true; }
      }
    });
    input.addEventListener('blur', () => setTimeout(() => { if (document.activeElement !== input) { typed = false; refreshFontBoxes(true); } }, 200));
    return wrap;
  }
  async function fontList(anchor, filter, apply, mono) {
    let fonts = await MD.fonts();
    // code fonts: fixed-width fonts first, then sans-serif fonts
    if (mono) fonts = fonts.filter((f) => f.mono);
    const q = (filter || '').trim().toLowerCase();
    const recent = mono ? [] : (MD.pref('recentFonts') || []).filter((f) => !q || f.toLowerCase().includes(q));
    const all = fonts.filter((f) => !q || f.family.toLowerCase().includes(q));
    const iconOf = (fam) => { const f = fonts.find((x) => x.family === fam); return f && f.icon ? f.icon : 'Aa'; };
    const item = (fam, sub) => {
      const st = { fontFamily: fam ? '"' + fam + '", system-ui' : null };
      const b = h('button.md-menu-item.md-font-item', { dataset: { family: fam }, title: fam },
        h('span.md-font-icon', { style: st }, fam ? iconOf(fam) : 'Aa'),
        h('span.md-font-sample', { style: st }, fam || 'Theme font'), sub ? h('small', sub) : null);
      b.addEventListener('mousedown', (e) => e.preventDefault());
      b.addEventListener('click', () => apply(fam));
      return b;
    };
    const list = h('div.md-menu-list.md-font-list');
    if (!q) list.append(item('', mono ? 'the theme’s code font' : 'the document’s font'));
    if (recent.length) list.append(h('div.md-menu-header', 'Recently used'), ...recent.map((f) => item(f)));
    const header = (t) => h('div.md-menu-header', t);
    if (!all.length) list.append(header(fonts.length ? 'No font matches “' + filter + '”' : 'Loading fonts…'));
    else if (mono) {
      list.append(header('Fixed width (' + all.length + ')'), ...all.map((f) => item(f.family)));
    } else {
      list.append(header('All fonts (' + all.length + ')'));
      for (const f of all) list.append(item(f.family, f.mono ? 'fixed width' : ''));
    }
    const first = list.querySelector('.md-font-item');
    if (first && q) first.classList.add('sel');
    MD.popup(anchor, list, { cls: 'md-font-menu', noFocus: true });
  }
  function sizeList(anchor, apply, state) {
    const list = h('div.md-menu-list.md-font-list.md-size-list');
    const cur = fontState()[state || 'size'];
    const item = (v, label) => {
      const b = h('button.md-menu-item.md-font-item' + (String(v) === cur ? '.sel' : ''), { dataset: { size: v } }, h('span.md-menu-label', label || String(v)));
      b.addEventListener('mousedown', (e) => e.preventDefault());
      b.addEventListener('click', () => apply(v === '' ? '' : v + 'pt'));
      return b;
    };
    list.append(item('', 'Theme size'), ...MD.fontSizes.map((v) => item(v)));
    MD.popup(anchor, list, { cls: 'md-font-menu md-size-menu', noFocus: true });
    list.querySelector('.sel')?.scrollIntoView({ block: 'center' });
  }
  /** Shows the font and size at the cursor in the boxes (not while one is being typed in). */
  function refreshFontBoxes(force) {
    const boxes = document.querySelectorAll('#md-ribbon [data-fontbox], .md-rb-popup [data-fontbox]');
    if (!boxes.length) return;
    const fs = fontState();
    for (const b of boxes) {
      if (!force && document.activeElement === b) continue;
      const B = BOX[b.dataset.fontbox];
      b.value = fs[B.state] || '';
      if (B.family) b.style.fontFamily = b.value ? '"' + b.value + '", system-ui' : '';
    }
    // the boxes of the document's own fonts say what the theme gives when nothing is set: the font and size of the result
    const look = docLook(true);
    const code = document.querySelector('#ml-content code');
    const mono = code ? getComputedStyle(code) : null;
    for (const b of document.querySelectorAll('#md-ribbon [data-fontbox^="doc"], .md-rb-popup [data-fontbox^="doc"]')) {
      const k = b.dataset.fontbox;
      if (b.value) continue;
      if (k === 'docMain' && look.family) b.placeholder = look.family;
      else if (k === 'docSize' && look.size) b.placeholder = look.size;
      else if (k === 'docMono' && mono) b.placeholder = realFontName(mono.fontFamily);
      else if (k === 'docMonoSize' && mono) b.placeholder = String(Math.round(parseFloat(mono.fontSize) * 0.75 * 10) / 10).replace(/\.0$/, '');
    }
    const hl = document.querySelector('#md-ribbon [data-cmd="format.highlight"]');
    if (hl) hl.style.setProperty('--swatch', MD.pref('highlightColor') || 'yellow');
    const fc = document.querySelector('#md-ribbon [data-cmd="format.color"]');
    if (fc) fc.style.setProperty('--swatch', MD.pref('fontColor') || '#C00000');
  }
  MD.refreshFontBoxes = refreshFontBoxes;

  function menuButton(label, icon, run) {
    const b = h('button.md-menu-item', h('span.md-menu-check'), MD.icon(icon, 18), h('span.md-menu-label', label), h('span.md-menu-key'));
    b.addEventListener('click', () => { MD.closeMenu(); run(); });
    return b;
  }

  // ------------------------------------------------------------------ layout
  const L = (cmd, extra) => Object.assign({ cmd, size: 'large' }, extra || {});
  const s = (cmd, extra) => Object.assign({ cmd, size: 'small' }, extra || {});
  const i = (cmd, extra) => Object.assign({ cmd, size: 'icon' }, extra || {});
  const TABS = [
    { id: 'home', label: 'Home', groups: [
      { label: 'Clipboard', cls: 'md-grp-clipboard', items: [{ rows: [[s('edit.cut'), s('edit.copy')], [s('edit.paste'), s('format.clear', { label: 'Clear style' })]] }] },
      { label: 'Font', items: [{ rows: [
        [{ widget: 'fontFamily' }, { widget: 'fontSize' }, i('format.grow'), i('format.shrink'), i('format.case', { menu: 'case', dropOnly: true })],
        [i('format.bold'), i('format.italic'), i('format.underline'), i('format.strike'), i('format.code'), i('format.sub'), i('format.sup'), i('format.badge', { menu: 'badges', dropOnly: true }), i('format.highlight', { menu: 'highlight' }), i('format.color', { menu: 'fontColor' })]] }] },
      { label: 'Paragraph', items: [{ rows: [
        [i('format.bullets', { menu: 'bullets' }), i('format.numbering', { menu: 'numbering' }), i('format.multilevel', { menu: 'multilevel', dropOnly: true }), i('format.outdent'), i('format.indent')],
        [i('format.align', { menu: 'align', dropOnly: true, icon: 'align-left', tip: 'Alignment' }), i('format.shading', { menu: 'shading', dropOnly: true }), i('format.quote'), i('insert.hr'), i('insert.callout', { menu: 'callout' }), i('insert.code', { menu: 'codeBlock', args: { lang: 'text' } })]] }] },
      { label: 'Styles', items: [{ gallery: 'styles' }] },
      { label: 'Editing', items: [L('edit.findReplace')] },
    ] },
    { id: 'insert', label: 'Insert', groups: [
      { label: 'Pages', items: [L('insert.pagebreak', { label: 'Page break' })] },
      { label: 'Tables', items: [L('insert.table', { menu: 'table', dropOnly: true })] },
      { label: 'Illustrations', items: [L('insert.picture', { label: 'Image', menu: 'image', dropOnly: true }), L('insert.diagram', { menu: 'diagram' }), L('insert.chart', { menu: 'chart' }), L('insert.smartart', { menu: 'smartart' }), { col: [s('insert.video', { label: 'Media', menu: 'media', dropOnly: true }), s('insert.molecule', { label: 'Chemistry', menu: 'chem', dropOnly: true }), s('insert.import', { label: 'Include file', menu: 'include' })] }] },
      { label: 'Links', items: [L('insert.link'), { col: [s('insert.footnote'), s('insert.details', { label: 'Collapsible' })] }] },
      { label: 'Blocks', items: [L('insert.callout', { menu: 'callout' }), L('insert.code', { menu: 'code' }), L('insert.math', { menu: 'math' })] },
      { label: 'Text', items: [{ col: [s('insert.date', { menu: 'date', dropOnly: true }), s('insert.emoji'), s('insert.symbol')] }] },
    ] },
    { id: 'design', label: 'Design', groups: [
      { label: 'Pages', items: [L('design.pages', { label: 'Pages', icon: 'cover', menu: 'pages', dropOnly: true })] },
      { label: 'Themes and Styles', items: [L('design.themes', { label: 'Themes', menu: 'themes', dropOnly: true }), { gallery: 'styleSets' }] },
      { label: 'Page background', items: [L('design.pageColor', { menu: 'pageColor', dropOnly: true, label: 'Color' }), L('design.watermark', { menu: 'watermark', dropOnly: true })] },
      { label: 'Layout', items: [L('design.headerFooter', { menu: 'headerFooter', dropOnly: true, label: 'Header & Footer' }), { col: [s('design.paper', { menu: 'paper', dropOnly: true, label: 'Size' }), s('design.orientation', { menu: 'orientation', dropOnly: true }), s('design.margins', { menu: 'margins', dropOnly: true })] }] },
    ] },
    { id: 'slides', label: 'Slides', groups: [
      { label: 'Slides', items: [L('slides.new', { label: 'New slide' }), L('slides.layout', { label: 'Insert slide type', tip: 'Insert slide type', menu: 'layout', dropOnly: true }), { col: [s('slides.duplicate'), s('slides.delete'), s('slides.notes')] }, { col: [s('slides.up'), s('slides.down'), s('slides.background', { label: 'Background' })] }] },
      { label: 'Slide themes', items: [{ gallery: 'deckThemes' }] },
      { label: 'Start slide show', items: [L('slides.present'), L('slides.presentCurrent')] },
      { label: 'Outline', items: [L('slides.fromHeadings')] },
    ] },
    { id: 'references', label: 'References', groups: [
      { label: 'Table of Contents', items: [L('ref.toc', { label: 'Table of Contents', menu: 'toc', dropOnly: true }), { col: [s('ref.tocText', { label: 'Add Text', menu: 'addText', dropOnly: true }), s('ref.tocUpdate', { label: 'Update Table', menu: 'updateToc', dropOnly: true }), s('ref.tocDelete', { label: 'Delete Table' })] }] },
      { label: 'Table of Figures', items: [L('ref.caption', { label: 'Caption' }), { col: [s('ref.tof', { label: 'Insert Table of Figures' }), s('ref.tofUpdate', { label: 'Update Table of Figures' }), s('ref.tofDelete', { label: 'Delete Table of Figures' })] }] },
      { label: 'Table of Authorities', items: [L('ref.toaMark', { label: 'Mark' }), { col: [s('ref.toa', { label: 'Insert Table of Authorities' }), s('ref.toaUpdate', { label: 'Update Table of Authorities' }), s('ref.toaDelete', { label: 'Delete Table of Authorities' })] }] },
      { label: 'Footnote and Endnote', items: [L('insert.footnote', { label: 'Footnote', menu: 'footnote', dropOnly: true }), L('ref.endnote', { label: 'Endnote', menu: 'endnote', dropOnly: true }), L('ref.noteOptions', { label: 'Note options' }), L('ref.crossref', { label: 'Cross-reference' })] },
      { label: 'Citations', items: [{ col: [s('ref.insertCitation', { label: 'Insert citation', menu: 'cite', dropOnly: true }), s('ref.citations', { label: 'Citations' })] }, { col: [s('ref.style', { label: 'Style', menu: 'style', dropOnly: true }), s('ref.bibliography', { label: 'Bibliography' })] }] },
    ] },
    { id: 'review', label: 'Review', groups: [
      { label: 'Proofing', items: [L('review.spelling', { label: 'Spelling' }), L('review.wordcount')] },
      { label: 'Accessibility', items: [L('review.accessibility')] },
      { label: 'Structure', items: [L('review.outline'), { col: [s('table.format'), s('edit.goto')] }] },
    ] },
    { id: 'view', label: 'View', groups: [
      { label: 'Views', items: [L('view.write'), L('view.split'), L('view.read'), L('view.page'), L('view.booklet'), L('view.slides'), L('view.notes'), L('slides.present', { label: 'Present', menu: 'present' })] },
      { label: 'Show', items: [{ col: [s('view.nav'), s('view.lineNumbers'), s('view.wrap')] }, { col: [s('view.sync'), s('review.spelling', { label: 'Spelling' }), s('view.focus', { label: 'Focus mode' })] }] },
      { label: 'Zoom', items: [L('view.zoomReset'), { col: [s('view.zoomIn'), s('view.zoomOut'), s('view.pageWidth')] }] },
      { label: 'Interface', items: [{ col: [s('view.light'), s('view.dark'), s('view.system')] }, L('view.darkPage')] },
      { label: 'Preview', items: [{ col: [s('view.refresh'), s('view.mathEngine'), s('view.runCode')] }] },
      { label: 'Window', items: [{ col: [s('view.ribbon'), s('help.shortcuts'), s('help.search')] }] },
    ] },
    { id: 'table', label: 'Table', contextual: true, groups: [
      { label: 'Rows & columns', items: [L('table.addRow'), L('table.addCol'), L('table.delRow')] },
      { label: 'Format', items: [L('table.format')] },
    ] },
  ];
  MD.ribbonTabs = TABS;

  // File: with a document open it is a ribbon tab of its own (outside the tab list); without a
  // document the full-screen File view is what there is
  const FL = (cmd, extra) => Object.assign({ cmd, size: 'large' }, extra);
  const FILE_TAB = { id: 'file', label: 'File', groups: [
    { label: 'Glyphra', items: [FL('file.home')] },
    { label: 'Open', items: [FL('file.new'), FL('file.open'), FL('file.recent', { label: 'Open recent', menu: 'fileRecent', dropOnly: true })] },
    { label: 'Save', items: [FL('file.save'), FL('file.saveAs')] },
    { label: 'Export', items: [FL('file.export'), FL('file.printPage')] },
    { label: 'Document', items: [FL('file.info'), FL('file.close')] },
  ] };

  // ------------------------------------------------------------------ rendering
  const ribbon = document.getElementById('md-ribbon');
  const tabsEl = document.getElementById('md-tabs');
  let current = 'home';
  let peek = false;

  function button(it) {
    const c = MD.command(it.cmd);
    if (!c) { console.warn('ribbon: no command', it.cmd); return null; }
    const label = it.label || c.label;
    const tip = (it.tip || c.label + (c.key ? ' (' + MD.keyLabel(c.key) + ')' : '')).replace(/…$/, '');
    const b = h('button.md-rb.md-rb-' + it.size, { title: tip, dataset: { cmd: it.cmd } });
    if (it.args) b.dataset.args = JSON.stringify(it.args);
    const iconSize = it.size === 'large' ? 30 : 18;
    const icon = it.icon || c.icon;
    if (it.size === 'large') b.append(MD.icon(icon, iconSize), h('span.md-rb-label', label, it.menu ? h('span.md-caret', MD.icon('caret', 12)) : null));
    else if (it.size === 'small') { b.append(MD.icon(icon, iconSize), h('span.md-rb-label', label)); if (it.menu) b.append(h('span.md-caret', MD.icon('caret', 12))); }
    else { b.append(MD.icon(icon, iconSize)); if (it.menu && it.dropOnly) { b.append(h('span.md-caret', MD.icon('caret', 10))); b.classList.add('md-rb-dd'); } }
    if (it.menu && it.dropOnly) {
      b.dataset.menu = it.menu;
      return b;
    }
    if (it.menu) {
      // split button: the main part runs the command, the arrow opens the menu
      const wrap = h('div.md-split-btn.md-split-' + it.size);
      const arrow = h('button.md-rb-arrow', { title: label + ' options', dataset: { menu: it.menu } }, MD.icon('caret', 12));
      if (it.size === 'large') b.querySelector('.md-caret')?.remove();
      wrap.append(b, arrow);
      return wrap;
    }
    return b;
  }

  const styleSig = () => { const fm = E.frontMatter(); return [MD.currentTheme(), fm.colors || '', (fm.styles || '').toLowerCase()].join('|'); };
  /** The style set tiles show the look of the theme, colours and fonts the document has now. */
  function refreshStyleTiles() {
    const sg = ribbon.querySelector('.md-gallery-styleSets');
    if (!sg || sg.dataset.sig === styleSig()) return;
    sg.dataset.sig = styleSig();
    sg.querySelectorAll('.md-sty-tile').forEach((t) => t.remove());
    for (const st of MD.styleSets.filter((x) => !x.hidden)) sg._more.before(styleTile(st));
    fitRibbon();
  }
  function styleTile(st) {
    const theme = 'theme-' + (MD.themes.some((t) => t.id === MD.currentTheme() && t.kind === 'document') ? MD.currentTheme() : 'office');
    const fm = E.frontMatter();
    const pal = fm.colors ? ' pal-' + fm.colors : '';
    const on = (fm.styles || 'default').toLowerCase() === st.id;
    return h('button.md-sty-tile' + (on ? '.on' : ''), { dataset: { cmd: 'design.styles', args: JSON.stringify({ id: st.id }) }, title: st.name + ' style set' },
      h('div.markdown-body.md-sty-sample.' + theme + pal + (st.id === 'default' ? '' : '.style-' + st.id), h('div.ml-title', 'Title'), h('h1', 'Heading 1'), h('p', 'Body text in this style set looks like this.')));
  }

  function gallery(kind) {
    const g = h('div.md-gallery.md-gallery-' + kind, { dataset: { gallery: kind } });
    if (kind !== 'styles') g.addEventListener('wheel', (e) => { if (e.deltaY && !e.deltaX) { g.scrollLeft += e.deltaY; e.preventDefault(); } }, { passive: false });
    if (kind === 'styles') {
      const styles = [['format.normal', 'Normal', 'p'], ['format.h1', 'Heading 1', 'h1'], ['format.h2', 'Heading 2', 'h2'], ['format.h3', 'Heading 3', 'h3'], ['format.h4', 'Heading 4', 'h4'], ['format.h5', 'Heading 5', 'h5'], ['format.h6', 'Heading 6', 'h6'], ['format.code', 'Code', 'c'], ['format.quote', 'Quote', 'q'], ['format.title', 'Title', 'title'], ['format.subtitle', 'Subtitle', 'sub']];
      const more = h('button.md-style-more', { title: 'More styles', hidden: true }, MD.icon('caret', 14));
      g._more = more;
      more.addEventListener('click', () => {
        const hidden = [...g.querySelectorAll('.md-style-tile')].filter((t) => t.hidden).map((t) => t.dataset.cmd);
        // each hidden style with its sample, as in the gallery
        const list = h('div.md-menu-list.md-style-list', styles.filter(([cmd]) => hidden.includes(cmd)).map(([cmd, name, tag]) => {
          const on = !!(MD.command(cmd).checked && MD.command(cmd).checked());
          const b = h('button.md-menu-item.md-style-item.md-st-' + tag + (on ? '.on' : ''), { title: name }, h('span.md-style-sample', tag === 'c' ? 'AaBb' : 'AaBbCc'), h('span.md-style-name', name));
          b.addEventListener('mousedown', (e) => e.preventDefault());
          b.addEventListener('click', () => { MD.closeMenu(); MD.run(cmd); });
          return b;
        }));
        MD.popup(more, list, { noFocus: true });
      });
      for (const [cmd, name, tag] of styles) g.append(h('button.md-style-tile.md-st-' + tag, { dataset: { cmd }, title: name + (MD.command(cmd).key ? ' (' + MD.keyLabel(MD.command(cmd).key) + ')' : '') }, h('span.md-style-sample', tag === 'c' ? 'AaBb' : 'AaBbCc'), h('span.md-style-name', name)));
      g.append(more);
    } else if (kind === 'styleSets') {
      // the built-in style sets (Title, Heading 1 and body text in the colours of the document); the rest are behind the arrow
      g.dataset.sig = styleSig();
      for (const st of MD.styleSets.filter((x) => !x.hidden)) g.append(styleTile(st));
      const more = h('button.md-style-more', { title: 'More style sets' }, MD.icon('caret', 14));
      g._more = more;
      more.addEventListener('click', () => {
        const cur = MD.styleSets.find((x) => x.id === ((E.frontMatter().styles || 'default').toLowerCase())) || MD.styleSets[0];
        const grid = h('div.md-sty-grid', MD.styleSets.filter((x) => !x.hidden).map(styleTile));
        const reset = h('button.md-menu-item', { dataset: { cmd: 'design.styles', args: JSON.stringify({ id: 'default' }) } }, h('span.md-menu-label', 'Reset to the Default Style Set'));
        MD.popup(more, h('div.md-sty-pop', h('div.md-menu-header', 'This Document'), h('div.md-sty-grid', styleTile(cur)), h('div.md-menu-header', 'Built-In'), grid, reset), { cls: 'md-rb-popup md-sty-popup', noFocus: true });
      });
      g.append(more);
    } else if (kind === 'themes' || kind === 'deckThemes') {
      const list = MD.themes.filter((t) => !t.hidden && (kind === 'themes' ? t.kind === 'document' : t.kind === 'deck'));
      for (const t of list) {
        const tile = h('button.md-theme-tile', { dataset: { cmd: 'design.theme', args: JSON.stringify({ id: t.id }) }, title: t.name + ' theme' },
          h('span.md-theme-preview.theme-swatch-' + t.id, { style: { background: t.kind === 'deck' ? t.colors[0] : '#fff', fontFamily: '"' + t.font + '", sans-serif' } },
            h('span.md-theme-aa', { style: { color: t.kind === 'deck' ? t.colors[2] : t.colors[0] } }, 'Aa'),
            h('span.md-theme-bars', ...t.colors.map((c) => h('i', { style: { background: c } })))),
          h('span.md-theme-name', t.name));
        g.append(tile);
      }
      if (kind === 'deckThemes') {
        // the themes that fit; the rest are behind the arrow
        const more = h('button.md-style-more', { title: 'More slide themes', hidden: true }, MD.icon('caret', 14));
        g._more = more;
        more.addEventListener('click', () => themePopup(more));
        g.append(more);
      }
    }
    return g;
  }

  // The Styles gallery shows the styles that fit; the rest are in the list after them
  function fitStyles() {
    for (const g of ribbon.querySelectorAll('.md-gallery-styles, .md-gallery-deckThemes')) {
      const tiles = [...g.querySelectorAll('.md-style-tile, .md-theme-tile')], more = g._more;
      tiles.forEach((t) => { t.hidden = false; });
      more.hidden = true;
      if (g.scrollWidth <= g.clientWidth + 1) continue;
      more.hidden = false;
      const room = g.clientWidth - more.offsetWidth - 8;
      let used = 0;
      for (const t of tiles) { used += t.offsetWidth + 4; t.hidden = used > room; }
    }
  }
  addEventListener('resize', fitStyles);

  /** What a group holds, built from its description. */
  function buildContent(grp) {
    const content = h('div.md-rb-content');
    for (const it of grp.items) {
      if (it.gallery) content.append(gallery(it.gallery));
      else if (it.col) content.append(h('div.md-rb-col', it.col.map(button)));
      else if (it.rows) content.append(h('div.md-rb-rows', it.rows.map((r) => h('div.md-rb-row', r.map((x) => (x.widget ? fontBox(x.widget) : button(x)))))));
      else if (it.widget === 'docFonts') content.append(h('div.md-docfonts',
        ...[['Body font', 'docMain'], ['Body size', 'docSize'], ['Code font', 'docMono'], ['Code size', 'docMonoSize']].map(([l, k]) => h('label.md-docfonts-line', h('span', l), fontBox(k)))));
      else content.append(button(it));
    }
    return content;
  }
  /** The icon of a group that is shrunk to one button: its first command's. */
  function groupIcon(grp) {
    for (const it of grp.items) {
      const first = it.col ? it.col[0] : it.rows ? it.rows[0] && it.rows[0][0] : it;
      if (first && first.cmd) return first.icon || (MD.command(first.cmd) && MD.command(first.cmd).icon) || 'more';
      if (it.gallery) return it.gallery === 'styleSets' || it.gallery === 'styles' ? 'heading' : 'palette';
    }
    return 'more';
  }
  let groups = [];

  /**
   * Fits the ribbon to the window. A gallery of style sets grows as far as there is room (down to 3 sets); then
   * the groups, last first, shrink to one button with a drop-down; then the gallery shrinks further.
   * Nothing is ever cut off.
   */
  function fitRibbon() {
    const body = ribbon.querySelector('.md-rb-body');
    if (!body || !ribbon.clientWidth) return;
    for (const g of groups) if (g.collapsed) { g.btn.replaceWith(g.full); g.el.classList.remove('md-rb-collapsed'); g.collapsed = false; }
    const sg = ribbon.querySelector('.md-gallery-styleSets');
    const tiles = sg ? [...sg.querySelectorAll('.md-sty-tile')] : [];
    const setN = (n) => tiles.forEach((t, i) => { t.hidden = i >= n; });
    const over = () => ribbon.scrollWidth > ribbon.clientWidth + 1;
    let n = tiles.length;
    setN(n);
    while (sg && over() && n > 3) setN(--n);
    const collapse = (g) => {
      const btn = h('button.md-rb.md-rb-large.md-rb-collapse', { title: g.grp.label, dataset: { collapse: String(groups.indexOf(g)) } },
        MD.icon(groupIcon(g.grp), 30), h('span.md-rb-label', g.grp.label, h('span.md-caret', MD.icon('caret', 12))));
      g.full.replaceWith(btn);
      g.btn = btn; g.collapsed = true; g.el.classList.add('md-rb-collapsed');
      MDIcons.fill(btn);
    };
    const withGallery = (g) => g.full.querySelector('.md-gallery-styleSets');
    for (const g of [...groups].reverse()) { if (!over()) break; if (!withGallery(g)) collapse(g); }
    while (sg && over() && n > 1) setN(--n);
    // the room the shrunk groups left is for more style sets again
    while (sg && !over() && n < tiles.length) { setN(n + 1); if (over()) { setN(n); break; } n++; }
    if (over()) for (const g of [...groups].reverse()) { if (!over()) break; if (!g.collapsed) collapse(g); }
    refresh();
  }
  let fitTimer = 0;
  addEventListener('resize', () => { cancelAnimationFrame(fitTimer); fitTimer = requestAnimationFrame(fitRibbon); });

  function renderTab(id) {
    const tab = id === 'file' ? FILE_TAB : (TABS.find((t) => t.id === id) || TABS[0]);
    const body = h('div.md-rb-body');
    groups = [];
    for (const grp of tab.groups) {
      if (grp.embeddedOnly && !document.documentElement.classList.contains('md-embedded')) continue;
      const full = buildContent(grp);
      const el = h('div.md-rb-group' + (grp.cls ? '.' + grp.cls : ''), full, h('div.md-rb-glabel', grp.label));
      groups.push({ grp, el, full, collapsed: false });
      body.append(el);
    }
    ribbon.replaceChildren(body);
    MDIcons.fill(ribbon);
    fitStyles();
    refresh();
    fitRibbon();
    fitStyles();
  }

  /** Tabs that do not fit the kind of file in focus: Slides only for a presentation, Design not for a spreadsheet. */
  function tabOff(id) {
    if (!(MD.doc && MD.doc.open)) return false;
    const m = /\.([a-z0-9]+)$/i.exec(MD.doc.name || MD.doc.path || '');
    const ext = m ? m[1].toLowerCase() : '';
    // by the kind of file: standard markdown has both tabs, a document or a spreadsheet no Slides, a presentation no Design
    if (ext === 'md' || ext === 'mdt') return false;
    let kind = { mdd: 'doc', mtd: 'doc', mds: 'sheet', mts: 'sheet', mdp: 'deck', mtp: 'deck' }[ext];
    if (!kind) { const fam = MD.family(); kind = fam === 'presentation' ? 'deck' : fam === 'spreadsheet' ? 'sheet' : 'doc'; }
    return (id === 'slides' && kind !== 'deck') || (id === 'design' && kind === 'deck');
  }
  function renderTabs() {
    tabsEl.replaceChildren(...TABS.filter((t) => !t.contextual || contextualVisible(t)).map((t) =>
      h('button.md-tab', { role: 'tab', disabled: tabOff(t.id), class: (t.id === current ? 'on' : '') + (t.contextual ? ' md-tab-ctx' : '') + (tabOff(t.id) ? ' md-tab-off' : ''), dataset: { tab: t.id } }, t.label)));
  }
  function contextualVisible(t) { return t.id === 'table' && tableActive; }
  let tableActive = false;

  MD.selectTab = (id) => {
    current = id;
    if (MD.hideRecentPage) MD.hideRecentPage();
    const ft = document.getElementById('md-file-tab');
    if (ft) ft.classList.toggle('on', id === 'file');
    renderTabs();
    renderTab(id);
    if (MD.pref && MD.pref('ribbonCollapsed')) { peek = true; document.body.classList.add('md-ribbon-peek'); }
  };
  MD.currentTab = () => current;

  tabsEl.addEventListener('click', (e) => {
    const b = e.target.closest('[data-tab]');
    if (!b || b.disabled) return;
    if (MD.backstageOpen()) MD.closeBackstage();
    MD.selectTab(b.dataset.tab);
  });
  tabsEl.addEventListener('dblclick', (e) => { if (e.target.closest('[data-tab]')) MD.run('view.ribbon'); });

  // clicks on anything with data-cmd (ribbon, status bar, backstage)
  document.addEventListener('click', (e) => {
    const arrow = e.target.closest('[data-menu]');
    if (arrow && (arrow.classList.contains('md-rb-arrow') || arrow.classList.contains('md-rb'))) {
      e.preventDefault();
      const m = menus[arrow.dataset.menu];
      if (m) { const items = m(arrow); if (items) MD.menu(arrow, items); }
      return;
    }
    const col = e.target.closest('[data-collapse]');
    if (col) {
      // a group shrunk to one button: its items in a popup
      const g = groups[+col.dataset.collapse];
      const pop = h('div.md-rb-content.md-rb-pop', ...buildContent(g.grp).childNodes);
      MD.popup(col, pop, { cls: 'md-rb-popup', noFocus: true });
      refresh();
      return;
    }
    const el = e.target.closest('[data-cmd]');
    if (!el || el.disabled) return;
    if (el.closest('.md-menu') && !el.closest('.md-rb-popup')) return; // menus handle their own clicks
    e.preventDefault();
    const args = el.dataset.args ? JSON.parse(el.dataset.args) : undefined;
    const withAnchor = args ? Object.assign({ anchor: el }, args) : { anchor: el };
    const fromPopup = !!el.closest('.md-rb-popup');
    MD.run(el.dataset.cmd, el.dataset.args ? withAnchor : (['insert.emoji', 'insert.symbol', 'slides.background', 'insert.date'].includes(el.dataset.cmd) ? { anchor: el } : undefined));
    if (fromPopup) setTimeout(() => { if (document.querySelector('.md-rb-popup')) MD.closeMenu(); }, 150);
    if (peek && el.closest('#md-ribbon')) { peek = false; document.body.classList.remove('md-ribbon-peek'); }
  });
  document.addEventListener('mousedown', (e) => {
    if (peek && !e.target.closest('#md-top') && !e.target.closest('.md-menu')) { peek = false; document.body.classList.remove('md-ribbon-peek'); }
  });

  // ------------------------------------------------------------------ state (checked / enabled)
  let refreshTimer = null;
  function refresh() {
    MD.updateFormatState();
    const wasTable = tableActive;
    tableActive = E.inTable();
    const offNow = [...tabsEl.querySelectorAll('.md-tab-off')].map((b) => b.dataset.tab).join();
    const offWant = TABS.filter((t) => tabOff(t.id)).map((t) => t.id).join();
    if (wasTable !== tableActive || offNow !== offWant) {
      renderTabs();
      if (!tableActive && current === 'table') MD.selectTab('home');
      else if (tabOff(current) && ML.lastState) MD.selectTab('home');
    }
    const deck = MD.isDeck();
    for (const el of document.querySelectorAll('#md-ribbon [data-cmd], .md-rb-popup [data-cmd], #md-status [data-cmd], #md-tabstrip [data-cmd]')) {
      const c = MD.command(el.dataset.cmd);
      if (!c) continue;
      // some commands exist for documents only (pages, booklet) or for presentations only (slides, present)
      if (c.only) (el.closest('.md-split-btn') || el).hidden = (c.only === 'deck') !== deck;
      const args = el.dataset.args ? JSON.parse(el.dataset.args) : undefined;
      if (c.checked) { el.classList.toggle('on', !!c.checked(args)); if (el.getAttribute('role') === 'switch') el.setAttribute('aria-checked', c.checked(args) ? 'true' : 'false'); }
      if (c.enabled) el.disabled = !c.enabled();
    }
    refreshFontBoxes();
    refreshStyleTiles();
  }
  // the ribbon follows the rendered document: theme, colours, fonts
  {
    const content = document.getElementById('ml-content');
    let t = 0;
    const later = () => { clearTimeout(t); t = setTimeout(() => { try { refreshStyleTiles(); refreshFontBoxes(); } catch (e) { /* no ribbon yet */ } }, 120); };
    if (content) new MutationObserver(later).observe(content, { childList: true, subtree: true, attributes: true, attributeFilter: ['class', 'style'] });
  }
  MD.refreshRibbon = () => { clearTimeout(refreshTimer); refreshTimer = setTimeout(() => { try { MD.syncViews && MD.syncViews(); } catch (e) { /* no document yet */ } refresh(); }, 60); };

  // ------------------------------------------------------------------ command search (Alt+Q)
  const search = document.getElementById('md-search');
  const results = document.getElementById('md-search-results');
  let hits = [];
  let sel = 0;
  function score(c, q) {
    const label = c.label.toLowerCase(), kw = (c.keywords || '').toLowerCase(), id = c.id.toLowerCase();
    if (label.startsWith(q)) return 3;
    if (label.split(/\s+/).some((w) => w.startsWith(q))) return 2.5;
    if (label.includes(q)) return 2;
    if (q.split(/\s+/).every((w) => label.includes(w) || kw.includes(w) || id.includes(w))) return 1;
    return 0;
  }
  function showResults() {
    const q = search.value.trim().toLowerCase();
    if (!q) { results.hidden = true; return; }
    hits = [...MD.commands.values()].filter((c) => !c.hidden).map((c) => [c, score(c, q)]).filter(([, s]) => s > 0).sort((a, b) => b[1] - a[1]).slice(0, 12).map(([c]) => c);
    // templates too
    sel = 0;
    results.replaceChildren(...hits.map((c, i) => h('button.md-menu-item' + (i === sel ? '.sel' : ''), { dataset: { i } }, h('span.md-menu-check'), MD.icon(c.icon, 18), h('span.md-menu-label', c.label), h('span.md-menu-key', MD.keyLabel(c.key || '')))));
    if (!hits.length) results.replaceChildren(h('div.md-menu-header', 'No commands match “' + search.value + '”'));
    results.hidden = false;
  }
  function pick(i) {
    const c = hits[i];
    if (!c) return;
    results.hidden = true; search.value = ''; search.blur();
    MD.run(c.id);
  }
  search.addEventListener('input', showResults);
  search.addEventListener('focus', showResults);
  search.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      sel = (sel + (e.key === 'ArrowDown' ? 1 : -1) + hits.length) % Math.max(1, hits.length);
      results.querySelectorAll('.md-menu-item').forEach((b, i) => b.classList.toggle('sel', i === sel));
    } else if (e.key === 'Enter') { e.preventDefault(); pick(sel); }
    else if (e.key === 'Escape') { e.preventDefault(); search.value = ''; results.hidden = true; E.focus(); }
  });
  results.addEventListener('mousedown', (e) => { const b = e.target.closest('[data-i]'); if (b) { e.preventDefault(); pick(+b.dataset.i); } });
  search.addEventListener('blur', () => setTimeout(() => { results.hidden = true; }, 150));

  MD.renderRibbon = () => { renderTabs(); renderTab(current); };
})();
