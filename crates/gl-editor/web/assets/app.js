/* mdcraft — the application: the open document, files, views, panes, status bar,
 * preferences, export and the native shell's events. Loaded last. */
(function () {
  'use strict';
  const MD = window.MD;
  const ML = window.ML;
  const E = MD.editor;
  const { h } = MD;
  const $ = (id) => document.getElementById(id);
  const content = $('ml-content');

  // ================================================================== preferences
  const DEFAULTS = { darkPage: false, wrap: true, lineNumbers: false, spellcheck: true, sync: true, appearance: 'system', editorFont: 'mono', editorFontSize: 15,
    view: 'split', nav: false, navTab: 'outline', ribbonCollapsed: false, autosave: false, closeBrackets: false, startup: 'start', zoom: 1, split: 50 };
  MD.pref = (k) => { const ui = (MD.app && MD.app.prefs && MD.app.prefs.ui) || {}; return k in ui ? ui[k] : DEFAULTS[k]; };
  let prefTimer = null, prefPatch = {};
  MD.setPref = (k, v) => {
    MD.app.prefs.ui[k] = v;
    prefPatch[k] = v;
    clearTimeout(prefTimer);
    prefTimer = setTimeout(() => { const p = prefPatch; prefPatch = {}; MD.api('/api/prefs', { ui: p }).catch((e) => MD.toast(e.message)); }, 300);
    applyPref(k);
    MD.refreshRibbon();
  };
  MD.setRenderPref = async (k, v) => {
    try { MD.app.prefs = await MD.api('/api/prefs', { render: { [k]: v } }); } catch (e) { MD.toast(e.message); }
    if (k === 'math') { try { localStorage.removeItem('ml.math'); } catch (e) { /* ignore */ } ML.rerender(); }
  };
  // the general theme setting of Glyphra decides how every tab looks
  MD.applyAppearance = () => { applyPref('appearance'); MD.refreshRibbon(); };
  function applyPref(k) {
    const v = MD.pref(k);
    switch (k) {
      case 'wrap': case 'lineNumbers': case 'spellcheck': case 'closeBrackets': E.setOption(k, !!v); break;
      case 'sync': ML.setSync(!!v); break;
      case 'appearance': {
        const dark = v === 'dark' || ((!v || v === 'system') && matchMedia('(prefers-color-scheme: dark)').matches);
        document.documentElement.dataset.ui = dark ? 'dark' : 'light';
        // the colour family of Settings (Solarized, Plus); Modern is the page's own palette
        const gt = MD.gt && (dark ? MD.gt.dark : MD.gt.light);
        if (gt && /^(solarized|light-plus|dark-plus)/.test(gt)) document.documentElement.dataset.gt = gt; else delete document.documentElement.dataset.gt;
        if (MD.isNative()) MD.native('theme', { dark });
        break;
      }
      case 'darkPage': ML.setThemePref(v ? 'dark' : 'light'); break;
      case 'editorFont': case 'editorFontSize': {
        const fam = { mono: '"JetBrains Mono", ui-monospace, Menlo, Consolas, monospace', sans: '"Source Sans 3", "Segoe UI", sans-serif', serif: '"Source Serif 4", Georgia, serif' }[MD.pref('editorFont')] || 'monospace';
        $('md-editor').style.setProperty('--ed-font', fam);
        $('md-editor').style.setProperty('--ed-size', MD.pref('editorFontSize') + 'px');
        break;
      }
      case 'ribbonCollapsed': document.body.classList.toggle('md-ribbon-collapsed', !!v); $('md-collapse').innerHTML = MDIcons.icon(v ? 'chevron-down' : 'chevron-up', 18); break;
      case 'split': $('md-main').style.setProperty('--split', v + '%'); break;
      default: break;
    }
  }

  // ================================================================== the document
  const doc = MD.doc = { open: false, path: '', name: '', saved: false, dirty: false, key: '', lastSaved: null };
  let lastPristine = false;
  let untitledN = { document: 0, spreadsheet: 0, presentation: 0 };
  // The three kinds of file: a document (.mdd), a spreadsheet (.mds), a presentation (.mdp); each
  // has a template type (.mtd, .mts, .mtp).
  const FAMILY = {
    document: { ext: 'mdd', tpl: 'mtd', label: 'Markdown document', untitled: 'Untitled Document' },
    spreadsheet: { ext: 'mds', tpl: 'mts', label: 'Markdown spreadsheet', untitled: 'Untitled Spreadsheet' },
    presentation: { ext: 'mdp', tpl: 'mtp', label: 'Markdown presentation', untitled: 'Untitled Presentation' },
  };
  MD.FAMILY = FAMILY;
  const pad2 = (n) => String(n).padStart(2, '0');
  /** The name of a new document that has no file yet: “Untitled Document 01.mdd”. */
  const untitledName = (kind) => FAMILY[kind].untitled + ' ' + pad2(++untitledN[kind]) + '.' + FAMILY[kind].ext;
  const PKG_RE = /\.(mdd|mtd|mdt|mtt|mds|mts|mdp|mtp)$/i;
  const OPEN_RE = /\.(md|markdown|mdown|mkd|txt|mdd|mtd|mdt|mtt|mds|mts|mdp|mtp)$/i;
  MD.isPackagePath = (p) => PKG_RE.test(p || '');

  function newKey() { return Date.now().toString(36) + Math.random().toString(36).slice(2, 8); }
  function setDoc(fields, text) {
    Object.assign(doc, { open: true, dirty: false, lastSaved: null }, fields);
    if (!doc.key) doc.key = newKey();
    E.set(text);
    doc.initial = E.get();
    lastPristine = false;
    pushNow();
    updateTitle();
    updateStatus();
    if (MD.backstageOpen()) MD.closeBackstage();
    document.body.classList.toggle('md-no-document', false);
    MD.refreshRibbon();
    setTimeout(() => E.focus(), 30);
    scheduleRecoveryWrite(); // the hidden copy exists as long as the document is open
  }

  /** Asks to save a changed document. Resolves true when it's fine to go on. */
  MD.confirmDiscard = async () => {
    if (!doc.open || !doc.dirty) return true;
    const v = await MD.dialog({
      title: 'Glyphra',
      body: h('div', h('p.md-dlg-text', h('b', 'Do you want to save the changes to “' + doc.name + '”?')), h('p.md-hint', 'Your changes will be lost if you don’t save them.')),
      buttons: [{ label: 'Don’t Save', value: 'discard', left: true }, { label: 'Cancel', value: null }, { label: 'Save', value: 'save', primary: true }],
    });
    if (v === 'save') return await MD.save();
    if (v === 'discard') { discardAutosave(); return true; }
    return false;
  };

  /**
   * The template text with the default fonts from Options added to its front matter
   * (mainfont, monofont, fontsize, monofontsize; keys the template sets itself are kept). Presentations get
   * the fonts but not the size: slides size their text themselves.
   */
  MD.withDefaultFonts = (text, kind) => {
    const want = [['mainfont', MD.pref('docMainfont')], ['monofont', MD.pref('docMonofont')]];
    if (kind !== 'presentation') want.push(['fontsize', MD.pref('docFontsize')], ['monofontsize', MD.pref('docMonofontsize')]);
    const add = want.filter(([, v]) => v);
    if (!add.length) return text;
    const m = /^---\r?\n([\s\S]*?)\r?\n(---|\.\.\.)\r?\n?/.exec(text);
    const has = (k) => m && new RegExp('^' + k + '\\s*:', 'm').test(m[1]);
    const lines = add.filter(([k]) => !has(k)).map(([k, v]) => k + ': ' + v);
    if (!lines.length) return text;
    if (m) return text.slice(0, m.index) + '---\n' + m[1] + '\n' + lines.join('\n') + '\n' + m[2] + '\n' + text.slice(m.index + m[0].length);
    return '---\n' + lines.join('\n') + '\n---\n\n' + text;
  };

  /** A new document from one of the user's templates (.mtd / .mts / .mtp). */
  MD.newFromUserTemplate = async (path) => {
    if (!(await MD.confirmDiscard())) return;
    let t;
    try { t = await MD.api('/api/user-template?path=' + encodeURIComponent(path)); } catch (e) { MD.toast(e.message); return; }
    const kind = FAMILY[t.kind] ? t.kind : 'document';
    const name = untitledName(kind);
    setDoc({ path: MD.join(MD.app.documents, name), name, saved: false, key: newKey(), template: null, newTemplate: false }, t.text);
    if (kind === 'presentation' && MD.currentTab() === 'home') MD.selectTab('slides');
  };
  /** A new document made by the app that hosts the editor: its text and its name (no file yet). */
  MD.newFromText = async (n) => {
    const m = /\.(mdd|mdt|mds|mdp)$/i.exec(n.name || '');
    const kind = m ? (m[1].toLowerCase() === 'mds' ? 'spreadsheet' : m[1].toLowerCase() === 'mdp' ? 'presentation' : 'document') : 'document';
    const name = n.name || untitledName(kind);
    setDoc({ path: MD.join(MD.app.documents, name), name, saved: false, key: newKey(), template: null, newTemplate: false }, n.text || '');
    if (kind === 'presentation' && MD.currentTab() === 'home') MD.selectTab('slides');
  };
  /** Starts a new custom template (from the blank document or blank deck); saving it puts it in
   *  the templates folder (Save As, File type: Markdown template). */
  MD.newTemplate = async (kind) => {
    await MD.newFromTemplate(kind === 'presentation' ? 'blank-deck' : 'blank');
    if (!doc.open) return;
    if (kind === 'spreadsheet') {
      const t0 = E.get();
      if (!/^type:\s*spreadsheet\s*$/m.test(t0.slice(0, 600))) E.set(t0.startsWith('---\n') ? t0.replace('---\n', '---\ntype: spreadsheet\n') : '---\ntype: spreadsheet\n---\n\n' + t0);
    }
    const ext = FAMILY[kind].tpl;
    doc.newTemplate = true;
    doc.name = 'New ' + FAMILY[kind].label.replace('Markdown ', '') + ' template.' + ext;
    doc.path = MD.join(MD.app.templatesDir, doc.name);
    updateTitle(); updateStatus();
    MD.toast('A new template: write it, then save it (⌘S) to add it to My templates.', 6000);
  };

  MD.newFromTemplate = async (id) => {
    if (!(await MD.confirmDiscard())) return;
    let t;
    try { t = await MD.api('/api/template?id=' + encodeURIComponent(id)); } catch (e) { MD.toast(e.message); return; }
    const kind = t.kind === 'presentation' ? 'presentation' : 'document';
    const name = untitledName(kind);
    setDoc({ path: MD.join(MD.app.documents, name), name, saved: false, key: newKey(), template: id, newTemplate: false }, MD.withDefaultFonts(t.text, kind));
    if (kind === 'presentation' && MD.currentTab() === 'home') MD.selectTab('slides');
  };

  MD.openPath = async (path) => {
    if (doc.open && doc.saved && doc.path === path) { MD.closeBackstage(); return; }
    if (!(await MD.confirmDiscard())) return;
    let f;
    try { f = await MD.api('/api/file?path=' + encodeURIComponent(path)); } catch (e) { MD.alert('Cannot open', e.message); return; }
    if (f.legacy) {
      // An older MdCraft file (.mdd, or an .mds slide deck): it opens, and is saved as a new file
      // in the new format, so the old one stays as it is.
      const deck = /\.mds$/i.test(f.path) || MD.looksLikeDeck(f.text);
      const fam = deck ? 'presentation' : 'document';
      const stem = f.name.replace(/\.[^.]+$/, '');
      const name = stem + '.' + FAMILY[fam].ext;
      setDoc({ path: MD.join(MD.dirname(f.path), name), name, saved: false, key: newKey(), diskStamp: null, keptOverDisk: false, suggested: name }, f.text);
      doc.dirty = true; updateTitle(); updateStatus();
      MD.toast(name === f.name ? '“' + f.name + '” is an older file. Save it to change it to the new format.' : '“' + f.name + '” is an older file. Save it to keep it as “' + name + '”; the old file stays as it is.', 7000);
      return;
    }
    setDoc({ path: f.path, name: f.name, saved: true, key: newKey(), diskStamp: f.stamp, keptOverDisk: false }, f.text);
    doc.savedText = f.text;
    MD.app.recent = null;
    offerRecovery(f.path);
  };
  MD.looksLikeDeck = (text) => /^\s*<!--\s*slide\s*-->/m.test(text || '');
  /** When an earlier run left unsaved changes of this file (a hidden .<name>.mdd next to it), ask. */
  async function offerRecovery(path) {
    let r = null;
    try { r = await MD.api('/api/autosave/for?path=' + encodeURIComponent(path)); } catch (e) { return; }
    if (!r || !doc.open || doc.path !== path) return;
    clearTimeout(recoveryTimer); // do not overwrite the copy before the question is answered
    const when = MD.fmtDate(r.saved);
    const yes = await MD.confirm('Unsaved changes found', 'Glyphra closed before “' + doc.name + '” was saved (' + when + '). Recover the unsaved changes?', 'Recover', 'Not now');
    if (!yes || !doc.open || doc.path !== path) {
      if (!yes) { await MD.api('/api/autosave/discard', { key: r.key }).catch(() => {}); scheduleRecoveryWrite(); }
      return;
    }
    try {
      const v = await MD.api('/api/autosave/get?key=' + encodeURIComponent(r.key) + '&into=' + encodeURIComponent(path));
      E.set(v.text || '');
      doc.dirty = true; updateTitle(); updateStatus(); pushNow();
      await MD.api('/api/autosave/discard', { key: r.key });
      scheduleRecoveryWrite();
      MD.toast('Recovered the unsaved changes. Save to keep them.', 5000);
    } catch (e) { MD.alert('Cannot recover', e.message); }
  }
  /** The version of a file changed elsewhere, as a new unsaved document (next to the original,
   *  so its pictures still show). */
  MD.openCopy = async (path) => {
    let f;
    try { f = await MD.api('/api/file?recent=0&path=' + encodeURIComponent(path)); } catch (e) { MD.alert('Cannot open', e.message); return; }
    const name = f.name.replace(/\.(md|markdown|mdown|mkd|txt)$/i, '') + ' (changed on disk).md';
    setDoc({ path: MD.join(MD.dirname(f.path), name), name, saved: false, key: newKey(), diskStamp: null, keptOverDisk: false }, f.text);
    doc.dirty = true; updateTitle(); updateStatus();
    MD.toast('The version of “' + f.name + '” changed by another application, as a new document. Save it to keep it.', 6000);
  };

  // ================================================================== changes made by other applications
  // The open file is checked every 1.5 s, when the window gets focus and just before saving.
  // When another application changed it, Glyphra asks what to do with the two versions.
  let diskBusy = false, saving = 0;
  /** Resolves 'same' (nothing to do), 'busy', or the choice made: 'reload', 'merge', 'window', 'keep'. */
  async function checkDisk(beforeSave) {
    if (!doc.open || !doc.saved || !doc.diskStamp) return 'same';
    if (diskBusy) return 'busy';
    if (!beforeSave && (saving || MD.dialogOpen() || (MD.presenting && MD.presenting()))) return 'same'; // ask later
    diskBusy = true;
    try {
      const path = doc.path;
      let st;
      try { st = await MD.api('/api/file/stat?path=' + encodeURIComponent(path)); } catch (e) { return 'same'; }
      if (path !== doc.path || st.stamp === doc.diskStamp) return 'same';
      if (!st.exists) {
        if (doc.diskStamp !== 'missing') {
          doc.diskStamp = 'missing'; doc.keptOverDisk = true; doc.dirty = true; updateTitle(); updateStatus();
          MD.toast('“' + doc.name + '” was moved or deleted by another application. Save to keep it.', 6000);
        }
        return 'same';
      }
      let f;
      try { f = await MD.api('/api/file?recent=0&path=' + encodeURIComponent(path)); } catch (e) { return 'same'; }
      if (path !== doc.path) return 'same';
      const disk = f.text, mine = E.get();
      if (disk === mine || disk === doc.savedText) {
        // only touched, or changed to exactly what is in the editor
        doc.diskStamp = f.stamp;
        if (disk === mine) { doc.savedText = disk; doc.keptOverDisk = false; doc.dirty = false; updateTitle(); updateStatus(); }
        return 'same';
      }
      const dirty = doc.dirty;
      const choice = await MD.dialog({
        title: 'Glyphra',
        width: 600,
        body: h('div',
          h('p.md-dlg-text', h('b', '“' + doc.name + '” was changed by another application.')),
          h('p.md-hint', dirty
            ? 'You also have unsaved changes. Merge combines both versions (conflicts are marked in the text), Reload discards your changes, Open in New Window shows the other version as a new document.'
            : 'Reload shows the new version here. Open in New Window shows it as a new document and keeps this one as it is.')),
        buttons: [
          { label: 'Keep Mine', value: 'keep', left: true },
          MD.isNative() ? { label: 'Open in New Window', value: 'window' } : null,
          { label: dirty ? 'Reload (Discard Mine)' : 'Reload', value: 'reload', primary: !dirty, danger: dirty },
          dirty ? { label: 'Merge', value: 'merge', primary: true } : null,
        ].filter(Boolean),
      }) || 'keep';
      if (path !== doc.path) return 'same';
      if (choice === 'reload') {
        doc.savedText = disk;
        E.replaceAll(disk);
        Object.assign(doc, { diskStamp: f.stamp, keptOverDisk: false, dirty: false });
        discardAutosave();
        MD.toast('Reloaded “' + doc.name + '”. Undo brings your version back.');
      } else if (choice === 'merge') {
        let r;
        try { r = await MD.api('/api/merge', { base: doc.savedText || '', ours: E.get(), theirs: disk }); } catch (e) { MD.alert('Cannot merge', e.message); return 'keep'; }
        doc.savedText = disk;
        E.replaceAll(r.text);
        Object.assign(doc, { diskStamp: f.stamp, keptOverDisk: false, dirty: r.text !== disk });
        if (r.conflicts) {
          E.find('<<<<<<< Your changes');
          MD.alert('Merged with conflicts', (r.conflicts === 1 ? 'One place was' : r.conflicts + ' places were') + ' changed in both versions. Each is marked between “<<<<<<< Your changes” and “>>>>>>> Changed on disk”: keep what you want, remove the markers, then save.');
        } else {
          MD.toast(doc.dirty ? 'Merged both versions. Save to keep the result.' : 'Merged: both versions are the same.', 5000);
        }
      } else {
        if (choice === 'window') MD.native('new-window', { path, copy: true });
        // the editor's version stays; saving it replaces the other one
        Object.assign(doc, { diskStamp: f.stamp, keptOverDisk: true, dirty: true });
      }
      updateTitle(); updateStatus();
      return choice;
    } finally { diskBusy = false; }
  }
  MD.checkDisk = checkDisk;
  setInterval(() => { if (MD.booted) checkDisk(false); }, 1500);
  addEventListener('focus', () => { if (MD.booted) checkDisk(false); });
  MD.openRecovered = async (v) => {
    if (!(await MD.confirmDiscard())) return;
    const name = v.name || 'Recovered.md';
    // the recovered file is not at its place any more: it is a new document with its name
    const fam = /\.(mds|mdp)$/i.test(name) ? (/\.mds$/i.test(name) ? 'spreadsheet' : 'presentation') : 'document';
    const shown = /\.(md|markdown|mdown|mkd|txt)$/i.test(name) ? name : name;
    setDoc({ path: v.path && v.path !== '' ? v.path : MD.join(MD.app.documents, shown), name: shown, saved: false, key: newKey(), suggested: PKG_RE.test(shown) ? shown : null }, v.text || '');
    void fam;
    doc.dirty = true; updateTitle(); updateStatus();
    scheduleRecoveryWrite();
    MD.toast('Recovered “' + name + '”. Save it to keep it.', 5000);
  };

  /** The file formats of the Open window: all, then each one by itself (a template format shows the templates folder). */
  MD.openTypes = () => {
    const all = ['md', 'markdown', 'mdown', 'mkd', 'txt', 'mdd', 'mdt', 'mds', 'mdp'];
    const T = MD.app.templatesDir;
    return [
      { label: 'All markdown files (.md, .mdd, .mds and .mdp)', ext: 'md', exts: all, dir: null },
      { label: 'Standard markdown (.md)', ext: 'md', exts: ['md', 'markdown', 'mdown', 'mkd', 'txt'], dir: null },
      { label: 'Markdown document (.mdd)', ext: 'mdd', exts: ['mdd', 'mdt'], dir: null },
      { label: 'Markdown spreadsheet (.mds)', ext: 'mds', exts: ['mds'], dir: null },
      { label: 'Markdown presentation (.mdp)', ext: 'mdp', exts: ['mdp'], dir: null },
      { label: 'Markdown document templates (.mtd)', ext: 'mtd', exts: ['mtd', 'mtt'], dir: T, template: true },
      { label: 'Markdown spreadsheet templates (.mts)', ext: 'mts', exts: ['mts'], dir: T, template: true },
      { label: 'Markdown presentation templates (.mtp)', ext: 'mtp', exts: ['mtp'], dir: T, template: true },
    ];
  };
  /** The Open dialog for a templates folder: no places at the left, only the template formats. */
  MD.openTemplateDialog = async (dir) => {
    const t = (label, ext, exts) => ({ label, ext, exts, dir, template: true });
    const r = await MD.fileDialog({
      title: 'Templates', mode: 'open', name: '', dir, noPlaces: true, type: 0,
      types: [t('All templates (.mtd, .mts, .mtp)', 'mtd', ['mtd', 'mtt', 'mts', 'mtp']), t('Markdown document templates (.mtd)', 'mtd', ['mtd', 'mtt']),
        t('Markdown spreadsheet templates (.mts)', 'mts', ['mts']), t('Markdown presentation templates (.mtp)', 'mtp', ['mtp'])],
    });
    if (r && r.path) MD.uiOpen(r.path);
  };
  MD.openDialog = async () => {
    const r = await MD.fileDialog({ title: 'Open', mode: 'open', name: '', dir: doc.saved && !MD.isTemplatePath(doc.path) ? MD.dirname(doc.path) : MD.app.documents, types: MD.openTypes(), type: 0 });
    if (r && r.path) MD.uiOpen(r.path);
  };

  MD.suggestName = () => {
    if (doc.suggested) return doc.suggested;
    if (doc.saved || doc.newTemplate) return doc.name;
    const fm = E.frontMatter();
    let t = fm.title || (/^#\s+(.+)$/m.exec(E.get().replace(/^---[\s\S]*?\n---\n/, '')) || [])[1] || doc.name.replace(/\.(md|mdd|mtd|mdt|mtt|mds|mts|mdp|mtp)$/i, '');
    t = t.replace(/[\\/:*?"<>|#]+/g, ' ').replace(/\s+/g, ' ').trim().slice(0, 80) || 'Document';
    return t + '.' + FAMILY[MD.family()].ext;
  };

  MD.save = async () => {
    if (!doc.open) return false;
    if (!doc.saved) return await MD.saveAs();
    return await MD.saveTo(doc.path, true);
  };
  // ------------------------------------------------------------------ Save As
  // The system's Save window with a File type: the package of the kind of document (.mdd a
  // document, .mds a spreadsheet, .mdp a presentation), the template of it (.mtd, .mts, .mtp) or,
  // as an extra, a plain Markdown file (.md). A new document is saved with Save As the first time.
  // A template goes to the templates folder of the user (or, when "for all users" is checked, the
  // one for everyone on this computer).
  MD.isTemplatePath = (p) => /\.(mtd|mtt|mts|mtp)$/i.test(p || '');
  MD.saveTypes = () => {
    const f = FAMILY[MD.family()];
    return [
      { label: 'Standard markdown (.md)', ext: 'md', dir: null },
      { label: f.label + ' (.' + f.ext + ')', ext: f.ext, dir: null },
      { label: f.label + ' templates (.' + f.tpl + ')', ext: f.tpl, dir: MD.app.templatesDir, template: true },
    ];
  };
  /** opts.template: preselect the template type (default: when the document is one). */
  MD.saveAs = async (opts) => {
    if (!doc.open) return false;
    const types = MD.saveTypes();
    const isTpl = MD.isTemplatePath(doc.path) || !!doc.newTemplate;
    const asTemplate = opts && opts.template !== undefined ? !!opts.template : isTpl;
    const plain = doc.saved && /\.(md|markdown|mdown|mkd|txt)$/i.test(doc.path);
    const type = asTemplate ? 2 : plain ? 0 : 1;
    const name = MD.suggestName().replace(/\.[\w]+$/, '') + '.' + types[type].ext;
    const dir = asTemplate ? MD.app.templatesDir : (doc.saved && !MD.isTemplatePath(doc.path) ? MD.dirname(doc.path) : MD.app.documents);
    const done = async (p, askedOverwrite) => {
      let target = p;
      const inTemplates = (d) => !!d && (p.startsWith(d + '/') || p.startsWith(d + '\\'));
      // a template only goes to a templates folder, and a normal file never does
      const tplDir = inTemplates(MD.app.templatesDir) || inTemplates(MD.app.systemTemplatesDir);
      if (MD.isTemplatePath(p) && !tplDir) { await MD.alert('Templates', 'A template is kept in your templates folder only.'); return false; }
      if (!MD.isTemplatePath(p) && tplDir) { await MD.alert('Templates folder', 'Only templates are kept in a templates folder.'); return false; }
      const ok = await MD.saveTo(target);
      if (ok && MD.isTemplatePath(target)) {
        doc.newTemplate = false;
        const all = target.startsWith(MD.app.systemTemplatesDir || '\0');
        MD.toast((all ? 'Saved as a template for all users.' : 'Saved as a template.') + ' Find it under File › New › My templates.', 6000);
      }
      return ok;
    };
    const r = await MD.fileDialog({ title: 'Save As', name, dir, types, type, normalDir: doc.saved && !MD.isTemplatePath(doc.path) ? MD.dirname(doc.path) : MD.app.documents });
    if (!r) return false;
    return await done(r.path, true);
  };
  MD.saveTo = async (path, quiet) => {
    // Don't silently overwrite what another application just wrote.
    if (doc.saved && path === doc.path) {
      const c = await checkDisk(true);
      if (c === 'busy' || c === 'reload' || c === 'merge') return false;
    }
    const text = E.get();
    saving++;
    try {
      const r = await MD.api('/api/file/save', { path, text, from: doc.path });
      const moved = r.path !== doc.path;
      // links to files outside the package were changed to point to the copies in it
      let kept = text;
      if (typeof r.text === 'string' && r.text !== text && E.get() === text) { E.set(r.text); kept = r.text; }
      Object.assign(doc, { path: r.path, name: r.name, saved: true, dirty: E.get() !== kept, lastSaved: Date.now(), savedText: kept, diskStamp: r.stamp, keptOverDisk: false, suggested: null });
      if (moved) pushNow();
      discardAutosave();
      scheduleRecoveryWrite();
      updateTitle(); updateStatus();
      if (!quiet) MD.toast('Saved ' + r.name);
      return true;
    } catch (e) { MD.alert('Cannot save', e.message); return false; } finally { saving--; }
  };
  MD.closeDocument = async () => {
    if (!(await MD.confirmDiscard())) return;
    if (MD.isNative()) {
      // the tab (or the window of the document) closes, and Glyphra's own tab (or window, opened again if it was closed) comes to the front
      discardAutosave();
      MD.native('home', {});
      MD.native('quit', {});
      return;
    }
    doc.open = false; doc.dirty = false; doc.path = ''; doc.name = ''; doc.saved = false;
    E.set('');
    content.innerHTML = '';
    document.body.classList.add('md-no-document');
    updateTitle(); updateStatus();
    MD.openBackstage('home');
  };
  // ------------------------------------------------------------------ New / Open from the File view
  // In the desktop app, New and Open go to a new window while this one has a document or deck;
  // an empty window is used for it. (Agents and files opened from Finder keep their own rules.)
  const elsewhere = () => MD.isNative() && (doc.open || MD.embedded);
  const spawn = (args) => { MD.native('new-window', args); if (MD.embedded) return; if (MD.backstageOpen()) MD.closeBackstage(); MD.toast('Opening in a new window…', 2500); };
  MD.uiNew = (id) => (elsewhere() ? spawn({ template: id }) : MD.newFromTemplate(id));
  MD.uiNewFromUserTemplate = (path) => (elsewhere() ? spawn({ userTemplate: path }) : MD.newFromUserTemplate(path));
  MD.uiNewTemplate = (kind) => (elsewhere() ? spawn({ newTemplate: kind }) : MD.newTemplate(kind));
  MD.uiOpen = (path) => {
    if (doc.open && doc.saved && doc.path === path) { MD.closeBackstage(); return; } // already here
    return elsewhere() ? spawn({ path }) : MD.openPath(path);
  };
  MD.newWindow = () => { if (MD.isNative()) MD.native('new-window', {}); else MD.toast('New windows are available in the desktop app'); };

  // ------------------------------------------------------------------ syncing the text with the renderer
  let pushTimer = null;
  function pushNow() {
    clearTimeout(pushTimer);
    if (!doc.open) return;
    MD.api('/api/doc', { path: doc.path, text: E.get() }).catch((e) => console.warn(e));
  }
  let autosaveTimer = null, recoveryTimer = null;
  MD.onEditorChange = () => {
    if (!doc.open) {
      // typing on the empty start canvas makes a new document
      const first = untitledName('document');
      Object.assign(doc, { open: true, path: MD.join(MD.app.documents, first), name: first, saved: false, key: newKey() });
      document.body.classList.remove('md-no-document');
    }
    doc.dirty = doc.savedText === undefined || E.get() !== doc.savedText || !doc.saved || !!doc.keptOverDisk;
    clearTimeout(pushTimer);
    pushTimer = setTimeout(pushNow, 70);
    updateTitle();
    scheduleStatus();
    scheduleRecoveryWrite();
    if (MD.pref('autosave') && doc.saved) { clearTimeout(autosaveTimer); autosaveTimer = setTimeout(() => { if (doc.dirty && doc.saved) MD.saveTo(doc.path, true); }, 2500); }
  };
  // "pristine": the text is what the document started with (or what the file holds). A copy that
  // says so has nothing to recover; it goes when Glyphra closes.
  const isPristine = () => doc.open && E.get() === (doc.saved ? doc.savedText : doc.initial);
  function scheduleRecoveryWrite() {
    clearTimeout(recoveryTimer);
    // the first change: the copy must stop saying "nothing to recover" at once
    if (lastPristine && !isPristine()) { writeAutosave(); return; }
    recoveryTimer = setTimeout(writeAutosave, 4000);
  }
  // The recovery copy is a hidden package (.Untitled Document 01.mdd, or .<name>.mdd next to the
  // document); it is removed when the document is saved or closed.
  function writeAutosave() {
    if (!doc.open) return;
    const pristine = isPristine();
    lastPristine = pristine;
    MD.api('/api/autosave', { key: doc.key, path: doc.path, name: doc.name, text: E.get(), family: MD.family(), pristine }).catch(() => { lastPristine = false; });
  }
  function discardAutosave() { if (doc.key) MD.api('/api/autosave', { key: doc.key, text: null }).catch(() => {}); clearTimeout(recoveryTimer); }

  let cursorTimer = null;
  MD.onEditorCursor = (real) => {
    clearTimeout(cursorTimer);
    cursorTimer = setTimeout(() => {
      // the slide the user is on: set by the cursor (not by loading a text) and by a click on a slide in the result
      if (real !== false && MD.isDeck()) MD.lastSlide = E.currentSlide();
      const p = E.cursorPos();
      $('md-st-pos').textContent = 'Ln ' + p.line + ', Col ' + p.col + (p.sel ? ' (' + p.sel + ' selected)' : '');
      if (MD.pref('sync') && MD.view() === 'split') ML.cursor(p.line - 1);
      MD.refreshRibbon();
      markNavCurrent();
      if (MD.isDeck()) $('md-st-slides').textContent = 'Slide ' + E.currentSlide() + ' of ' + E.slideCount();
    }, 40);
  };

  // pictures dropped or pasted into the editor
  MD.onEditorPaste = () => false;
  MD.onEditorDrop = (e) => {
    if (MD.isNative()) { e.preventDefault(); return true; } // the shell delivers dropped paths
    return false;
  };

  // ================================================================== title and status bar
  MD.updateTitle = () => updateTitle();
  function updateTitle() {
    const name = doc.open ? doc.name : 'Glyphra';
    const t = doc.open ? (doc.dirty ? '• ' : '') + name + ' — Glyphra' : 'Glyphra';
    document.title = t;
    const dn = $('md-docname');
    dn.textContent = doc.open ? name.replace(/\.md$/, '') + (doc.saved ? (doc.dirty ? ' • Edited' : ' • Saved') : ' • Not saved') : '';
    dn.title = doc.saved ? doc.path : 'Not saved yet';
    if (MD.isNative()) MD.native('set-title', { title: t, name, path: doc.open && doc.saved ? doc.path : '', dirty: !!(doc.open && doc.dirty), open: !!doc.open });
    $('md-st-save').textContent = !doc.open ? '' : !doc.saved ? 'Not saved yet' : doc.dirty ? 'Edited' : 'Saved';
  }
  MD.docTitle = () => (E.frontMatter().title || doc.name.replace(/\.(md|mdd|mtd|mdt|mtt|mds|mts|mdp|mtp)$/i, ''));
  ML.docTitle = MD.docTitle;
  ML.isNative = MD.isNative;

  MD.stats = () => {
    const raw = E.get();
    const body = raw.replace(/^---\r?\n[\s\S]*?\r?\n(---|\.\.\.)\r?\n?/, '').replace(/<!--[\s\S]*?-->/g, '');
    const prose = body.replace(/```[\s\S]*?```/g, ' ').replace(/[#>*_`~=|\-[\]()!]+/g, ' ');
    const words = (prose.match(/[\p{L}\p{N}][\p{L}\p{N}'’-]*/gu) || []).length;
    const slides = E.slideCount();
    return {
      words, chars: body.length, charsNoSpace: body.replace(/\s/g, '').length,
      paragraphs: body.split(/\n\s*\n/).filter((p) => p.trim()).length, headings: (body.match(/^#{1,6}\s/gm) || []).length,
      lines: raw.split('\n').length, slides, readMin: Math.max(1, Math.round(words / 230)), speakMin: Math.max(1, Math.round(words / 130)),
    };
  };
  let statusTimer = null;
  function scheduleStatus() { clearTimeout(statusTimer); statusTimer = setTimeout(updateStatus, 250); }
  function updateStatus() {
    if (!doc.open) { $('md-st-words').textContent = ''; $('md-st-pos').textContent = ''; $('md-st-slides').hidden = true; return; }
    if (MD.onDocChanged) MD.onDocChanged();
    const s = MD.stats();
    $('md-st-words').textContent = s.words.toLocaleString() + ' word' + (s.words === 1 ? '' : 's');
    $('md-st-slides').hidden = !s.slides;
    if (s.slides) $('md-st-slides').textContent = 'Slide ' + E.currentSlide() + ' of ' + s.slides;
    updateTitle();
  }

  // ================================================================== views and panes
  const main = $('md-main');
  MD.view = () => main.dataset.view;
  const PREVIEW_ONLY = ['read', 'page', 'booklet', 'slides', 'notes'];
  MD.setView = (v) => {
    main.dataset.view = v;
    document.body.classList.toggle('md-booklet', v === 'booklet');
    if (MD.pref('view') !== v) MD.setPref('view', v);
    if (!PREVIEW_ONLY.includes(v)) setTimeout(() => E.view.requestMeasure(), 0);
    // the sheets of the preview are separate only in the page and booklet views
    setTimeout(() => { try { ML.hf && ML.hf.update(); } catch (e) { /* later */ } }, 30);
    MD.refreshRibbon();
  };
  /** The view buttons of the status bar follow the kind of file: pages and booklet for documents, slides for presentations. */
  MD.syncViews = () => {
    const deck = MD.isDeck();
    for (const b of document.querySelectorAll('.md-st-views [data-for]')) b.hidden = (b.dataset.for === 'deck') !== deck;
    const v = main.dataset.view;
    if (deck && (v === 'page' || v === 'booklet')) MD.setView('split');
    else if (!deck && (v === 'slides' || v === 'notes')) MD.setView('split');
  };
  // top right: the mode (Editing, Reviewing, Viewing) as a dropdown
  MD.syncModeButton = () => {
    const m = MD.MODES.find((x) => x[0] === MD.mode) || MD.MODES[0];
    $('md-mode-icon').replaceChildren(MD.icon(m[2], 16));
    $('md-mode-label').textContent = m[1];
    $('md-mode-caret').replaceChildren(MD.icon('caret', 10));
  };
  MD.syncModeButton();
  $('md-mode').addEventListener('click', () => MD.menu($('md-mode'), MD.MODES.map(([id, label, icon, tip]) => ({ label, icon, cmd: 'mode.' + id, checked: MD.mode === id, tip }))));
  // the left pane: one of Navigation (headings, figures, tables, sheets, charts, slides), AI Tools, Find & Replace, Comments
  let curPane = null;
  MD.pane = () => curPane;
  MD.navOpen = () => !$('md-nav').hidden && curPane === 'nav';
  MD.setPane = (p) => {
    const was = curPane;
    curPane = p || null;
    // the chat is a pane of this page whose content the desktop draws over it
    if (was === 'chat' && curPane !== 'chat' && MD.chatOpen) MD.native('ai-chat', { open: false });
    if (curPane === 'chat' && !MD.chatOpen) MD.native('ai-chat', { open: true });
    $('md-nav').classList.toggle('chat', curPane === 'chat');
    $('md-nav').hidden = !curPane;
    for (const el of $('md-nav').querySelectorAll(':scope > .md-lp')) el.hidden = el.dataset.pane !== curPane;
    if (curPane !== 'chat' && MD.pref('pane') !== (curPane || '')) MD.setPref('pane', curPane || '');
    if (curPane === 'nav') buildNav();
    else if (curPane && MD.panes && MD.panes[curPane]) MD.panes[curPane].open();
    if (MD.bar) MD.bar.refresh();
    if (curPane !== 'find' && MD.panes && MD.panes.find) MD.panes.find.closed();
    MD.refreshRibbon();
    setTimeout(() => { E.view && E.view.requestMeasure(); MD.reportChat(); }, 0);
  };
  /** Tells the desktop where the chat pane is, so that it can draw the chat there. */
  MD.reportChat = () => {
    if (!MD.isNative()) return;
    const nav = $('md-nav'), show = curPane === 'chat' && !nav.hidden;
    const r = nav.getBoundingClientRect();
    // the colours of the pane, so that the chat drawn over it looks like the other panes
    const cs = getComputedStyle(nav), v = (n) => cs.getPropertyValue(n).trim();
    const bg = [cs.backgroundColor, v('--ui-border'), v('--ui-text'), v('--ui-text-dim'), v('--ui-hover'), cs.fontFamily, v('--ui-checked'), v('--accent-ink'),
      // a menu or dialog of the page that reaches over the pane: the chat steps aside while it is open
      [...document.querySelectorAll('.md-popup:not([hidden]), .md-dialog')].some((p) => {
        const q = p.getBoundingClientRect(), st = getComputedStyle(p);
        if (st.display === 'none' || st.visibility === 'hidden' || +st.opacity === 0 || !p.isConnected) return false;
        return q.width > 0 && q.right > r.left && q.left < r.right && q.bottom > r.top && q.top < r.bottom;
      }) ? '1' : '0'].join('|');
    const key = show ? [r.left, r.top, r.width, innerHeight - r.bottom].map(Math.round).join() + bg : '';
    if (key === lastChatRect) return;
    lastChatRect = key;
    MD.native('chat-rect', { show, x: r.left, y: r.top, w: r.width, h: innerHeight - r.bottom, bg });
  };
  let lastChatRect = null;
  new ResizeObserver(() => MD.reportChat()).observe($('md-nav'));
  window.addEventListener('resize', () => MD.reportChat());
  // the pane moves when the ribbon changes height, which no observer of the pane itself sees
  setInterval(() => { if (curPane === 'chat' || lastChatRect) MD.reportChat(); }, 300);
  MD.setNav = (open, tab) => {
    if (tab) setNavTab(tab);
    MD.setPane(open ? 'nav' : null);
  };
  /** The tabs of the navigation pane for this kind of file. */
  MD.navTabs = () => {
    const fam = MD.family();
    return fam === 'spreadsheet' ? [['sheets', 'Sheets'], ['outline', 'Headings'], ['tables', 'Tables'], ['charts', 'Charts'], ['figures', 'Images']]
      : fam === 'presentation' ? [['slides', 'Slides'], ['outline', 'Headings']]
      : [['outline', 'Headings'], ['tables', 'Tables'], ['figures', 'Figures']];
  };
  function renderNavTabs() {
    const tabs = MD.navTabs();
    if (!tabs.some(([id]) => id === navTab)) navTab = tabs[0][0];
    const seg = $('md-nav-tabs');
    if (seg.dataset.fam !== tabs.map((t) => t[0]).join()) {
      seg.dataset.fam = tabs.map((t) => t[0]).join();
      seg.replaceChildren(...tabs.map(([id, label]) => h('button', { dataset: { nav: id } }, label)));
    }
    seg.querySelectorAll('button').forEach((b) => b.classList.toggle('on', b.dataset.nav === navTab));
  }
  function setNavTab(t) {
    navTab = t;
    $('md-nav-tabs').querySelectorAll('button').forEach((b) => b.classList.toggle('on', b.dataset.nav === t));
    if (MD.pref('navTab') !== t) MD.setPref('navTab', t);
    buildNav();
  }
  let navTab = 'outline';
  $('md-nav-tabs').addEventListener('click', (e) => { const b = e.target.closest('[data-nav]'); if (b) setNavTab(b.dataset.nav); });
  $('md-nav-filter').addEventListener('input', () => buildNav());
  MD.refreshNav = () => buildNav();
  $('md-nav-filter').addEventListener('keydown', (e) => { if (e.key === 'Enter') { if (!E.find($('md-nav-filter').value)) MD.toast('Not found'); } });

  function buildNav() {
    if (!MD.navOpen()) return;
    renderNavTabs();
    const body = $('md-nav-body');
    const q = $('md-nav-filter').value.trim().toLowerCase();
    if (navTab === 'slides') {
      const slides = [...content.querySelectorAll('.ml-slide-wrap .ml-slide')];
      if (!slides.length) { body.replaceChildren(h('p.md-empty', 'This document has no slides. Slides › New slide adds one, or Slides › Convert to slides splits it at the headings.')); return; }
      const themeCls = [...content.classList].filter((c) => c.startsWith('theme-'));
      body.replaceChildren(...slides.map((s, i) => {
        const clone = s.cloneNode(true);
        clone.querySelectorAll('canvas, video, iframe, .ml-molstar').forEach((c) => c.replaceWith(h('div.md-thumb-ph')));
        const art = h('article.markdown-body.ml-deck.md-nav-slide-body', clone);
        themeCls.forEach((c) => art.classList.add(c));
        const item = h('button.md-nav-slide', { dataset: { n: i + 1 }, title: 'Slide ' + (i + 1) }, h('span.md-nav-slide-n', String(i + 1)), h('div.md-nav-slide-frame', art));
        return item;
      }));
    } else if (['figures', 'tables', 'sheets', 'charts'].includes(navTab)) {
      const items = (MD.navItems ? MD.navItems(navTab) : []).filter((x) => !q || x.text.toLowerCase().includes(q));
      if (!items.length) { body.replaceChildren(h('p.md-empty', q ? 'Nothing matches.' : ({ figures: 'Pictures (![text](file)) show up here.', tables: 'Tables show up here.', sheets: 'The sheets of this spreadsheet (its headings) show up here.', charts: 'Charts (```chart, ```plotly, ```vega, a mermaid pie or Gantt) show up here.' })[navTab])); return; }
      body.replaceChildren(...items.map((x) => h('button.md-nav-h.l' + (x.level || 1), { dataset: { line: x.line }, title: x.text }, x.text)));
    } else {
      const hs = (ML.state.headings || []).filter((x) => !q || x.text.toLowerCase().includes(q));
      if (!hs.length) { body.replaceChildren(h('p.md-empty', q ? 'No headings match.' : 'Headings (# Title, ## Section…) show up here.')); return; }
      body.replaceChildren(...hs.map((x) => h('button.md-nav-h.l' + x.level, { dataset: { line: x.line, id: x.id }, title: x.text }, x.text)));
    }
    markNavCurrent();
  }
  $('md-nav-body').addEventListener('click', (e) => {
    const s = e.target.closest('.md-nav-slide');
    if (s) { E.goToSlide(+s.dataset.n); scrollPreviewToSlide(+s.dataset.n); return; }
    const hh = e.target.closest('.md-nav-h');
    if (hh) { E.goToLine(+hh.dataset.line - 1); const el = document.getElementById(hh.dataset.id); if (el && MD.view() !== 'write') el.scrollIntoView({ behavior: 'smooth', block: 'start' }); }
  });
  // the Present button of the status bar: a drop-up with the two ways to start
  $('md-st-present').addEventListener('click', () => MD.menu($('md-st-present'), [
    { label: 'Start from the beginning', icon: 'present', cmd: 'slides.present', shortcut: 'F5' },
    { label: 'Start from current slide', icon: 'present-current', cmd: 'slides.presentCurrent', shortcut: 'Shift+F5' },
  ]));
  // a click on a slide in the result makes it the current slide (the status bar, 'From current slide', the commands on it)
  // (on the press of the button, not on the click: a click is lost when the result is redrawn between the press and the release)
  const pickSlide = (e) => {
    if (e.button) return;
    const w = e.target.closest('.ml-slide-wrap');
    if (!w || !MD.isDeck() || e.target.closest('a:not(.anchor), button, input')) return; // the # beside a heading is part of the slide
    const n = +w.dataset.slideN;
    if (!n) return;
    MD.lastSlide = n;
    if (n === E.currentSlide()) return;
    const was = ML.state.sync;
    ML.state.sync = false; // the result stays where it is
    E.selectSlide(n);
    setTimeout(() => { ML.state.sync = was; }, 150);
  };
  content.addEventListener('mousedown', pickSlide);
  content.addEventListener('click', pickSlide);

  function scrollPreviewToSlide(n, now) { const w = content.querySelector('.ml-slide-wrap[data-slide-n="' + n + '"]'); if (w && MD.view() !== 'write') w.scrollIntoView({ behavior: now ? 'auto' : 'smooth', block: 'center' }); }
  MD.scrollToSlide = scrollPreviewToSlide;
  function markNavCurrent() {
    if (!MD.navOpen()) return;
    const body = $('md-nav-body');
    if (navTab === 'slides') {
      const cur = E.currentSlide();
      body.querySelectorAll('.md-nav-slide').forEach((b) => b.classList.toggle('on', +b.dataset.n === cur));
      const on = body.querySelector('.md-nav-slide.on'); if (on) on.scrollIntoView({ block: 'nearest' });
    } else {
      const line = E.cursorLine() + 1;
      let cur = null;
      body.querySelectorAll('.md-nav-h').forEach((b) => { if (+b.dataset.line <= line) cur = b; });
      body.querySelectorAll('.md-nav-h').forEach((b) => b.classList.toggle('on', b === cur));
    }
  }

  // splitter
  (function () {
    const split = $('md-split');
    let drag = false;
    split.addEventListener('mousedown', (e) => { drag = true; e.preventDefault(); document.body.classList.add('md-dragging'); });
    addEventListener('mousemove', (e) => {
      if (!drag) return;
      const r = main.getBoundingClientRect();
      const navW = MD.navOpen() ? $('md-nav').getBoundingClientRect().width : 0;
      const pct = Math.max(20, Math.min(80, ((e.clientX - r.left - navW) / (r.width - navW)) * 100));
      main.style.setProperty('--split', pct.toFixed(1) + '%');
    });
    addEventListener('mouseup', () => { if (!drag) return; drag = false; document.body.classList.remove('md-dragging'); MD.setPref('split', parseFloat(main.style.getPropertyValue('--split')) || 50); });
    split.addEventListener('dblclick', () => { MD.setPref('split', 50); });
  })();

  // preview → editor: double-click a block to edit it
  content.addEventListener('dblclick', (e) => {
    if (window.getSelection && String(window.getSelection()).trim() && !e.target.closest('.ml-slide')) { /* a word selection */ }
    const el = e.target.closest('[data-sourcepos]');
    if (!el) return;
    const m = /^(\d+):/.exec(el.getAttribute('data-sourcepos'));
    if (!m) return;
    if (MD.view() === 'read') MD.setView('split');
    E.goToLine(+m[1] - 1);
  });
  ML.previewKeys = () => false;

  MD.toggleFocus = () => { document.body.classList.toggle('md-focus'); if (document.body.classList.contains('md-focus')) { MD.setView('write'); MD.toast('Focus mode — Esc to leave'); } else MD.setView(MD.pref('view') === 'write' ? 'split' : MD.pref('view')); MD.refreshRibbon(); };
  MD.zoomToWidth = () => {
    const pane = $('ml-scroller').getBoundingClientRect().width;
    const page = MD.isDeck() ? 980 : (MD.view() === 'booklet' ? 2 * pageWidthPx() + 40 : pageWidthPx() + 80);
    ML.setZoom(Math.max(0.5, Math.min(2.5, (pane - 40) / page)));
  };
  function pageWidthPx() { const fm = E.frontMatter(); const w = { a4: 794, letter: 816, a5: 559, legal: 816 }[fm.paper || 'a4'] || 794; return fm.orientation === 'landscape' ? Math.round(w * 1.414) : w; }

  // zoom: status slider ↔ preview
  ML.onZoom = (z) => { $('md-zoom-slider').value = Math.round(z * 100); $('md-zoom-label').textContent = Math.round(z * 100) + '%'; if (Math.abs((MD.pref('zoom') || 1) - z) > 0.001) MD.setPref('zoom', z); };
  $('md-zoom-slider').addEventListener('input', (e) => ML.setZoom(+e.target.value / 100));
  $('ml-scroller').addEventListener('wheel', (e) => { if (e.ctrlKey || e.metaKey) { e.preventDefault(); ML.setZoom(ML.state.zoom + (e.deltaY < 0 ? 0.1 : -0.1)); } }, { passive: false });

  // ================================================================== the rendered document: themes, page setup
  MD.isDeck = () => (ML.lastState && ML.lastState.slides > 0) || (doc.open && E.slideMarkers().length > 0);
  /** 'presentation', 'spreadsheet' (front matter `type: spreadsheet`) or 'document'. */
  MD.family = () => {
    if (!doc.open) return 'document';
    if (MD.isDeck()) return 'presentation';
    return /^type:\s*spreadsheet\s*$/m.test(E.get().slice(0, 800)) ? 'spreadsheet' : 'document';
  };
  MD.currentTheme = () => E.frontMatter().theme || (MD.isDeck() ? 'paper' : 'office');
  MD.currentSlideClass = () => {
    const st = E.slideStarts()[E.currentSlide() - 1];
    if (!st || !st.marker) return '';
    return (/class\s*=\s*"([^"]*)"/.exec(E.view.state.doc.line(st.line).text) || [])[1] || '';
  };
  const pageStyle = h('style', { id: 'md-page-style' });
  document.head.append(pageStyle);
  function applyDocumentLook(s) {
    const meta = s.meta || {};
    const deck = s.slides > 0;
    const known = MD.themes.map((t) => t.id);
    let theme = (meta.theme || '').toLowerCase();
    if (!known.includes(theme)) theme = deck ? 'paper' : 'office';
    const keep = [...content.classList].filter((c) => !/^(theme-|pal-|style-|paper-|margins-|ml-deck$|md-numbered$|md-ml-|md-justify$|md-landscape$)/.test(c));
    const paper = MD.paperOf(meta.paper);
    const margins = MD.marginOf(meta.margins);
    const cls = [...keep, 'theme-' + theme, 'paper-' + paper, 'margins-' + margins];
    const wordOf = (v) => String(v || '').trim().replace(/^["']|["']$/g, '').toLowerCase();
    if (!deck && MD.colorSchemes.some((c) => c.id === wordOf(meta.colors))) cls.push('pal-' + wordOf(meta.colors));
    if (!deck && MD.styleSets.some((c) => c.id === wordOf(meta.styles) && c.id !== 'default')) cls.push('style-' + wordOf(meta.styles));
    if (deck) cls.push('ml-deck');
    if (/^(true|yes|on)$/i.test(meta.numbered || '')) cls.push('md-ml-dec');
    else if (/^(dec|article|chapter|outline)$/i.test(meta.numbered || '')) cls.push('md-ml-' + String(meta.numbered).toLowerCase());
    else if (/^custom$/i.test(meta.numbered || '')) cls.push('md-ml-custom');
    const hn = /^custom$/i.test(meta.numbered || '') && MD.headingExprs ? MD.headingExprs(meta['numbered-levels']) : null;
    for (let k = 1; k <= 6; k++) { if (hn && hn[k - 1]) { content.style.setProperty('--md-hn' + k, hn[k - 1]); content.style.setProperty('--md-tn' + k, hn[k - 1].replace(/counter\(n(\d)/g, 'counter(tn$1')); } else { content.style.removeProperty('--md-hn' + k); content.style.removeProperty('--md-tn' + k); } }
    if (/^(true|yes|on)$/i.test(meta.justify || '')) cls.push('md-justify');
    const landscape = (meta.orientation || (deck ? 'landscape' : 'portrait')).toLowerCase() === 'landscape';
    if (landscape) cls.push('md-landscape');
    content.className = cls.join(' ');
    $('md-page').className = 'md-page-' + (deck ? 'deck' : 'doc') + ' paper-' + paper + (landscape ? ' md-landscape' : '');
    const wm = $('md-watermark');
    wm.hidden = !meta.watermark || deck;
    wm.textContent = meta.watermark || '';
    const [pw, ph] = MD.PAPERS[paper].mm;
    pageStyle.textContent = '@page { size: ' + (landscape ? ph + 'mm ' + pw : pw + 'mm ' + ph) + 'mm; margin: ' + (deck ? '10mm' : MD.MARGINS[margins].mm + 'mm') + '; }';
    // the page on screen: its size from the paper (96 px per inch)
    const px = (mm) => Math.round(mm * 96 / 25.4) + 'px';
    if (deck) { $('md-page').style.removeProperty('--page-w'); $('md-page').style.removeProperty('--page-h'); }
    else { $('md-page').style.setProperty('--page-w', px(landscape ? ph : pw)); $('md-page').style.setProperty('--page-h', px(landscape ? pw : ph)); }
    $('md-st-slides').hidden = !deck;
  }
  const prevUpdate = ML.onUpdate;
  ML.onUpdate = (s) => {
    prevUpdate && prevUpdate(s);
    ML.lastState = s;
    if (!doc.open) return;
    applyDocumentLook(s);
    updateStatus();
    if (MD.navOpen()) { buildNav(); (ML.renderPromise || Promise.resolve()).then(() => { if (navTab === 'slides') buildNav(); }); }
    MD.refreshRibbon();
  };
  ML.onOpenLink = async (path) => {
    if (path === doc.path) return;
    MD.openPath(path);
  };
  MD.openExternal = (url) => { if (MD.isNative()) MD.native('open-external', { url }); else window.open(url, '_blank', 'noopener'); };
  ML.openExternal = MD.openExternal;

  // ================================================================== files from outside (pictures, links)
  /** Picks a file: the native dialog, or the in-app browser. */
  MD.pickFile = async (opts) => {
    if (MD.isNative()) {
      try {
        const filters = opts.extensions ? [[opts.title.replace(/^Insert (a |an )?/i, ''), opts.extensions], ['All files', ['*']]] : [['All files', ['*']]];
        return await MD.native('open-dialog', { title: opts.title, filters, dir: doc.saved ? MD.dirname(doc.path) : MD.app.documents });
      } catch (e) { /* fall through */ }
    }
    return await new Promise((resolve) => {
      let done = false;
      const fb = MD.folderBrowser({ mode: 'open', filter: opts.filter || 'all', dir: doc.saved ? MD.dirname(doc.path) : null, onPick: (p) => { done = true; resolve(p); close(); } });
      let close = () => {};
      MD.dialog({ title: opts.title || 'Choose a file', width: 780, body: fb, buttons: null, onOpen: (d, c) => { close = c; } }).then(() => { if (!done) resolve(null); });
    });
  };
  /** The path to write in the document for a file (relative when possible). */
  MD.docPath = () => doc.path || '';
  MD.relativeAsset = async (p, copy, kind) => {
    try {
      const v = await MD.api('/api/picture', { doc: doc.path, src: p, copy: !!copy, kind: kind || 'picture' });
      if (v.copied) MD.toast(kind === 'file' ? 'Copied the file into the document’s files folder' : 'Copied the picture into the document’s images folder');
      return v.path;
    } catch (e) { return p; }
  };

  // ================================================================== export
  async function fetchText(u) { const r = await fetch(u); return r.ok ? r.text() : ''; }
  async function fontDataUrl(u) {
    try { const r = await fetch(u); const b = await r.blob(); return await new Promise((res) => { const fr = new FileReader(); fr.onload = () => res(fr.result); fr.readAsDataURL(b); }); } catch (e) { return u; }
  }
  /** CSS with url(...) font references replaced by data: URLs (self-contained). */
  async function inlineFonts(css, base, only) {
    const urls = [...new Set([...css.matchAll(/url\(["']?([^"')]+\.woff2)["']?\)/g)].map((m) => m[1]))];
    for (const u of urls) {
      if (only && !only.some((f) => u.includes(f))) continue;
      const abs = u.startsWith('/') ? u : base + u;
      css = css.split(u).join(await fontDataUrl(abs));
    }
    return css;
  }
  /** A standalone HTML page of the rendered document (diagrams as SVG, charts as pictures). */
  MD.buildHtmlPage = async () => {
    const clone = await ML.withTheme('light', async () => { await ML.settled(60000); return ML.cloneRendered(); });
    clone.querySelectorAll('[data-sourcepos]').forEach((e) => e.removeAttribute('data-sourcepos'));
    clone.querySelectorAll('[data-done]').forEach((e) => e.removeAttribute('data-done'));
    const theme = MD.currentTheme();
    const fontsNeeded = { office: ['SourceSans3'], report: ['SourceSerif4', 'SourceSans3'], classic: ['SourceSerif4'], modern: ['Inter'], letter: ['SourceSerif4'], newsletter: ['SourceSans3', 'SourceSerif4'], github: [] }[theme] || ['Inter', 'SourceSans3', 'SourceSerif4'];
    let css = await fetchText('/assets/fonts.css');
    css = css.split('@font-face').filter((b, i) => i === 0 || fontsNeeded.some((f) => b.includes(f)) || b.includes('JetBrains') && clone.querySelector('pre, code')).join('@font-face');
    css = await inlineFonts(css, '/fonts/');
    css += '\n' + await fetchText('/assets/markdown.css') + '\n' + await fetchText('/assets/themes.css') + '\n' + await fetchText('/assets/slides.css') + '\n' + await fetchText('/vendor/hljs/styles/github.min.css');
    if (clone.querySelector('.katex')) css += '\n' + await inlineFonts(await fetchText('/vendor/katex/katex.min.css'), '/vendor/katex/');
    css += '\n' + pageStyle.textContent + '\nbody{margin:0;background:#fff}.markdown-body{margin:0 auto}\n@media screen{.markdown-body:not(.ml-deck){max-width:860px;padding:48px 40px 80px}}';
    const title = MD.docTitle();
    const wm = !$('md-watermark').hidden ? '<div id="md-watermark">' + MD.esc($('md-watermark').textContent) + '</div>' : '';
    return '<!doctype html>\n<html lang="en" data-theme="light">\n<head>\n<meta charset="utf-8">\n<meta name="viewport" content="width=device-width, initial-scale=1">\n<meta name="generator" content="MdCraft ' + MD.app.version + '">\n<title>' + MD.esc(title) + '</title>\n<style>\n' + css + '\n</style>\n</head>\n<body>\n' + wm + '<article class="' + content.className + '">\n' + clone.innerHTML + '\n</article>\n</body>\n</html>\n';
  };
  async function saveText(name, text, ext) {
    if (MD.isNative()) {
      const p = await MD.native('save-dialog', { name, dir: doc.saved ? MD.dirname(doc.path) : MD.app.documents, filters: [[ext.toUpperCase(), [ext]]] }).catch(() => null);
      if (!p) return;
      try { await MD.api('/api/file/save', { path: p, text, recent: false }); MD.toast('Exported ' + MD.basename(p)); } catch (e) { MD.alert('Export failed', e.message); }
      return;
    }
    const a = h('a', { href: URL.createObjectURL(new Blob([text], { type: ext === 'html' ? 'text/html' : 'text/plain' })), download: name });
    document.body.append(a); a.click(); a.remove();
  }
  MD.exportHtml = async () => {
    if (!doc.open) return;
    MD.toast('Preparing the web page…', 20000);
    try { const html = await MD.buildHtmlPage(); await saveText(MD.suggestName().replace(/\.md$/, '') + '.html', html, 'html'); }
    catch (e) { MD.alert('Export failed', e.message || String(e)); }
  };
  /** The export formats: id, name, extension, and the kind of document they belong to ('' = all). */
  MD.exportFormats = [
    ['docx', 'Office Open XML Document', 'docx', 'document'],
    ['odt', 'OpenDocument Text Document', 'odt', 'document'],
    ['txt', 'Plain Text', 'txt', 'document'],
    ['rtf', 'Rich Text Format', 'rtf', 'document'],
    ['xlsx', 'Office Open XML Spreadsheet', 'xlsx', 'spreadsheet'],
    ['ods', 'OpenDocument Spreadsheet', 'ods', 'spreadsheet'],
    ['pptx', 'Office Open XML Presentation', 'pptx', 'presentation'],
    ['odp', 'OpenDocument Presentation', 'odp', 'presentation'],
    ['epub', 'Electronic Publication', 'epub', ''],
    ['html', 'Hypertext Markup Language', 'html', ''],
    ['pdf', 'Portable Document Format', 'pdf', ''],
    // still understood by the exporter, not offered in the list
    ['csv', 'Character-Separated Values', 'csv', 'hidden'],
    ['md', 'Standard Markdown', 'md', 'hidden'],
  ];
  /** Writes the document to `path` in one of the export formats (not PDF: that is the print dialog). */
  MD.exportTo = async (fmt, path) => {
    const f = MD.exportFormats.find((x) => x[0] === fmt);
    if (!f) return;
    MD.toast('Preparing the ' + f[1] + ' file…', 20000);
    try {
      if (fmt === 'html') await MD.api('/api/file/save', { path, text: await MD.buildHtmlPage(), recent: false });
      else await MD.api('/api/export/file', { format: fmt, path, text: E.get(), title: E.frontMatter().title || MD.basename(path).replace(/\.[^.]+$/, ''), base: doc.saved ? MD.dirname(doc.path) : '' });
      MD.toast('Exported ' + MD.basename(path));
    } catch (e) { MD.alert('Export failed', e.message || String(e)); }
  };
  /** File › Export…: a file dialog whose file formats are those of this kind of document. */
  MD.exportDialog = async (prefer) => {
    if (!doc.open) return;
    const fam = MD.family();
    const list = MD.exportFormats.filter((f) => f[3] === fam || f[3] === '');
    const types = list.map((f) => ({ id: f[0], label: f[1] + ' (.' + f[2] + ')', ext: f[2], noFile: f[0] === 'pdf', hint: f[0] === 'pdf' ? 'PDF opens the print dialog: choose “Save as PDF” there.' : '' }));
    const type = Math.max(0, types.findIndex((t) => t.id === prefer));
    const base = MD.suggestName().replace(/\.[^.]+$/, '');
    const r = await MD.fileDialog({ title: 'Export', name: base + '.' + types[type].ext, dir: doc.saved && !MD.isTemplatePath(doc.path) ? MD.dirname(doc.path) : MD.app.documents, types, type });
    if (!r) return;
    const t = types[r.type];
    if (t.id === 'pdf') return MD.exportPdf();
    await MD.exportTo(t.id, r.path);
  };
  MD.exportDocx = () => MD.exportDialog('docx');
  MD.exportPdf = async () => {
    if (MD.backstageOpen()) MD.closeBackstage();
    MD.toast('In the print dialog, choose “Save as PDF” or “Print to File”.', 5000);
    setTimeout(() => ML.print(), 400);
  };
  MD.copyRich = async () => {
    const clone = await ML.withTheme('light', async () => { await ML.settled(30000); return ML.cloneRendered(); });
    const holder = h('div.markdown-body', { contenteditable: 'true', style: { position: 'fixed', left: '-10000px', top: '0', width: '800px', background: '#fff', color: '#000' } });
    holder.className += ' ' + [...content.classList].filter((c) => c.startsWith('theme-')).join(' ');
    holder.innerHTML = clone.innerHTML;
    document.body.append(holder);
    const range = document.createRange(); range.selectNodeContents(holder);
    const sel = getSelection(); sel.removeAllRanges(); sel.addRange(range);
    let ok = false;
    try { ok = document.execCommand('copy'); } catch (e) { ok = false; }
    sel.removeAllRanges(); holder.remove();
    if (!ok) {
      try { await navigator.clipboard.write([new ClipboardItem({ 'text/html': new Blob([clone.innerHTML], { type: 'text/html' }), 'text/plain': new Blob([content.innerText], { type: 'text/plain' }) })]); ok = true; } catch (e) { ok = false; }
    }
    MD.toast(ok ? 'Copied — paste it into Word, an email or a web editor' : 'Copying failed');
  };

  // ================================================================== dialogs
  MD.wordCountDialog = () => {
    const s = MD.stats();
    const sel = E.selectedText();
    const rows = [['Words', s.words], ['Characters (no spaces)', s.charsNoSpace], ['Characters (with spaces)', s.chars], ['Paragraphs', s.paragraphs], ['Lines', s.lines], ['Headings', s.headings]];
    if (s.slides) rows.push(['Slides', s.slides], ['Speaking time', '≈ ' + s.speakMin + ' min']);
    rows.push(['Reading time', '≈ ' + s.readMin + ' min']);
    if (sel) rows.unshift(['Selected words', (sel.match(/[\p{L}\p{N}][\p{L}\p{N}'’-]*/gu) || []).length]);
    MD.dialog({ title: 'Word count', width: 360, body: h('table.md-stats', rows.map(([k, v]) => h('tr', h('th', k), h('td', typeof v === 'number' ? v.toLocaleString() : v)))), buttons: [{ label: 'Close', value: true, primary: true }] });
  };
  MD.accessibilityDialog = () => {
    const text = E.get();
    const lines = text.split('\n');
    const issues = [];
    let inFence = false, lastLevel = 0, h1 = 0;
    lines.forEach((l, i) => {
      if (/^\s*(```|~~~)/.test(l)) { inFence = !inFence; return; }
      if (inFence) return;
      const hm = /^(#{1,6})\s+(.*)$/.exec(l);
      if (hm) {
        const lv = hm[1].length;
        if (lv === 1) h1++;
        if (lastLevel && lv > lastLevel + 1 && !/<!-- slide/.test(lines[i - 2] || '')) issues.push({ line: i, kind: 'Heading level skipped', msg: 'A level-' + lv + ' heading follows a level-' + lastLevel + ' heading. Screen readers use headings to navigate.' });
        if (!hm[2].trim()) issues.push({ line: i, kind: 'Empty heading', msg: 'Give the heading some text.' });
        lastLevel = lv;
      }
      for (const m of l.matchAll(/!\[([^\]]*)\]\(([^)]*)\)/g)) if (!m[1].trim()) issues.push({ line: i, kind: 'Missing alternative text', msg: 'Describe the picture between the brackets: ![a description](' + m[2] + ').' });
      for (const m of l.matchAll(/(?<!!)\[([^\]]*)\]\(([^)]*)\)/g)) {
        const t = m[1].trim().toLowerCase();
        if (!t) issues.push({ line: i, kind: 'Empty link text', msg: 'Links need text that says where they go.' });
        else if (['here', 'click here', 'link', 'this', 'more', 'read more'].includes(t)) issues.push({ line: i, kind: 'Unclear link text', msg: '“' + m[1] + '” doesn’t say where the link goes.' });
      }
      if (/<img\b(?![^>]*\balt=)/i.test(l)) issues.push({ line: i, kind: 'Missing alternative text', msg: 'Add alt="…" to the <img> tag.' });
    });
    if (!h1 && !E.frontMatter().title && !MD.isDeck()) issues.unshift({ line: 0, kind: 'No title', msg: 'Start the document with a # Title or set a title in its properties.' });
    const body = issues.length
      ? h('div.md-a11y', issues.map((x) => { const b = h('button.md-a11y-item', h('b', x.kind), h('span', x.msg), h('small', 'Line ' + (x.line + 1))); b.addEventListener('click', () => { document.querySelector('.md-modal-back')?.remove(); E.goToLine(x.line, true); }); return b; }))
      : h('div.md-a11y-ok', MD.icon('check', 28), h('p', 'No issues found. Nice work!'));
    MD.dialog({ title: 'Accessibility', width: 520, body, buttons: [{ label: 'Close', value: true, primary: true }] });
  };
  MD.shortcutsDialog = () => {
    const groups = {};
    for (const c of MD.commands.values()) if (c.key) { const g = c.id.split('.')[0]; (groups[g] = groups[g] || []).push(c); }
    const names = { file: 'File', edit: 'Editing', format: 'Formatting', insert: 'Insert', slides: 'Slides', review: 'Review', view: 'View', help: 'Help', design: 'Design', table: 'Table' };
    const body = h('div.md-shortcuts', Object.entries(groups).map(([g, list]) => h('section', h('h3', names[g] || g), h('table', list.map((c) => h('tr', h('td', c.label.replace(/…$/, '')), h('td', h('kbd', MD.keyLabel(c.key)))))))));
    body.append(h('section', h('h3', 'Slide show'), h('table', [['Next / previous', '→ ←  Space'], ['Speaker notes', 'N'], ['Black screen', 'B'], ['Go to slide', 'number, Enter'], ['End', 'Esc']].map(([a, b]) => h('tr', h('td', a), h('td', h('kbd', b)))))));
    MD.dialog({ title: 'Keyboard shortcuts', width: 760, body, buttons: [{ label: 'Close', value: true, primary: true }] });
  };
  MD.editProperties = () => MD.openBackstage('info');

  // ================================================================== native shell events
  let openQueue = Promise.resolve();
  window.__mdNative = {
    /** The window's close button: ask about unsaved changes, then let the shell quit. */
    async requestClose() {
      if (MD.presenting()) document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
      if (await MD.confirmDiscard()) { discardAutosave(); MD.native('quit', {}); } else MD.native('close-cancelled', {});
    },
    /** Files dropped on the window or passed on the command line. */
    async dropped(paths) {
      const pics = paths.filter((p) => /\.(png|jpe?g|gif|svg|webp|avif|bmp|heic|heif|tiff?|mp4|webm|mkv|mov|avi|m4v|mp3|wav|ogg|m4a|flac)$/i.test(p));
      const mds = paths.filter((p) => OPEN_RE.test(p));
      const csvs = paths.filter((p) => /\.(csv|tsv)$/i.test(p));
      if (mds.length && !doc.open) { MD.openPath(mds[0]); return; }
      if (mds.length && !pics.length && !csvs.length) { MD.openPath(mds[0]); return; }
      if (!doc.open) await MD.newFromTemplate('blank');
      for (const p of pics) { const rel = await MD.relativeAsset(p, true); const alt = MD.basename(p).replace(/\.\w+$/, '').replace(/[-_]+/g, ' '); E.insertBlock('![' + alt + '](' + (/[\s()]/.test(rel) ? '<' + rel + '>' : rel) + ')'); }
      for (const p of csvs) E.insertBlock('@import "' + await MD.relativeAsset(p, false) + '"');
      for (const p of mds) if (pics.length || csvs.length) E.insert('[' + MD.basename(p) + '](' + await MD.relativeAsset(p, false) + ')');
    },
    /**
     * Files opened from Finder (double-click, Open With, the Dock icon). Each Markdown file gets
     * its own window: the first one this window when it has no document, the others new windows.
     * Finder may send a selection as several events; they are handled one after the other.
     */
    opened(paths) {
      openQueue = openQueue.then(async () => {
        const isMd = (p) => OPEN_RE.test(p);
        const mds = [...new Set(paths.filter(isMd))];
        const others = paths.filter((p) => !isMd(p));
        for (const p of mds) {
          if (doc.open && doc.path === p) continue; // already showing it
          if (!doc.open) await MD.openPath(p); else MD.native('new-window', { path: p });
        }
        if (others.length) await window.__mdNative.dropped(others);
      }).catch((e) => console.warn(e));
      return openQueue;
    },
    open(path) { MD.openPath(path); },
    template(id) { MD.newFromTemplate(id); },
    menu(cmd) { MD.run(cmd); },
  };
  // a browser tab (mdcraft-cli serve) also guards unsaved work
  addEventListener('beforeunload', (e) => { if (!MD.isNative() && doc.open && doc.dirty) { writeAutosave(); e.preventDefault(); e.returnValue = ''; } });

  // ================================================================== boot
  async function boot() {
    try { MD.app = await MD.api('/api/app'); } catch (e) { document.body.textContent = 'mdcraft could not reach its server: ' + e.message; return; }
    MD.app.sep = MD.app.separator || '/';
    if (!MD.app.prefs.ui) MD.app.prefs.ui = {};
    E.create($('md-editor'), { lineNumbers: !!MD.pref('lineNumbers'), wrap: !!MD.pref('wrap'), spellcheck: !!MD.pref('spellcheck'), closeBrackets: !!MD.pref('closeBrackets') });
    ['editorFont', 'ribbonCollapsed', 'split', 'appearance', 'darkPage', 'sync'].forEach(applyPref);
    matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => applyPref('appearance'));
    ML.setZoom(+MD.pref('zoom') || 1);
    main.dataset.view = MD.pref('view') || 'split';
    document.body.classList.toggle('md-booklet', main.dataset.view === 'booklet');
    navTab = MD.pref('navTab') || 'outline';
    if (MD.initSidebar) MD.initSidebar();
    MD.setPane(MD.pref('pane') || (MD.pref('nav') ? 'nav' : null));
    MD.renderRibbon();
    MDIcons.fill(document);
    document.body.classList.add('md-no-document');
    document.body.classList.remove('booting');
    updateTitle();
    const st = MD.app.startup || {};
    if (st.openDialog) MD.showOpenEmbedded();
    else if (st.newPage) await MD.showNewEmbedded();
    else if (st.options) await MD.showOptionsOnly(st.options);
    else if (st.open) await MD.openPath(st.open);
    else if (st.copyOf) await MD.openCopy(st.copyOf);
    else if (st.new) await MD.newFromText(st.new);
    else if (st.userTemplate) await MD.newFromUserTemplate(st.userTemplate);
    else if (st.newTemplate) await MD.newTemplate(st.newTemplate);
    else if (st.template) await MD.newFromTemplate(st.template);
    else if (MD.pref('startup') === 'blank') await MD.newFromTemplate('blank');
    else if (MD.pref('startup') === 'last' && (MD.app.recent || []).find((r) => !r.missing)) await MD.openPath(MD.app.recent.find((r) => !r.missing).path);
    else MD.openBackstage('home');
    if (MD.isNative()) MD.native('ready', {});
    MD.booted = true;
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', boot); else boot();
})();
