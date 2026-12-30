/* mdcraft — the File view ("backstage"): start page, templates, open, save as, info,
 * print, export, options, about. */
(function () {
  'use strict';
  const MD = window.MD;
  const ML = window.ML;
  const E = MD.editor;
  const { h } = MD;
  const bs = document.getElementById('md-backstage');
  /** The icon of a file by its type: .md (standard), .mdd documents, .mds spreadsheets, .mdp presentations (templates too). */
  MD.fileIcon = (name) => {
    const e = (/\.([^.\\/]+)$/.exec(name || '') || [])[1];
    switch ((e || '').toLowerCase()) {
      case 'mdd': case 'mdt': case 'mtd': case 'mtt': return 'file-mdd';
      case 'mds': case 'mts': return 'file-mds';
      case 'mdp': case 'mtp': return 'file-mdp';
      case 'md': case 'markdown': case 'mdown': case 'mkd': return 'file-md';
      default: return 'file-text';
    }
  };
  const pageEl = document.getElementById('md-bs-page');
  let page = 'home';

  MD.backstageOpen = () => !bs.hidden;
  MD.openBackstage = (p) => {
    MD.closeMenu();
    bs.hidden = false;
    document.body.classList.add('md-in-backstage');
    show(p || 'home');
  };
  MD.closeBackstage = () => {
    if (!MD.doc || !MD.doc.open) { show('home'); return; } // nothing to go back to
    bs.hidden = true;
    document.body.classList.remove('md-in-backstage');
    setTimeout(() => E.focus(), 0);
  };
  bs.querySelector('#md-bs-nav').addEventListener('click', (e) => {
    const b = e.target.closest('[data-page]');
    if (!b) return;
    // Save As is the system's Save window, not a page
    if (b.dataset.page === 'saveas') { MD.closeBackstage(); setTimeout(() => MD.saveAs(), 0); return; }
    // Home is Glyphra's own Home: the Glyphra tab (or window) with the menu
    if (b.dataset.page === 'home' && MD.isNative() && MD.doc && MD.doc.open) { MD.closeBackstage(); MD.native('home'); return; }
    show(b.dataset.page);
  });

  function show(p) {
    page = p;
    bs.querySelectorAll('#md-bs-nav [data-page]').forEach((b) => b.classList.toggle('on', b.dataset.page === p));
    bs.classList.toggle('md-no-doc', !(MD.doc && MD.doc.open));
    const fn = pages[p] || pages.home;
    pageEl.replaceChildren();
    pageEl.scrollTop = 0;
    Promise.resolve(fn()).then((el) => { if (el && page === p) { pageEl.replaceChildren(el); MDIcons.fill(pageEl); } }).catch((e) => pageEl.replaceChildren(h('p.md-error', String(e.message || e))));
  }
  MD.showBackstagePage = show;

  // ------------------------------------------------------------------ template thumbnails
  const previewCache = new Map();
  async function templatePreview(id) {
    if (!previewCache.has(id)) previewCache.set(id, MD.api('/api/template/preview?id=' + encodeURIComponent(id)).catch(() => null));
    return previewCache.get(id);
  }
  function thumb(t, preview) {
    const frame = h('div.md-thumb' + (t.kind === 'presentation' ? '.md-thumb-deck' : '.md-thumb-doc'));
    const inner = h('div.md-thumb-inner');
    frame.append(inner);
    (preview || templatePreview(t.id)).then((p) => {
      if (!p) return;
      const theme = (p.meta && p.meta.theme) || t.theme;
      const art = h('article.markdown-body.md-thumb-body.theme-' + theme + (p.slides ? '.ml-deck' : ''));
      art.innerHTML = p.html;
      if (p.slides) {
        const first = art.querySelector('.ml-slide');
        art.replaceChildren();
        if (first) art.append(first);
      }
      art.querySelectorAll('.ml-diagram, .ml-chart-box, .ml-math-block').forEach((d) => { d.replaceChildren(h('div.md-thumb-ph')); });
      inner.replaceChildren(art);
      if (!p.slides) fitScale(frame, art, 794);
    });
    return frame;
  }
  // document thumbnails: a 794 px page scaled to the card's width
  const ro = new ResizeObserver((entries) => { for (const e of entries) { const a = e.target.__fit; if (a) a.el.style.transform = 'scale(' + (e.contentRect.width / a.w) + ')'; } });
  function fitScale(frame, el, w) { frame.__fit = { el, w }; ro.observe(frame); el.style.transform = 'scale(' + ((frame.clientWidth || 190) / w) + ')'; }
  /** The file a template makes. */
  const kindFormat = (k) => { const f = MD.FAMILY[k] || MD.FAMILY.document; return f.label + ' (.' + f.ext + ')'; };
  /** Cards by kind: the documents, then the spreadsheets, then the presentations; each kind starts on a new row. */
  const groupedCards = (list, make) => ['document', 'spreadsheet', 'presentation']
    .map((k) => list.filter((t) => (t.kind || 'document') === k)).filter((g) => g.length)
    .map((g) => h('div.md-tpl-cards', g.map(make)));
  function templateCard(t, small) {
    const card = h('button.md-tpl' + (small ? '.md-tpl-small' : ''), { title: t.description },
      thumb(t),
      h('span.md-tpl-name', t.name),
      small ? null : h('span.md-tpl-desc', kindFormat(t.kind) + (t.description ? ' · ' + t.description : '')));
    card.addEventListener('click', () => MD.uiNew(t.id));
    return card;
  }
  let templates = null;
  async function allTemplates() { if (!templates) templates = await MD.api('/api/templates'); return templates; }

  // ------------------------------------------------------------------ my templates
  // The user's own templates (.mtd documents, .mts spreadsheets, .mtp presentations): the user's folder and the one for all users.
  async function userTemplates() { try { return (await MD.api('/api/user-templates')).templates || []; } catch (e) { return []; } }
  async function sharedTemplates() { try { return (await MD.api('/api/user-templates')).shared || []; } catch (e) { return []; } }
  const userPreviewCache = new Map();
  function userPreview(t) {
    const key = t.path + '@' + t.modified;
    if (!userPreviewCache.has(key)) userPreviewCache.set(key, MD.api('/api/user-template/preview?path=' + encodeURIComponent(t.path)).catch(() => null));
    return userPreviewCache.get(key);
  }
  function userTemplateCard(t, small, redraw) {
    const act = (icon, title, run) => {
      const b = h('span.md-tpl-act', { role: 'button', tabIndex: 0, title }, MD.icon(icon, 16));
      b.addEventListener('click', (e) => { e.stopPropagation(); run(); });
      return b;
    };
    const card = h('button.md-tpl.md-tpl-mine' + (small ? '.md-tpl-small' : ''), { title: (t.description || t.name) + '\n' + t.path },
      h('div.md-tpl-thumbwrap', thumb(t, userPreview(t)),
        small ? null : h('div.md-tpl-acts',
          act('pencil', t.system ? 'Open the template (it is for all users: save a copy of your own)' : 'Edit the template', () => MD.editUserTemplate(t)),
          t.system ? null : act('rename', 'Rename', () => MD.renameUserTemplate(t).then((ok) => ok && redraw && redraw())),
          t.system ? null : act('trash', 'Delete (move to the Trash)', () => MD.deleteUserTemplate(t).then((ok) => ok && redraw && redraw())))),
      h('span.md-tpl-name', t.name),
      small ? null : h('span.md-tpl-desc', kindFormat(t.kind) + (t.system ? ' · All users' : '') + (t.description && t.description !== t.name ? ' · ' + t.description : '')));
    card.addEventListener('click', () => MD.uiNewFromUserTemplate(t.path));
    return card;
  }
  MD.editUserTemplate = (t) => MD.uiOpen(t.path);
  MD.renameUserTemplate = async (t) => {
    const name = await MD.prompt('Rename template', 'Name', t.name);
    if (!name || name === t.name) return false;
    try {
      const r = await MD.api('/api/user-template/rename', { path: t.path, name });
      if (MD.doc.open && MD.doc.path === t.path) { MD.doc.path = r.path; MD.doc.name = MD.basename(r.path); MD.updateTitle && MD.updateTitle(); }
      MD.toast('Renamed to “' + MD.basename(r.path) + '”');
      return true;
    } catch (e) { MD.alert('Cannot rename', e.message); return false; }
  };
  MD.deleteUserTemplate = async (t) => {
    if (!(await MD.confirm('Delete template', 'Move the template “' + t.name + '” to the Trash? Documents made from it are not affected.', 'Move to Trash'))) return false;
    try {
      await MD.api('/api/user-template/delete', { path: t.path });
      if (MD.doc.open && MD.doc.path === t.path) { MD.doc.saved = false; MD.doc.dirty = true; MD.updateTitle && MD.updateTitle(); }
      MD.toast('“' + t.name + '” moved to the Trash');
      return true;
    } catch (e) { MD.alert('Cannot delete', e.message); return false; }
  };
  /** The "My templates" block: actions, then the user's templates (filtered like the rest). */
  function myTemplatesSection(list, filterFn, redraw, actions = true, shared = false) {
    const shown = list.filter(filterFn);
    const btn = (icon, label, run, title) => h('button.md-btn', { onclick: run, title: title || '' }, MD.icon(icon, 18), label);
    const head = h('div.md-bs-section-head.md-mytpl-head', h('h2', shared ? 'Shared templates' : 'Personal templates'),
      h('div.md-mytpl-actions',
        actions ? btn('file-plus', 'New document template', () => MD.uiNewTemplate('document')) : null,
        actions ? btn('csv', 'New spreadsheet template', () => MD.uiNewTemplate('spreadsheet')) : null,
        actions ? btn('present', 'New presentation template', () => MD.uiNewTemplate('presentation')) : null,
        actions && MD.doc.open ? btn('save-as', 'Save this document as a template', () => { MD.closeBackstage(); MD.saveAs({ template: true }); }) : null,
        btn('folder-open', 'Templates folder', () => MD.openTemplateDialog(shared ? MD.app.systemTemplatesDir : MD.app.templatesDir), shared ? MD.app.systemTemplatesDir : MD.app.templatesDir)));
    const body = shown.length ? h('div.md-tpl-groups', groupedCards(shown, (t) => userTemplateCard(t, false, redraw)))
      : h('p.md-empty.md-mytpl-empty', list.length ? 'None of your templates match.'
        : shared ? 'There are no shared templates yet. Open a template from Shared templates in File › Open, or save one there with Save As.'
        : 'You have no templates yet. Make one with New document template or New slide template, or save any document as a template: File › Save As, File type “Markdown template”.');
    return [head, body];
  }

  // ------------------------------------------------------------------ recent list
  function recentList(list, opts) {
    const wrap = h('div.md-recent');
    if (!list.length) { wrap.append(h('p.md-empty', opts && opts.empty || 'Documents you open will show up here.')); return wrap; }
    const table = h('div.md-recent-table');
    for (const r of list) {
      const row = h('div.md-recent-row' + (r.missing ? '.md-missing' : ''), { title: r.path },
        MD.icon(MD.fileIcon(r.name), 22),
        h('div.md-recent-name', h('b', r.name), h('small', r.folder)),
        h('div.md-recent-date', r.missing ? 'not found' : MD.fmtDate(r.opened)),
        h('button.md-icon-btn.md-pin' + (r.pinned ? '.on' : ''), { title: r.pinned ? 'Unpin' : 'Pin to the list', dataset: { act: 'pin' } }, MD.icon('pin', 16)),
        h('button.md-icon-btn', { title: 'Remove from the list', dataset: { act: 'remove' } }, MD.icon('x', 16)));
      row.addEventListener('click', async (e) => {
        const act = e.target.closest('[data-act]');
        if (act) {
          e.stopPropagation();
          const v = act.dataset.act === 'pin' ? await MD.api('/api/recent/pin', { path: r.path, pinned: !r.pinned }) : await MD.api('/api/recent/remove', { path: r.path });
          MD.app.recent = v;
          show(page);
          return;
        }
        if (r.missing) { MD.toast(r.path + ' no longer exists'); return; }
        MD.uiOpen(r.path);
      });
      table.append(row);
    }
    wrap.append(table);
    return wrap;
  }
  async function freshRecent() { try { MD.app.recent = await MD.api('/api/recent'); } catch (e) { /* keep */ } return MD.app.recent || []; }
  function sortRecent(list) { return list.slice().sort((a, b) => (b.pinned - a.pinned) || (b.opened - a.opened)); }

  // ------------------------------------------------------------------ Open Recent (File ribbon)
  // The list of Glyphra's Home page, over the document's canvas: open, pin, show in folder,
  // remove, Cleanup and Clear all.
  MD.hideRecentPage = () => {
    const pg = document.getElementById('md-recent-page');
    if (pg) { pg.hidden = true; pg.dataset.pane = ''; }
  };
  function paneHost(kind) {
    if (MD.backstageOpen()) MD.closeBackstage();
    let pg = document.getElementById('md-recent-page');
    if (!pg) { pg = h('div#md-recent-page'); document.getElementById('md-main').append(pg); }
    pg.hidden = false;
    pg.dataset.pane = kind;
    pg.scrollTop = 0;
    return pg;
  }
  /** A File page (New, Options) in the document's canvas, with a close button. */
  async function showPane(kind) {
    const pg = paneHost(kind);
    pg.replaceChildren(h('p.md-empty', 'Loading…'));
    let el;
    try { el = await pages[kind](); } catch (e) { el = h('p.md-error', String(e.message || e)); }
    if (pg.dataset.pane !== kind) return;
    pg.replaceChildren(h('div.md-pane-bar', h('button.md-icon-btn', { title: 'Close (Esc)', onclick: () => MD.hideRecentPage() }, MD.icon('x', 18))), el);
    MDIcons.fill(pg);
  }
  MD.showNewPane = () => showPane('new');
  /** The page of a Markdown setting on its own (it is shown in Glyphra's Settings): `code`, `fonts`, `editor` or `preview`. */
  MD.showOptionsOnly = async (which) => {
    document.body.classList.add('md-options-only');
    const host = h('div#md-options-only', h('p.md-empty', 'Loading…'));
    document.body.append(host);
    host.replaceChildren(await pages.options(which));
    MDIcons.fill(host);
  };
  MD.showInfoPane = () => showPane('info');
  MD.showPrintPane = () => showPane('print');
  MD.showRecentPage = async () => {
    const pg = paneHost('recent');
    let selected = null;
    const draw = async (extra) => {
      let rows = [];
      try { rows = await MD.native('recent', Object.assign({ max: 200 }, extra || {})); } catch (e) { rows = (MD.app.recent || []).map((r) => ({ name: r.name, location: r.folder, path: r.path, exists: !r.missing, when: MD.fmtDate(r.opened), pinned: r.pinned })); }
      const missing = rows.filter((r) => !r.exists).length;
      const act = (a, path) => draw({ act: a, path });
      const open = (r) => { if (!r.exists) { MD.toast(r.path + ' no longer exists'); return; } MD.hideRecentPage(); MD.uiOpen(r.path); };
      const table = h('div.md-rp-table', h('div.md-rp-head', h('span.c-name', 'Name'), h('span.c-loc', 'Location'), h('span.c-when', 'Last opened'), h('span.c-tools')));
      if (!rows.length) table.append(h('div.md-rp-empty', 'Nothing opened yet. Create a document, pick a template, or open a file.'));
      for (const r of rows) {
        const dot = r.name.lastIndexOf('.');
        const row = h('div.md-rp-row' + (r.exists ? '' : '.missing') + (selected === r.path ? '.selected' : ''), { tabIndex: 0, title: r.exists ? r.path : r.path + ' (no longer exists)' },
          h('span.c-name', MD.icon(MD.fileIcon(r.name), 20), h('span.stem', dot > 0 ? r.name.slice(0, dot) : r.name), h('span.ext', dot > 0 ? r.name.slice(dot) : ''), r.pinned ? h('span.pinned', MD.icon('pin', 14)) : null),
          h('span.c-loc', r.location), h('span.c-when', r.when),
          h('span.c-tools',
            h('button.md-icon-btn', { title: r.pinned ? 'Unpin' : 'Pin', onclick: (e) => { e.stopPropagation(); act('pin', r.path); } }, MD.icon('pin', 16)),
            h('button.md-icon-btn', { title: 'Show in Folder', onclick: (e) => { e.stopPropagation(); MD.native('reveal', { path: r.path }); } }, MD.icon('folder-open', 16)),
            h('button.md-icon-btn', { title: 'Remove from the list', onclick: (e) => { e.stopPropagation(); act('forget', r.path); } }, MD.icon('x', 16))));
        row.addEventListener('click', () => { selected = r.path; table.querySelectorAll('.md-rp-row').forEach((x) => x.classList.toggle('selected', x === row)); });
        row.addEventListener('dblclick', () => open(r));
        row.addEventListener('keydown', (e) => { if (e.key === 'Enter') open(r); });
        table.append(row);
      }
      pg.replaceChildren(h('div.md-rp-inner',
        h('div.md-rp-top', h('h2', 'Open Recent'),
          h('div.md-rp-tools',
            h('button.md-btn', { disabled: missing === 0, title: 'Remove the files that no longer exist from the list', onclick: () => act('cleanup') }, 'Cleanup'),
            h('button.md-btn', { disabled: !rows.length, title: 'Remove everything from the list (the files stay on disk)', onclick: () => act('clear') }, 'Clear all'),
            h('button.md-icon-btn', { title: 'Close (Esc)', onclick: () => MD.hideRecentPage() }, MD.icon('x', 18)))),
        table));
      MDIcons.fill(pg);
    };
    await draw();
  };
  document.addEventListener('keydown', (e) => {
    const pg = document.getElementById('md-recent-page');
    if (e.key === 'Escape' && pg && !pg.hidden && !document.querySelector('.md-menu')) { e.stopPropagation(); MD.hideRecentPage(); }
  }, true);

  // ------------------------------------------------------------------ folder browser
  /** A file browser for Open / Save As / pick a file (also used when there are no native dialogs). */
  MD.folderBrowser = (opts) => {
    const o = Object.assign({ mode: 'open', filter: 'md', dir: null, name: '', onPick: () => {} }, opts);
    const crumbs = h('div.md-fb-crumbs');
    const list = h('div.md-fb-list');
    const places = h('div.md-fb-places');
    const nameInput = o.mode === 'save' ? h('input.md-input.md-fb-filename', { value: o.name, spellcheck: false }) : null;
    let dir = o.dir;
    let selected = null;
    // file formats (Save As, Export): the list shows the files of the chosen format, and a format with a folder of its own (templates) goes there
    let cur = o.type || 0;
    const types = o.types || null;
    const filterParam = () => (types ? 'ext:' + (types[cur].exts || [types[cur].ext]).join(',') : o.filter);
    async function load(d) {
      let v;
      try { v = await MD.api('/api/dir?filter=' + filterParam() + (d ? '&path=' + encodeURIComponent(d) : '')); }
      catch (e) { MD.toast(e.message); if (d) return load(null); return; }
      dir = v.path;
      selected = null;
      crumbs.replaceChildren();
      const parts = v.path.split(/[\\/]/);
      let acc = '';
      parts.forEach((p, i) => {
        acc = i === 0 ? (p === '' ? '/' : p + (MD.app.sep || '/')) : MD.join(acc, p);
        const target = acc;
        if (i > 0 || p !== '') crumbs.append(h('button.md-crumb', { onclick: () => load(target) }, i === 0 && p === '' ? '/' : p), h('span.md-crumb-sep', '›'));
        else crumbs.append(h('button.md-crumb', { onclick: () => load('/') }, '/'));
      });
      places.replaceChildren(...[...(o.places || []), ...(v.places || [])].map((p) => h('button.md-fb-place' + (p.path === v.path ? '.on' : ''), { onclick: () => load(p.path) }, MD.icon(p.name === 'Home' ? 'home' : 'folder', 16), p.name)));
      list.replaceChildren();
      if (v.parent) list.append(row({ name: '..', path: v.parent, dir: true, up: true }));
      for (const e of v.entries) list.append(row(e));
      if (!v.entries.length) list.append(h('div.md-empty', types ? 'No ' + types[cur].label.replace(/ \(.*$/, '') + ' files here' : o.filter === 'md' ? 'No Markdown files here' : 'Empty folder'));
    }
    function row(e) {
      const r = h('div.md-fb-row' + (e.dir ? '.md-fb-dir' : ''), { tabindex: 0 },
        MD.icon(e.dir ? (e.up ? 'arrow-left' : 'folder') : /\.(md|markdown|mdown|mkd|txt|mdd|mdt|mtd|mtt|mds|mts|mdp|mtp)$/i.test(e.name) ? MD.fileIcon(e.name) : /\.(png|jpe?g|gif|svg|webp|avif|bmp|heic|tiff?)$/i.test(e.name) ? 'picture' : 'file', 18),
        h('span.md-fb-name', e.up ? 'Up one level' : e.name),
        h('span.md-fb-date', e.up ? '' : MD.fmtDate(e.mtime)),
        h('span.md-fb-size', e.dir ? '' : MD.fmtSize(e.size)));
      r.addEventListener('click', () => {
        if (e.dir) { load(e.path); return; }
        list.querySelectorAll('.sel').forEach((x) => x.classList.remove('sel'));
        r.classList.add('sel');
        selected = e.path;
        if (nameInput) nameInput.value = e.name;
      });
      r.addEventListener('dblclick', () => { if (!e.dir) o.onPick(e.path); });
      r.addEventListener('keydown', (ev) => { if (ev.key === 'Enter') { if (e.dir) load(e.path); else o.onPick(e.path); } });
      return r;
    }
    const newFolder = o.mode === 'save' ? h('button.md-btn', { onclick: async () => {
      const n = await MD.prompt('New folder', 'Folder name', 'New folder');
      if (!n) return;
      try { await MD.api('/api/file/save', { path: MD.join(MD.join(dir, n), '.keep'), text: '', recent: false }); load(MD.join(dir, n)); } catch (e) { MD.toast(e.message); }
    } }, 'New folder') : null;
    const tplNow = () => !!(types && types[cur].template);
    const syncNewFolder = () => {
      if (!newFolder) return;
      newFolder.disabled = tplNow();
      newFolder.title = tplNow() ? 'Templates are kept in the templates folders: no folders here.' : '';
    };
    syncNewFolder();
    const action = h('button.md-btn.md-primary', { onclick: () => {
      if (o.mode === 'save') {
        let n = nameInput.value.trim();
        if (!n) { nameInput.focus(); return; }
        if (types) n = n.replace(/\.[\w]+$/, '') + '.' + types[cur].ext;
        else if (!/\.[\w]+$/.test(n)) n += o.ext || '.md';
        o.onPick(MD.join(dir, n), cur);
      } else if (selected) o.onPick(selected);
      else MD.toast('Choose a file first');
    } }, o.mode === 'save' ? 'Save' : 'Open');
    if (nameInput) nameInput.addEventListener('keydown', (e) => { if (e.key === 'Enter') action.click(); });
    let typeSel = null, hint = null;
    if (types) {
      typeSel = MD.select(types.map((t, i) => [i, t.label]), cur);
      hint = h('p.md-hint.md-fb-typehint');
      const showHint = () => { hint.textContent = types[cur].hint || ''; hint.hidden = !types[cur].hint; };
      typeSel.addEventListener('change', () => {
        cur = +typeSel.value;
        syncNewFolder();
        if (nameInput) nameInput.value = nameInput.value.trim().replace(/\.[\w]+$/, '') + '.' + types[cur].ext;
        showHint();
        load(types[cur].dir || dir);
      });
      showHint();
    }
    const el = h('div.md-fb', h('div.md-fb-side', places), h('div.md-fb-main', crumbs, list,
      h('div.md-fb-foot', nameInput ? MD.field('File name', nameInput) : h('div.md-grow'), typeSel ? MD.field('File format', typeSel) : null, newFolder, action), hint));
    load(dir);
    el.load = load;
    return el;
  };

  /** A file dialog with the list of file formats under the files (Save As, Export). The folder of a
   *  format that has one (templates) is shown when that format is chosen. Answers {path, type} or null. */
  /** The places at the left of the file dialogs: the four default folders and the home folder. */
  MD.dialogPlaces = () => {
    const places = [];
    const add = (name, path, sub, icon) => { if (path) places.push({ name, path, sub, icon }); };
    add('My documents', MD.app.documents);
    add('Shared documents', MD.app.sharedDocumentsDir);
    add('My templates', MD.app.templatesDir);
    add('Shared templates', MD.app.systemTemplatesDir);
    if (MD.app.home) {
      add('Home', MD.app.home, false, 'home');
      for (const n of ['Desktop', 'Documents', 'Downloads']) add(n, MD.join(MD.app.home, n), true);
    }
    return places;
  };

  /** The Open dialog as a page of Glyphra's start screen (not a window): choosing a file opens it in Glyphra. */
  MD.showOpenEmbedded = () => {
    MD.embedded = true;
    document.body.classList.add('md-options-only', 'md-open-embedded');
    const fb = MD.saveBrowser({ dir: MD.app.documents, name: '', types: MD.openTypes(), type: 0, places: MD.dialogPlaces(), label: 'Open', mode: 'open',
      onCancel: () => {},
      onSave: (p) => { MD.native('new-window', { path: p }); } });
    const host = h('div#md-options-only', fb);
    document.body.append(host);
    MDIcons.fill(host);
  };

  /** File › New as a page of Glyphra's start screen (not over a document): what is chosen opens as a tab of Glyphra. */
  MD.showNewEmbedded = async () => {
    MD.embedded = true;
    document.body.classList.add('md-options-only', 'md-new-embedded');
    const host = h('div#md-options-only', h('p.md-empty', 'Loading…'));
    document.body.append(host);
    host.replaceChildren(await pages.new());
    MDIcons.fill(host);
  };

  MD.fileDialog = (o) => new Promise((resolve) => {
    let close = () => {}, finished = false;
    const places = o.noPlaces ? [] : MD.dialogPlaces();
    const fb = MD.saveBrowser({ dir: o.dir, name: o.name, types: o.types, type: o.type || 0, places, label: o.title, mode: o.mode, normalDir: o.normalDir, noPlaces: o.noPlaces,
      onCancel: () => close(),
      onSave: async (p, t) => {
        if (o.mode !== 'open' && !o.types[t].noFile) {
          let exists = false;
          try { exists = (await MD.api('/api/file/stat?path=' + encodeURIComponent(p))).exists; } catch (e) { /* ignore */ }
          if (exists && !(await MD.confirm('Replace file', '“' + MD.basename(p) + '” already exists. Replace it?', 'Replace'))) return;
        }
        finished = true; close(); resolve({ path: p, type: t });
      } });
    MD.dialog({ title: o.title, width: 900, body: fb, buttons: null, onOpen: (d, c) => { close = c; } }).then(() => { if (!finished) resolve(null); });
  });

  /**
   * The Save As / Export window: the places at the left; at the right the file name, the path with
   * the view and the sort buttons, the files, the file format, and New folder / Cancel / Save.
   */
  MD.saveBrowser = (o) => {
    const types = o.types;
    let cur = o.type || 0, dir = o.dir, selected = null, cols = [];
    let normalDir = o.normalDir || null; // the last folder that is not a templates folder: where a normal file format goes back to
    const store = (k, v) => { try { if (v === undefined) return localStorage.getItem('md.fb.' + k); localStorage.setItem('md.fb.' + k, v); } catch (e) { return null; } };
    let view = store('view') || 'list', sort = store('sort') || 'none';
    const opening = o.mode === 'open';
    let query = '';
    const nameInput = h('input.md-input.md-sb-name', opening ? { value: '', placeholder: 'Search', spellcheck: false } : { value: o.name, spellcheck: false });
    const vis = (list) => (query ? list.filter((e) => e.name.toLowerCase().includes(query)) : list);
    const under = (d, p) => !!d && (p === d || p.startsWith(d + '/') || p.startsWith(d + '\\'));
    const crumbs = h('div.md-fb-crumbs.md-sb-crumbs');
    const files = h('div.md-sb-files');
    const places = h('div.md-fb-side');
    places.hidden = !!o.noPlaces;
    const hint = h('p.md-hint.md-fb-typehint');
    const exts = () => (types[cur].exts || [types[cur].ext]).join(',');
    const ls = async (d) => MD.api('/api/dir?filter=ext:' + exts() + (d ? '&path=' + encodeURIComponent(d) : ''));
    const inTemplates = (p) => [MD.app.templatesDir, MD.app.systemTemplatesDir].some((t) => t && (p === t || p.startsWith(t + '/') || p.startsWith(t + '\\')));
    // the templates folders are for the template formats only, and the other folders for the other formats: the others are grayed out
    const allowed = (p) => (types[cur].template ? inTemplates(p) : !inTemplates(p));
    const kindOf = (e) => (e.dir ? '' : (e.name.split('.').pop() || '').toLowerCase());
    const sorted = (list) => list.slice().sort((a, b) => {
      if (a.dir !== b.dir) return a.dir ? -1 : 1;
      const byName = a.name.toLowerCase().localeCompare(b.name.toLowerCase());
      if (sort === 'none') return byName;
      if (sort === 'kind') return kindOf(a).localeCompare(kindOf(b)) || byName;
      if (sort === 'modified') return (b.mtime - a.mtime) || byName;
      if (sort === 'created' || sort === 'added') return ((b.ctime || 0) - (a.ctime || 0)) || byName;
      if (sort === 'opened') return ((b.atime || 0) - (a.atime || 0)) || byName;
      if (sort === 'size') return (b.size - a.size) || byName;
      return byName;
    });
    const day = 86400;
    const groupOf = (e) => {
      if (sort === 'none') return '';
      if (e.dir) return 'Folders';
      if (sort === 'name') { const c = e.name.charAt(0).toUpperCase(); return /[A-Z]/.test(c) ? c : '#'; }
      if (sort === 'tags') return 'No tags';
      if (sort === 'kind') return types[cur].label.replace(/ \(.*$/, '');
      if (sort === 'size') return e.size < 1024 ? 'Under 1 KB' : e.size < 1048576 ? 'Under 1 MB' : 'Over 1 MB';
      const age = (Date.now() / 1000 - (sort === 'created' || sort === 'added' ? e.ctime || 0 : sort === 'opened' ? e.atime || 0 : e.mtime)) / day;
      return age < 1 ? 'Today' : age < 2 ? 'Yesterday' : age < 8 ? 'Previous 7 days' : age < 31 ? 'Previous 30 days' : age < 366 ? 'Earlier this year' : 'Older';
    };
    const iconOf = (e) => (e.dir ? 'folder' : /\.(md|markdown|mdown|mkd|txt|mdd|mdt|mtd|mtt|mds|mts|mdp|mtp)$/i.test(e.name) ? MD.fileIcon(e.name) : 'file');
    const newFolder = h('button.md-btn', { onclick: async () => {
      const n = await MD.prompt('New folder', 'Folder name', 'New folder');
      if (!n) return;
      try { await MD.api('/api/file/save', { path: MD.join(MD.join(dir, n), '.keep'), text: '', recent: false }); go(MD.join(dir, n)); } catch (e) { MD.toast(e.message); }
    } }, 'New folder');
    const save = h('button.md-btn.md-primary', { onclick: async () => {
      if (opening) { if (selected) o.onSave(selected, cur); return; }
      if (types[cur].noFile) { o.onSave('', cur); return; }
      const n = nameInput.value.trim().replace(/\.[\w]+$/, '');
      if (!n) { nameInput.focus(); return; }
      // a template only goes to a templates folder, and a normal file never does
      const inTpl = under(MD.app.templatesDir, dir) || under(MD.app.systemTemplatesDir, dir);
      if (types[cur].template && !inTpl) { await MD.alert('Templates', 'A template is kept in your templates folder only. Choose “My templates”.'); return; }
      if (!types[cur].template && inTpl) { await MD.alert('Templates folder', 'Only templates are kept in a templates folder. Choose another folder for this file.'); return; }
      o.onSave(MD.join(dir, n + '.' + types[cur].ext), cur);
    } }, opening ? 'Open' : 'Save');
    const refreshState = () => {
      const tpl = !!types[cur].template || inTemplates(dir || '');
      newFolder.disabled = tpl;
      newFolder.hidden = opening;
      if (opening) save.disabled = !selected;
      newFolder.title = tpl ? 'Templates are kept in the templates folders: no folders here.' : '';
      nameInput.disabled = !!types[cur].noFile;
      if (!opening) save.textContent = types[cur].noFile ? 'Continue' : 'Save';
      hint.textContent = types[cur].hint || ''; hint.hidden = !types[cur].hint;
    };
    const pick = (e, el) => {
      files.querySelectorAll('.sel').forEach((x) => x.classList.remove('sel'));
      el.classList.add('sel'); selected = e.path;
      if (opening) { refreshState(); return; }
      if (!types[cur].noFile) nameInput.value = e.name.replace(/\.[\w]+$/, '') + '.' + types[cur].ext;
    };
    const entryEl = (e, cls, kids, onDir) => {
      const el = h('div.' + cls + (e.dir ? '.md-fb-dir' : ''), { tabindex: 0, title: e.name }, ...kids);
      if (e.dir && !allowed(e.path)) { el.classList.add('md-disabled'); el.tabIndex = -1; el.title = types[cur].template ? 'Only the templates folders can be chosen for this file format' : 'The templates folders can not be chosen for this file format'; return el; }
      el.addEventListener('click', () => { if (e.dir) onDir(e); else pick(e, el); });
      el.addEventListener('dblclick', () => { if (!e.dir) save.click(); });
      el.addEventListener('keydown', (ev) => { if (ev.key === 'Enter') { if (e.dir) onDir(e); else save.click(); } });
      return el;
    };
    const empty = () => h('div.md-empty', 'No ' + types[cur].label.replace(/ \(.*$/, '').replace(/ files?$/, '') + ' files here');
    function draw(v) {
      files.className = 'md-sb-files ' + view;
      files.replaceChildren();
      if (view === 'columns') {
        files.append(...cols.map((c, i) => h('div.md-sb-col', ...(vis(c.entries).length ? sorted(vis(c.entries)).map((e) => {
          const el = entryEl(e, 'md-sb-colrow', [MD.icon(iconOf(e), 16), h('span.md-fb-name', e.name), e.dir ? MD.icon('chevron-right', 14) : null], async (d) => {
            const r = await ls(d.path).catch((x) => { MD.toast(x.message); return null; });
            if (!r) return;
            cols = cols.slice(0, i + 1); cols[i].sel = d.path; cols.push({ path: r.path, entries: r.entries });
            dir = r.path; renderPath(); refreshState(); draw();
          });
          if (e.path === c.sel) el.classList.add('sel');
          return el;
        }) : [empty()]))));
        setTimeout(() => { files.scrollLeft = files.scrollWidth; }, 0);
        return;
      }
      const list = sorted(vis(v.entries));
      if (v.parent) list.unshift({ name: '..', path: v.parent, dir: true, up: true });
      if (!list.some((e) => !e.up)) files.append(empty());
      let lastGroup = null;
      for (const e of list) {
        const nm = e.up ? 'Up one level' : e.name;
        const g = e.up ? '' : groupOf(e);
        if (g && g !== lastGroup) files.append(h('div.md-sb-group', g));
        if (!e.up) lastGroup = g;
        files.append(view === 'icons'
          ? entryEl(e, 'md-sb-tile', [MD.icon(e.up ? 'arrow-left' : iconOf(e), 44), h('span.md-sb-tname', nm)], (d) => go(d.path))
          : entryEl(e, 'md-fb-row', [MD.icon(e.up ? 'arrow-left' : iconOf(e), 18), h('span.md-fb-name', nm), h('span.md-fb-date', e.up ? '' : MD.fmtDate(sort === 'created' || sort === 'added' ? e.ctime : sort === 'opened' ? e.atime : e.mtime)), h('span.md-fb-size', e.dir ? '' : MD.fmtSize(e.size))], (d) => go(d.path)));
      }
    }
    let last = null;
    function renderPath() {
      crumbs.replaceChildren();
      const parts = (dir || '').split(/[\\/]/);
      let acc = '';
      parts.forEach((p, i) => {
        acc = i === 0 ? (p === '' ? '/' : p + (MD.app.sep || '/')) : MD.join(acc, p);
        const target = acc;
        if (i > 0 || p !== '') crumbs.append(h('button.md-crumb', { disabled: !allowed(target), onclick: () => go(target) }, i === 0 && p === '' ? '/' : p), h('span.md-crumb-sep', '›'));
        else crumbs.append(h('button.md-crumb', { disabled: !allowed('/'), onclick: () => go('/') }, '/'));
      });
    }
    async function go(d) {
      let v;
      try { v = await ls(d); } catch (e) { MD.toast(e.message); if (d) return go(null); v = { path: d || '', parent: null, entries: [], places: [] }; }
      dir = v.path; last = v; selected = null;
      if (v.note) MD.toast(v.note);
      if (!types[cur].dir && !inTemplates(dir)) normalDir = dir;
      cols = [{ path: v.path, entries: v.entries }];
      if (!o.noPlaces) places.replaceChildren(...(o.places && o.places.length ? o.places : v.places || []).map((p) => h('button.md-fb-place' + (p.path === v.path ? '.on' : '') + (p.sub ? '.sub' : ''), { disabled: !allowed(p.path), onclick: () => go(p.path) }, MD.icon(p.icon || (p.name === 'Home' ? 'home' : 'folder'), 16), p.name)));
      renderPath(); refreshState(); draw(v);
    }
    const views = [['icons', 'Icons', 'slides-grid'], ['list', 'List', 'list-bullet'], ['columns', 'Columns', 'table']];
    const sorts = [['none', 'None'], ['name', 'Name'], ['kind', 'Type'], ['added', 'Date Added'], ['created', 'Date Created'], ['modified', 'Date Modified'], ['opened', 'Date Last Opened'], ['size', 'Size'], ['tags', 'Tags']];
    const viewBtn = h('button.md-btn.md-icon-btn', { title: 'Show the files as icons, a list or columns' }, MD.icon('slides-grid', 18));
    const sortBtn = h('button.md-btn.md-icon-btn', { title: 'Group and order the files' }, MD.icon('outline', 18));
    const setViewIcon = () => viewBtn.replaceChildren(MD.icon(views.find((x) => x[0] === view)[2], 18));
    viewBtn.addEventListener('click', () => MD.menu(viewBtn, views.map(([id, label, icon]) => ({ label, icon, checked: view === id, run: () => { view = id; store('view', id); setViewIcon(); if (id === 'columns') cols = [{ path: last.path, entries: last.entries }]; draw(last); } }))));
    sortBtn.addEventListener('click', () => MD.menu(sortBtn, [{ header: 'Group items by:' }, ...sorts.map(([id, label]) => ({ label, checked: sort === id, run: () => { sort = id; store('sort', id); draw(last); } }))]));
    setViewIcon();
    const typeSel = MD.select(types.map((t, i) => [i, t.label]), cur);
    typeSel.addEventListener('change', () => {
      cur = +typeSel.value;
      refreshState();
      if (!opening) nameInput.value = nameInput.value.trim().replace(/\.[\w]+$/, '') + '.' + types[cur].ext;
      go(types[cur].dir || normalDir || o.dir || dir);
    });
    nameInput.addEventListener('keydown', (e) => { if (e.key === 'Enter') save.click(); });
    if (opening) nameInput.addEventListener('input', () => { query = nameInput.value.trim().toLowerCase(); if (last) draw(last); });
    const el = h('div.md-fb.md-sb', places,
      h('div.md-fb-main',
        h('div.md-sb-top', MD.field(opening ? 'Search' : o.label === 'Export' ? 'Export as' : 'Save as', nameInput)),
        h('div.md-sb-pathbar', crumbs, viewBtn, sortBtn),
        files,
        h('div.md-sb-format', MD.field('File format', typeSel), hint),
        h('div.md-fb-foot.md-sb-foot', newFolder, h('div.md-grow'), h('button.md-btn.md-fb-cancel', { onclick: () => o.onCancel() }, 'Cancel'), save)));
    go(dir);
    setTimeout(() => { nameInput.focus(); nameInput.select(); }, 50);
    return el;
  };

  // ------------------------------------------------------------------ pages
  /**
   * Options → Document fonts: the body font, code font and size that new documents get in
   * their front matter (mainfont, monofont, fontsize). Empty = the theme's.
   */
  function docFontsSection(sec) {
    const fontSel = (key, mono) => {
      const cur = MD.pref(key) || '';
      const s = MD.select([['', mono ? 'Theme code font' : 'Theme font'], ...(cur ? [[cur, cur]] : [])], cur);
      MD.fonts().then((fonts) => {
        const list = mono ? fonts.filter((f) => f.mono) : fonts;
        const groups = [[mono ? 'Fixed width' : 'All fonts', list]];
        s.replaceChildren(h('option', { value: '' }, mono ? 'Theme code font' : 'Theme font'));
        for (const [label, fs] of groups) if (fs.length) s.append(h('optgroup', { label }, fs.map((f) => h('option', { value: f.family, selected: f.family === cur, style: { fontFamily: '"' + f.family + '"' } }, f.family))));
        if (cur && !list.some((f) => f.family === cur)) s.append(h('option', { value: cur, selected: true }, cur + ' (not installed)'));
      });
      s.addEventListener('change', () => MD.setPref(key, s.value || null));
      return s;
    };
    const sizeSel = (key) => {
      const sel = MD.select([['', 'Theme size'], ...MD.fontSizes.map((n) => [n + 'pt', n + ' pt'])], MD.pref(key) || '');
      sel.addEventListener('change', () => MD.setPref(key, sel.value || null));
      return sel;
    };
    const applyBtn = h('button.md-btn', { title: 'Write these into the front matter of the open document' }, 'Use for the open document');
    applyBtn.addEventListener('click', () => {
      if (!MD.doc.open) { MD.toast('No document is open'); return; }
      E.setFrontMatter({ mainfont: MD.pref('docMainfont') || null, monofont: MD.pref('docMonofont') || null, fontsize: MD.pref('docFontsize') || null, monofontsize: MD.pref('docMonofontsize') || null });
      MD.toast('Fonts set in the front matter');
    });
    return sec('Document fonts',
      h('p.md-hint', 'New documents get these at the top, in the front matter. Change them for one document on the Design tab.'),
      MD.field('Body font', fontSel('docMainfont', false)),
      MD.field('Body font size', sizeSel('docFontsize')),
      MD.field('Code font', fontSel('docMonofont', true), 'Only fonts with a fixed width.'),
      MD.field('Code font size', sizeSel('docMonofontsize')),
      MD.doc && MD.doc.open ? h('div.md-opt-actions', applyBtn) : null);
  }

  const pages = {
    async home() {
      const hr = new Date().getHours();
      const greet = hr < 5 ? 'Good night' : hr < 12 ? 'Good morning' : hr < 18 ? 'Good afternoon' : 'Good evening';
      const list = await allTemplates();
      const featured = ['blank', 'blank-deck', 'report', 'letter', 'pitch', 'status'].map((id) => list.find((t) => t.id === id)).filter(Boolean);
      const root = h('div.md-bs-content',
        h('h1.md-bs-h1', greet),
        h('div.md-bs-section-head', h('h2', 'New'), h('button.md-link', { onclick: () => show('new') }, 'More templates →')),
        h('div.md-tpl-row', featured.map((t) => templateCard(t, true))));
      const mine = await userTemplates();
      if (mine.length) root.append(h('div.md-bs-section-head', h('h2', 'My templates'), h('button.md-link', { onclick: () => show('new') }, 'Manage templates →')), h('div.md-tpl-row', mine.slice(0, 6).map((t) => userTemplateCard(t, true))));
      // documents left unsaved by a crashed or killed window
      let rec = [];
      try { rec = await MD.api('/api/autosave/list'); } catch (e) { /* ignore */ }
      if (rec.length) {
        root.append(h('div.md-bs-section-head', h('h2', 'Recovered documents')), h('p.md-hint', 'Glyphra closed before these were saved. Open one to keep working on it.'));
        const tbl = h('div.md-recent-table');
        for (const r of rec) {
          const row = h('div.md-recent-row.md-recover', MD.icon('recover', 22), h('div.md-recent-name', h('b', r.name || 'Untitled'), h('small', (r.path || '') + ' · ' + r.chars + ' characters')), h('div.md-recent-date', MD.fmtDate(r.saved)),
            h('button.md-btn', { dataset: { act: 'open' } }, 'Open'), h('button.md-icon-btn', { title: 'Discard', dataset: { act: 'discard' } }, MD.icon('trash', 16)));
          row.addEventListener('click', async (e) => {
            const act = e.target.closest('[data-act]');
            if (act && act.dataset.act === 'discard') { if (await MD.confirm('Discard', 'Delete the recovered copy of “' + (r.name || 'Untitled') + '”?', 'Discard')) { await MD.api('/api/autosave/discard', { key: r.key }); show('home'); } return; }
            const v = await MD.api('/api/autosave/get?key=' + encodeURIComponent(r.key));
            await MD.openRecovered(v);
            await MD.api('/api/autosave/discard', { key: r.key });
          });
          tbl.append(row);
        }
        root.append(tbl);
      }
      const recent = sortRecent(await freshRecent());
      root.append(h('div.md-bs-section-head', h('h2', 'Recent'), h('button.md-link', { onclick: () => show('open') }, 'More documents →')), recentList(recent.slice(0, 12)));
      return root;
    },

    async new() {
      const list = await allTemplates();
      let mine = await userTemplates();
      let shared = await sharedTemplates();
      const f = { q: '', kind: '', category: '', purpose: '', language: '' };
      const uniq = (key) => [...new Set(list.map((t) => t[key]).filter(Boolean))];
      let langName = (l) => l;
      try { const dn = new Intl.DisplayNames([navigator.language || 'en'], { type: 'language' }); langName = (l) => { const n = dn.of(l); return n ? n.charAt(0).toUpperCase() + n.slice(1) : l; }; } catch (e) { /* tags */ }
      const fold = (x) => String(x || '').toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');
      const q = h('input.md-input', { type: 'search', placeholder: 'Search templates (report, letter, cv, pitch…)', spellcheck: false });
      const dd = (key, label, options) => {
        const s = h('select.md-input.md-tpl-dd', ...[h('option', { value: '' }, label), ...options.map(([v, l]) => h('option', { value: v }, l))]);
        s.addEventListener('change', () => { f[key] = s.value; draw(); });
        return s;
      };
      const toolbar = h('div.md-tpl-filters',
        h('label.md-tpl-search', MD.icon('search', 18), q),
        dd('kind', 'Type', [['document', 'Document'], ['spreadsheet', 'Spreadsheet'], ['presentation', 'Presentation']]),
        dd('category', 'Category', uniq('category').map((c) => [c, c])),
        dd('purpose', 'Purpose', uniq('purpose').map((c) => [c, c])),
        dd('language', 'Language', uniq('language').map((c) => [c, langName(c)])));
      // the Type list starts with "All"
      toolbar.querySelector('select').firstChild.textContent = 'Type: All';
      const standard = h('div.md-tpl-groups');
      const personal = h('div');
      const sharedEl = h('div');
      const blank = new Set(['blank', 'blank-sheet', 'blank-deck']);
      const matches = (t, std) => {
        if (f.kind && t.kind !== f.kind) return false;
        if (std) {
          if (f.category && t.category !== f.category) return false;
          if (f.purpose && t.purpose !== f.purpose) return false;
          if (f.language && t.language !== f.language) return false;
        } else if (f.category || f.purpose || f.language) return false; // personal templates have no category, purpose or language
        const words = fold(f.q).split(/\s+/).filter(Boolean);
        const hay = fold([t.id, t.name, t.description, t.keywords].join(' '));
        return words.every((w) => hay.includes(w));
      };
      function draw() {
        const l = list.filter((t) => !blank.has(t.id) && matches(t, true));
        standard.replaceChildren(...(l.length ? groupedCards(l, (t) => templateCard(t)) : [h('p.md-empty', 'No standard templates match.')]));
        personal.replaceChildren(...myTemplatesSection(mine, (t) => matches(t, false), async () => { mine = await userTemplates(); draw(); }, false));
        sharedEl.replaceChildren(...myTemplatesSection(shared, (t) => matches(t, false), async () => { shared = await sharedTemplates(); draw(); }, false, true));
        MDIcons.fill(standard); MDIcons.fill(personal); MDIcons.fill(sharedEl);
      }
      q.addEventListener('input', () => { f.q = q.value; draw(); });
      draw();
      const tile = (id, label, badge, art) => {
        const t = list.find((x) => x.id === id);
        if (!t) return null;
        const bars = Array.from({ length: 16 }, () => h('span.bar'));
        const el = h('button.doc-card', { onclick: () => MD.uiNew(id) }, h('div.art.' + art, h('span.badge', badge), h('div.mini', bars)), h('span.card-label', label));
        return el;
      };
      const blanks = [tile('blank', 'New document', 'TEXT', 'doc'), tile('blank-sheet', 'New spreadsheet', 'SHEET', 'sheet'), tile('blank-deck', 'New presentation', 'SLIDES', 'slides')].filter(Boolean);
      return h('div.md-bs-content',
        h('h1.md-bs-h1', 'New'),
        h('div.md-new-blanks.cards', blanks),
        h('div.md-bs-section-head', h('h2', 'Templates')), toolbar,
        h('div.md-bs-section-head', h('h2', 'Standard templates')), standard,
        personal, sharedEl);
    },

    async open() {
      const recent = sortRecent(await freshRecent());
      const right = h('div.md-bs-open-right');
      const nav = h('div.md-bs-open-nav');
      const setMode = (m) => {
        nav.querySelectorAll('button').forEach((b) => b.classList.toggle('on', b.dataset.m === m));
        if (m === 'recent') right.replaceChildren(h('h2', 'Recent documents'), recentList(recent));
        else if (m === 'pinned') right.replaceChildren(h('h2', 'Pinned'), recentList(recent.filter((r) => r.pinned), { empty: 'Pin documents you use often: hover a recent document and click the pin.' }));
        else right.replaceChildren(h('h2', 'Browse this computer'), MD.folderBrowser({ mode: 'open', dir: MD.doc && MD.doc.saved ? MD.dirname(MD.doc.path) : null, onPick: (p) => MD.uiOpen(p) }));
        MDIcons.fill(right);
      };
      nav.append(
        h('button', { dataset: { m: 'recent' } }, MD.icon('clock', 22), 'Recent'),
        h('button', { dataset: { m: 'pinned' } }, MD.icon('pin', 22), 'Pinned'),
        h('button', { dataset: { m: 'browse' } }, MD.icon('folder', 22), 'This computer'),
        MD.isNative() ? h('button', { onclick: () => MD.openDialog(true) }, MD.icon('folder-open', 22), 'Browse…') : null);
      nav.addEventListener('click', (e) => { const b = e.target.closest('[data-m]'); if (b) setMode(b.dataset.m); });
      setMode(recent.length ? 'recent' : 'browse');
      return h('div.md-bs-content', h('h1.md-bs-h1', 'Open'), h('div.md-bs-open', nav, right));
    },

    async info() {
      if (!MD.doc.open) return h('div.md-bs-content', h('h1.md-bs-h1', 'Info'), h('p.md-empty', 'No document is open.'));
      const fm = E.frontMatter();
      const st = MD.stats();
      const fields = [['title', 'Title'], ['subtitle', 'Subtitle'], ['author', 'Author'], ['date', 'Date'], ['description', 'Description'], ['keywords', 'Keywords']];
      const inputs = {};
      const form = h('div.md-info-form', fields.map(([k, label]) => { inputs[k] = h('input.md-input', { value: fm[k] || '', placeholder: k === 'author' ? MD.app.author : '' }); return MD.field(label, inputs[k]); }));
      const themeSel = MD.select([['', '(default)'], ...MD.themes.map((t) => [t.id, t.name + (t.kind === 'deck' ? ' (slides)' : '')])], fm.theme || '');
      form.append(MD.field('Theme', themeSel));
      // properties of your own: any other front matter key
      const BUILTIN = new Set([...fields.map(([k]) => k), 'theme', 'paper', 'orientation', 'margins', 'mainfont', 'monofont', 'fontsize']);
      const original = Object.keys(fm).filter((k) => !BUILTIN.has(k));
      const customRows = h('div.md-custom-props');
      const addRow = (k, v) => {
        const name = h('input.md-input', { value: k || '', placeholder: 'Name', spellcheck: false });
        const val = h('input.md-input', { value: v || '', placeholder: 'Value' });
        const row = h('div.md-custom-row', name, val, h('button.md-icon-btn', { title: 'Remove this property', onclick: () => row.remove() }, MD.icon('x', 16)));
        customRows.append(row);
        if (!k) name.focus();
        return row;
      };
      original.forEach((k) => addRow(k, fm[k]));
      const customBox = h('div', h('h3', 'Your own properties'), h('p.md-hint', 'Add any name and value, for example “client” or “project”. They are stored in the same front matter.'), customRows,
        h('div.md-bs-toolbar', h('button.md-btn', { onclick: () => addRow('', '') }, MD.icon('plus', 16), 'Add property')));
      const apply = h('button.md-btn.md-primary', { onclick: () => {
        const pairs = {}; for (const [k] of fields) pairs[k] = inputs[k].value.trim() || null;
        pairs.theme = themeSel.value || null;
        const seen = new Set();
        for (const row of customRows.children) {
          const [n, v] = row.querySelectorAll('input');
          const name = n.value.trim();
          if (!name && !v.value.trim()) continue;
          if (!/^[A-Za-z_][\w-]*$/.test(name)) { MD.toast('A property name starts with a letter and has only letters, digits, - and _: ' + (name || '(empty)')); n.focus(); return; }
          if (BUILTIN.has(name) || seen.has(name)) { MD.toast('“' + name + '” is used already'); n.focus(); return; }
          if (!v.value.trim()) { MD.toast('Give “' + name + '” a value, or remove it'); v.focus(); return; }
          seen.add(name);
          pairs[name] = v.value.trim();
        }
        for (const k of original) if (!seen.has(k)) pairs[k] = null;
        E.setFrontMatter(pairs);
        MD.toast('Properties updated');
      } }, 'Apply');
      const statRows = [['Words', st.words], ['Characters', st.chars], ['Characters (no spaces)', st.charsNoSpace], ['Paragraphs', st.paragraphs], ['Headings', st.headings], ['Slides', st.slides || '—'], ['Reading time', st.readMin + ' min'], st.slides ? ['Speaking time', st.speakMin + ' min'] : null].filter(Boolean);
      return h('div.md-bs-content', h('h1.md-bs-h1', 'Info'),
        h('div.md-info',
          h('div.md-info-main', h('h2', MD.doc.name), h('p.md-hint', MD.doc.saved ? MD.doc.path : 'Not saved yet'),
            h('div.md-bs-toolbar', MD.doc.saved && MD.isNative() ? h('button.md-btn', { onclick: () => MD.native('reveal', { path: MD.doc.path }) }, MD.icon('folder-open', 18), 'Open file location') : null,
              h('button.md-btn', { onclick: () => MD.run('review.accessibility') }, MD.icon('accessibility', 18), 'Check accessibility')),
            h('h3', 'Properties'), h('p.md-hint', 'Stored as front matter at the top of the Markdown file.'), form, customBox, h('div.md-bs-toolbar', apply)),
          h('div.md-info-side', h('h3', 'Statistics'), h('table.md-stats', statRows.map(([k, v]) => h('tr', h('th', k), h('td', String(v))))))));
    },

    async print() {
      const deck = MD.isDeck();
      const fm = E.frontMatter();
      const paper = MD.select(Object.entries(MD.PAPERS).map(([k, v]) => [k, v.label]), MD.paperOf(fm.paper));
      const orient = MD.select([['portrait', deck ? 'Portrait — slide and its notes on one page' : 'Portrait'], ['landscape', deck ? 'Landscape — full-page slides' : 'Landscape']], fm.orientation || (deck ? 'landscape' : 'portrait'));
      const margins = MD.select(Object.entries(MD.MARGINS).map(([k, v]) => [k, v.label]), MD.marginOf(fm.margins));
      const save = () => E.setFrontMatter({ paper: paper.value === 'a4' ? null : paper.value, orientation: orient.value === (deck ? 'landscape' : 'portrait') && !deck ? null : orient.value, margins: margins.value === 'normal' ? null : margins.value });
      [paper, orient, margins].forEach((s) => s.addEventListener('change', save));
      // every page of the document, one under the other: the content is cut at the page height (an approximation of the real page breaks)
      const preview = h('div.md-print-preview');
      const SIZES = Object.fromEntries(Object.entries(MD.PAPERS).map(([k, v]) => [k, v.mm.map((m) => Math.round(m * 96 / 25.4))]));
      const MARGINS = Object.fromEntries(Object.entries(MD.MARGINS).map(([k, v]) => [k, [Math.round(v.mm * 96 / 25.4), Math.round(v.mm * 96 / 25.4)]]));
      const drawPreview = () => {
        const [pw0, ph0] = SIZES[paper.value] || SIZES.a4;
        const land = orient.value === 'landscape';
        const pw = land ? ph0 : pw0, ph = land ? pw0 : ph0;
        const [mx, my] = MARGINS[margins.value] || MARGINS.normal;
        const inner = ph - 2 * my, cw = pw - 2 * mx;
        const shownW = land ? 560 : 420, k = shownW / pw;
        const src = document.getElementById('ml-content');
        const measure = src.cloneNode(true);
        measure.removeAttribute('id');
        Object.assign(measure.style, { position: 'absolute', visibility: 'hidden', left: '-99999px', top: '0', width: cw + 'px', margin: '0', maxWidth: 'none' }); measure.style.setProperty('padding', '0', 'important');
        document.body.append(measure);
        const total = Math.max(measure.scrollHeight, 1);
        measure.remove();
        const n = Math.max(1, Math.ceil(total / inner));
        const pages = [];
        for (let i = 0; i < n; i++) {
          const c = src.cloneNode(true);
          c.removeAttribute('id');
          Object.assign(c.style, { position: 'absolute', left: mx * k + 'px', width: cw + 'px', margin: '0', maxWidth: 'none', transformOrigin: '0 0', transform: 'scale(' + k + ')' });
          const win = h('div', { style: { position: 'absolute', left: '0', right: '0', top: my * k + 'px', height: inner * k + 'px', overflow: 'hidden' } });
          c.style.top = -i * inner * k + 'px'; c.style.setProperty('padding', '0', 'important');
          win.append(c);
          pages.push(h('div.md-print-sheet', { style: { width: shownW + 'px', height: ph * k + 'px' } }, win, h('span.md-print-no', (i + 1) + ' / ' + n)));
        }
        preview.replaceChildren(h('div.md-print-pages', pages));
      };
      [paper, orient, margins].forEach((s) => s.addEventListener('change', drawPreview));
      setTimeout(drawPreview, 0);
      return h('div.md-bs-content', h('h1.md-bs-h1', 'Print'),
        h('div.md-print',
          h('div.md-print-opts',
            h('button.md-big-btn', { onclick: () => { MD.hideRecentPage(); if (MD.backstageOpen()) MD.closeBackstage(); setTimeout(() => ML.print(), 50); } }, MD.icon('printer', 36), h('span', 'Print')),
            h('p.md-hint', 'Choose “Save as PDF” (or “Print to File”) in the print dialog to make a PDF.'),
            MD.field('Paper', paper), MD.field('Orientation', orient), MD.field('Margins', margins),
            deck ? h('p.md-hint', 'Slides print one per page; speaker notes print under their slide in portrait, or on the next page in landscape.') : h('p.md-hint', 'Page breaks: Insert › Page break (' + MD.keyLabel('Mod+Enter') + ').')),
          preview));
    },

    async export() {
      const card = (icon, title, desc, run) => { const b = h('button.md-export-card', h('span.md-export-ic', MD.icon(icon, 32)), h('span', h('b', title), h('small', desc))); b.addEventListener('click', run); return b; };
      return h('div.md-bs-content', h('h1.md-bs-h1', 'Export'),
        h('div.md-export',
          card('web', 'Web page (.html)', 'One self-contained file with the rendered diagrams, math and styles. Opens in any browser.', () => MD.exportHtml()),
          card('pdf', 'PDF', 'Print with “Save as PDF”. Uses the page size, margins and theme of the document.', () => MD.exportPdf()),
          card('clipboard-rich', 'Copy as formatted text', 'Paste into Word, Outlook, Google Docs or an email with the formatting kept.', () => MD.copyRich())),
        h('p.md-hint', 'To save the Markdown under another name, or as a template, use File › Save As.'));
    },

    /** The Markdown settings of the start screen (Settings › Markdown), one section: code, fonts, editor or preview. */
    async options(which) {
      const P = MD.app.prefs;
      const ui = P.ui || {}, rd = P.render || {};
      const sec = (title, ...kids) => h('section.md-opt-sec', h('h2', title), ...kids);
      const cb = (label, key, hint, render) => { const c = MD.checkbox(label, render ? rd[key] ?? defaultsR[key] : MD.pref(key), hint); c.input.addEventListener('change', () => (render ? MD.setRenderPref(key, c.input.checked) : MD.setPref(key, c.input.checked))); return c; };
      const sel = (label, key, options, hint, render) => { const s = MD.select(options, render ? rd[key] ?? defaultsR[key] : MD.pref(key)); s.addEventListener('change', () => (render ? MD.setRenderPref(key, s.value) : MD.setPref(key, s.value))); return MD.field(label, s, hint); };
      const txt = (label, key, placeholder, hint, render) => { const i = h('input.md-input', { value: (render ? rd[key] : ui[key]) || '', placeholder: placeholder || '', spellcheck: false, 'data-pref': key }); i.addEventListener('change', () => (render ? MD.setRenderPref(key, i.value.trim() || null) : MD.setPref(key, i.value.trim() || null))); return MD.field(label, i, hint); };
      const defaultsR = { breaks: false, typographer: false, emoji: true, enableScriptExecution: false, scrollSync: true };
      const sections = {
        fonts: () => docFontsSection(sec),
        editor: () => sec('Editor',
          sel('Font', 'editorFont', [['mono', 'Monospace (JetBrains Mono)'], ['sans', 'Sans serif (Source Sans 3)'], ['serif', 'Serif (Source Serif 4)']]),
          sel('Font size', 'editorFontSize', [12, 13, 14, 15, 16, 17, 18, 20, 22].map((n) => [n, n + ' px'])),
          cb('Line numbers', 'lineNumbers'), cb('Word wrap', 'wrap'), cb('Check spelling as you type', 'spellcheck'), cb('Close brackets and quotes automatically', 'closeBrackets'),
          cb('Save automatically while I type (saved documents)', 'autosave', 'Unsaved documents are always kept for recovery.')),
        preview: () => sec('Preview',
          cb('Scroll the preview with the cursor', 'sync'),
          sel('Equation', 'math', [['katex', 'KaTeX (fast)'], ['mathjax', 'MathJax (more complete LaTeX)']], null, true),
          sel('Diagram theme', 'mermaidTheme', [['auto', 'Follow the appearance'], ['default', 'Default'], ['neutral', 'Neutral'], ['forest', 'Forest'], ['dark', 'Dark'], ['base', 'Base']], null, true),
          sel('Front matter', 'frontMatter', [['none', 'Hidden'], ['table', 'As a table'], ['code', 'As YAML']], 'The front matter is the block between two --- lines at the very top of a document, with its title, author, fonts and other properties. Choose how it shows in the preview.', true),
          cb('A single line break starts a new line', 'breaks', 'Off: a blank line starts a new paragraph (standard Markdown).', true),
          cb('Smart quotes and dashes', 'typographer', 'Straight quotes become curly quotes (“like this”), -- becomes an en dash (–), --- an em dash (—) and ... an ellipsis (…).', true),
          cb('Emoji shortcodes (:smile:)', 'emoji', null, true)),
        code: () => {
          const tools = {};
          MD.api('/api/tools').then((t) => {
            Object.assign(tools, t);
            const set = (key, v) => { const i = document.querySelector('.md-options [data-pref="' + key + '"]'); if (i && v && !i.value) i.placeholder = v + '  (detected)'; };
            set('python', t.python); set('java', t.java); set('plantumlJar', t.plantumlJar);
          }).catch(() => {});
          return sec('Code, diagrams and media',
          cb('Run code chunks', 'enableScriptExecution', 'Runs the code blocks of every language (Python, JavaScript, Java, C, Rust, SQL, …) on this computer and shows the outcome on the Result button. The program of that language must be installed. Only turn on for documents you trust.', true),
          txt('Python', 'python', 'python3 (or the folder\'s .venv)', null, true),
          sel('PlantUML', 'plantumlRender', [['local', 'On this computer (Java + plantuml.jar)'], ['online', 'Online (plantuml.com)'], ['auto', 'Local when available, else online']], 'Mermaid, Graphviz, charts and math never leave this computer.', true),
          txt('Java', 'java', 'detected automatically', 'Path to java, or to the JDK folder. Leave empty to detect Homebrew, Temurin and other installs.', true),
          txt('plantuml.jar', 'plantumlJar', 'detected automatically', null, true),
          txt('Kroki server', 'krokiServer', 'https://kroki.io', 'Only used by ```kroki-… blocks.', true));
        },
      };
      return h('div.md-bs-content.md-options', (sections[which] || sections.editor)());
    },

    async about() {
      const ext = (url, label) => h('a', { href: url, onclick: (e) => { e.preventDefault(); MD.openExternal(url); } }, label || url);
      return h('div.md-bs-content.md-about',
        h('div.md-about-head', h('span.md-about-logo', MD.icon('logo', 72)), h('div', h('h1', 'Glyphra'), h('p', 'Version ' + MD.app.version + ' · ' + MD.app.platform), h('p.md-hint', 'Write in Markdown, get Word-style documents and PowerPoint-style slides.'))),
        h('h2', 'Built from'),
        h('ul',
          h('li', h('b', 'WordCraft'), ' — the application template: workspace layout, the ribbon and File view, design tokens, conventions (MIT OR Apache-2.0, © ArtCraft Team and the WordCraft contributors). ', ext('https://github.com/storytold/wordcraft')),
          h('li', h('b', 'MarkDown Live'), ' — the Markdown renderer and live preview: diagrams, math, charts, CSV, code chunks, media, slides (MIT, © Kris Dugardyn).')),
        h('h2', 'Open-source components'),
        h('p.md-hint', 'comrak, tao, wry, CodeMirror, Mermaid, KaTeX, MathJax, highlight.js, Chart.js, Vega, Plotly, Viz.js (Graphviz), WaveDrom, flowchart.js, SmilesDrawer, Mol*, morphdom. Fonts: Inter, Source Sans 3, Source Serif 4, JetBrains Mono (SIL Open Font License). See THIRD_PARTY_NOTICES.md.'),
        h('p.md-hint', 'Glyphra is independent and not affiliated with Microsoft. Word and PowerPoint are trademarks of Microsoft Corporation, named only to describe the kind of documents the templates resemble.'),
        h('div.md-bs-toolbar', h('button.md-btn', { onclick: () => MD.run('help.shortcuts') }, MD.icon('keyboard', 18), 'Keyboard shortcuts'), h('button.md-btn', { onclick: () => MD.run('help.markdown') }, MD.icon('help', 18), 'Markdown tour')));
    },
  };
})();
