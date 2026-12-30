// The bar at the left of the document and the panes it opens: AI Chat, AI Tools, Find & Replace,
// Comments and Navigation (headings, figures and tables; sheets, tables and charts; slides).
(function () {
  'use strict';
  const MD = window.MD = window.MD || {};
  const E = () => MD.editor;
  const h = (...a) => MD.h(...a);
  MD.panes = MD.panes || {};

  // ------------------------------------------------------------------ what the Navigation pane lists
  /** Lines of the document body that are not inside a fenced code block, with their numbers (1-based). */
  function scan(text) {
    const lines = text.split('\n');
    const out = [];
    let fence = null;
    lines.forEach((l, i) => {
      const m = /^\s{0,3}(`{3,}|~{3,})\s*([^\s`]*)/.exec(l);
      if (fence) { if (m && m[1][0] === fence.ch && m[1].length >= fence.len && !m[2]) fence = null; out.push({ n: i + 1, text: l, in: fence }); return; }
      if (m) { fence = { ch: m[1][0], len: m[1].length, lang: (m[2] || '').toLowerCase(), line: i + 1 }; out.push({ n: i + 1, text: l, open: fence }); return; }
      out.push({ n: i + 1, text: l });
    });
    return out;
  }
  const CHART_LANGS = ['chart', 'chartjs', 'chart.js', 'plotly', 'vega', 'vega-lite', 'wavedrom'];
  const MERMAID_CHARTS = /^(pie|xychart|gantt|quadrantChart|timeline|sankey|journey|radar)/i;

  MD.navItems = (kind) => {
    const text = E() ? E().get() : '';
    const rows = scan(text);
    const items = [];
    if (kind === 'figures') {
      for (const r of rows) {
        if (r.in || r.open) continue;
        const re = /!\[([^\]]*)\]\(([^)\s]+)/g;
        let m;
        while ((m = re.exec(r.text))) items.push({ line: r.n, text: m[1].trim() || decodeURIComponent(m[2]).split('/').pop() });
        const hm = /<img\b[^>]*>/i.exec(r.text);
        if (hm && !/!\[/.test(r.text)) items.push({ line: r.n, text: (/alt="([^"]*)"/i.exec(hm[0]) || [])[1] || (/src="([^"]*)"/i.exec(hm[0]) || [, 'image'])[1].split('/').pop() });
      }
      return items.map((x, i) => ({ ...x, text: 'Figure ' + (i + 1) + (x.text ? ': ' + x.text : '') }));
    }
    if (kind === 'tables') {
      for (let i = 0; i < rows.length - 1; i++) {
        const r = rows[i], d = rows[i + 1];
        if (r.in || r.open || d.in || d.open) continue;
        if (/^\s*\|.*\|\s*$/.test(r.text) && /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$/.test(d.text) && (i === 0 || !/^\s*\|/.test(rows[i - 1].text))) {
          const cells = r.text.trim().replace(/^\||\|$/g, '').split('|').map((c) => c.trim()).filter(Boolean);
          items.push({ line: r.n, text: cells.slice(0, 4).join(' · ') + (cells.length > 4 ? ' …' : '') });
        }
      }
      return items.map((x, i) => ({ ...x, text: 'Table ' + (i + 1) + ': ' + x.text }));
    }
    if (kind === 'charts') {
      for (const r of rows) {
        if (!r.open) continue;
        const lang = r.open.lang;
        if (CHART_LANGS.includes(lang)) items.push({ line: r.n, text: lang });
        else if (lang === 'mermaid') {
          const next = rows[r.n] ? rows[r.n].text.trim() : '';
          if (MERMAID_CHARTS.test(next)) items.push({ line: r.n, text: next.split(/\s+/)[0] });
        }
      }
      return items.map((x, i) => ({ ...x, text: 'Chart ' + (i + 1) + ': ' + x.text }));
    }
    if (kind === 'sheets') {
      for (const r of rows) {
        if (r.in || r.open) continue;
        const m = /^(#{1,2})\s+(.+?)\s*#*\s*$/.exec(r.text);
        if (m) items.push({ line: r.n, level: m[1].length, text: m[2] });
      }
      return items;
    }
    return items;
  };

  // ------------------------------------------------------------------ the bar
  const BTN = {
    chat: { icon: 'ai-chat', label: 'AI Chat', pane: 'chat', host: true },
    tools: { icon: 'ai-tools', label: 'AI Tools', pane: 'tools', host: true },
    find: { icon: 'find', label: 'Find & Replace', pane: 'find' },
    comments: { icon: 'comment', label: 'Comments', pane: 'comments' },
    citations: { icon: 'cite', label: 'Citations', pane: 'citations' },
    nav: { pane: 'nav' },
  };
  const navLook = () => {
    const f = MD.family();
    return f === 'spreadsheet' ? { icon: 'table', label: 'Sheets' } : f === 'presentation' ? { icon: 'slides', label: 'Slides' } : { icon: 'nav-pane', label: 'Navigation' };
  };
  MD.bar = {
    el: null,
    refresh() {
      if (!this.el) return;
      const open = !!(E() && document.body && !document.body.classList.contains('md-no-document'));
      this.el.hidden = !open;
      for (const b of this.el.querySelectorAll('button[data-bar]')) {
        const d = BTN[b.dataset.bar];
        if (d.pane) b.classList.toggle('on', MD.pane() === d.pane);
        if (b.dataset.bar === 'nav') {
          const l = navLook();
          if (b.dataset.icon !== l.icon) { b.dataset.icon = l.icon; b.replaceChildren(MD.icon(l.icon, 20)); }
          b.title = l.label;
        }
      }
    },
  };
  MD.initSidebar = () => {
    const bar = document.getElementById('md-bar');
    MD.bar.el = bar;
    const native = MD.isNative();
    const btn = (id) => {
      const d = BTN[id];
      const l = id === 'nav' ? navLook() : d;
      const b = h('button.md-bar-btn', { title: l.label, dataset: { bar: id, icon: l.icon } }, MD.icon(l.icon, 20));
      b.addEventListener('click', () => {
        MD.setPane(MD.pane() === d.pane ? null : d.pane);
      });
      return b;
    };
    bar.replaceChildren(...[native ? btn('chat') : null, native ? btn('tools') : null, native ? h('hr') : null, btn('comments'), h('hr'), btn('find'), btn('nav'), btn('citations')].filter(Boolean));
    MD.bar.refresh();
    if (native) MD.native('ai-tools-list');
    // the bar shows with the first document; the Navigation button follows the kind of file
    new MutationObserver(() => MD.bar.refresh()).observe(document.body, { attributes: true, attributeFilter: ['class'] });
  };
  MD.onDocChanged = () => {
    if (MD.bar) MD.bar.refresh();
    const p = MD.pane();
    if (p === 'comments') MD.panes.comments.render();
    if (p === 'citations') MD.panes.citations.render();
    if (p === 'nav') MD.refreshNav && MD.refreshNav();
    if (p === 'tools') MD.panes.tools.render();
  };
  const head = (title) => h('div.md-pane-head', h('strong.md-pane-title', title), h('button.md-icon-btn', { title: 'Close', onclick: () => MD.setPane(null) }, MD.icon('x', 16)));
  const lp = (name) => document.querySelector('#md-nav > .md-lp[data-pane="' + name + '"]');

  // ------------------------------------------------------------------ AI Tools
  MD.panes.tools = {
    open() { this.render(); if (MD.isNative() && !MD.aiTools) MD.native('ai-tools-list'); },
    render() {
      const root = lp('tools');
      if (!root) return;
      const fam = MD.family();
      const accent = fam === 'spreadsheet' ? 'sheet' : fam === 'presentation' ? 'slides' : 'doc';
      const secs = (MD.aiTools || []).filter((s) => s.accent === accent || s.accent === 'other');
      const body = h('div.md-lp-body');
      if (!MD.aiTools) body.append(h('p.md-empty', MD.isNative() ? 'Loading the tools…' : 'AI Tools are in the Glyphra app.'));
      for (const s of secs) {
        body.append(h('div.md-colors-label', s.title));
        for (const t of s.tools) {
          const b = h('button.md-tool', { title: t.desc }, h('span.md-tool-ico.' + s.accent, s.letter), h('span.md-tool-tx', h('span.md-tool-title', t.title), h('span.md-tool-desc', t.desc)));
          b.addEventListener('click', () => MD.native('ai-tool', { title: t.key }));
          body.append(b);
        }
      }
      root.replaceChildren(head('AI Tools'), body);
    },
  };

  // ------------------------------------------------------------------ Find & Replace
  const CMlib = () => window.CM || {};
  let query = { search: '', replace: '', caseSensitive: false, regexp: false, wholeWord: false };
  let countTimer = null;
  function pushQuery() {
    const C = CMlib(), v = E() && E().view;
    if (!C.SearchQuery || !v) return;
    v.dispatch({ effects: C.setSearchQuery.of(new C.SearchQuery(query)) });
  }
  /** Counts the matches and lists them; a click on one goes to it in the document. */
  function count() {
    const out = document.getElementById('md-find-count'), list = document.getElementById('md-find-list');
    if (!out) return;
    list.replaceChildren();
    const C = CMlib(), v = E() && E().view;
    if (!query.search || !C.SearchQuery || !v) { out.textContent = ''; return; }
    try {
      const q = new C.SearchQuery(query);
      if (!q.valid) { out.textContent = 'Not a valid expression'; return; }
      const doc = v.state.doc, found = [];
      let n = 0;
      const cur = q.getCursor(v.state);
      for (let r = cur.next(); !r.done && n < 10000; r = cur.next()) {
        n++;
        if (found.length < 300) found.push(r.value);
      }
      out.textContent = n ? n + (n === 1 ? ' match' : ' matches') + (n > found.length ? ' (the first ' + found.length + ' are listed)' : '') : 'No matches';
      for (const m of found) {
        const line = doc.lineAt(m.from), at = m.from - line.from;
        const before = line.text.slice(Math.max(0, at - 24), at), hit = doc.sliceString(m.from, Math.min(m.to, line.to)), after = line.text.slice(at + hit.length, at + hit.length + 40);
        const b = h('button.md-find-hit', { title: 'Line ' + line.number },
          h('span.md-find-ln', String(line.number)),
          h('span.md-find-tx', (at > 24 ? '…' : '') + before, h('mark', hit), after));
        b.addEventListener('click', () => { v.dispatch({ selection: { anchor: m.from, head: m.to }, scrollIntoView: true }); v.focus(); });
        list.append(b);
      }
    } catch (e) { out.textContent = ''; }
  }
  MD.openFindPane = () => {
    if (MD.pane() !== 'find') MD.setPane('find');
    else { const f = document.getElementById('md-find-input'); f && (f.focus(), f.select()); }
  };
  MD.panes.find = {
    open() {
      const root = lp('find');
      const C = CMlib(), v = E() && E().view;
      if (v && C.closeSearchPanel) C.closeSearchPanel(v); // this pane takes the place of the panel above the text
      const sel = E() ? E().selectedText() : '';
      if (sel && !sel.includes('\n')) query.search = sel;
      const field = (key, ph) => {
        const i = h('input.md-input', { placeholder: ph, value: query[key], spellcheck: false });
        i.addEventListener('input', () => { query[key] = i.value; pushQuery(); clearTimeout(countTimer); countTimer = setTimeout(count, 120); });
        i.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); if (query.search) { if (key === 'search') (e.shiftKey ? C.findPrevious : C.findNext)(v); else C.replaceNext(v); count(); } } });
        return i;
      };
      const find = field('search', 'Find'), rep = field('replace', 'Replace with');
      find.id = 'md-find-input';
      const opt = (key, label) => {
        const c = h('input', { type: 'checkbox', checked: query[key] });
        c.addEventListener('change', () => { query[key] = c.checked; pushQuery(); count(); });
        return h('label.md-find-opt', c, label);
      };
      // with nothing to find the buttons only bring you back to the Find field
      const bt = (label, fn, cls) => {
        const b = h('button.md-btn' + (cls || ''), label);
        b.addEventListener('click', () => { if (query.search && v) { fn(); count(); } find.focus(); });
        return b;
      };
      root.replaceChildren(head('Find & Replace'), h('div.md-lp-body.md-find',
        find, rep,
        h('div.md-find-opts', opt('caseSensitive', 'Match case'), opt('wholeWord', 'Whole words'), opt('regexp', 'Regular expression')),
        h('div.md-find-btns', bt('Replace', () => C.replaceNext(v)), bt('Replace all', () => C.replaceAll(v))),
        h('hr.md-find-sep'),
        h('div#md-find-count.md-find-count'),
        h('div#md-find-list.md-find-list')));
      pushQuery();
      count();
      setTimeout(() => { find.focus(); find.select(); }, 0);
    },
    closed() { /* the highlights go with the query */ const C = CMlib(), v = E() && E().view; if (v && C.SearchQuery && query.search) v.dispatch({ effects: C.setSearchQuery.of(new C.SearchQuery({ search: '' })) }); },
  };

  // ------------------------------------------------------------------ Comments: <!-- comment: … --> in the text
  const COMMENT_RE = /<!--\s*comment:\s*([\s\S]*?)\s*-->/gi;
  const comments = () => {
    const text = E() ? E().get() : '';
    const out = [];
    let m;
    COMMENT_RE.lastIndex = 0;
    while ((m = COMMENT_RE.exec(text))) out.push({ from: m.index, to: m.index + m[0].length, text: m[1], line: text.slice(0, m.index).split('\n').length });
    return out;
  };
  MD.panes.comments = {
    open() { this.render(); },
    render() {
      const root = lp('comments');
      if (!root) return;
      const list = comments();
      const add = h('button.md-btn.md-btn-primary', MD.icon('plus', 14), ' Add comment');
      add.addEventListener('click', async () => {
        if (MD.mode === 'viewing') { MD.toast('Viewing: switch to Reviewing or Editing to add a comment.'); return; }
        const v = await MD.prompt('Comment', 'Your comment (it is kept in the text as <!-- comment: … -->)', '');
        if (!v || !String(v).trim()) return;
        const e = E(), st = e.view.state, line = st.doc.lineAt(st.selection.main.head);
        const txt = String(v).trim().replace(/--+>/g, '').replace(/\s+/g, ' ');
        e.view.dispatch({ changes: { from: line.to, insert: '\n<!-- comment: ' + txt + ' -->' }, userEvent: 'input' });
        e.view.focus();
        this.render();
      });
      const body = h('div.md-lp-body', h('div.md-find-btns', add));
      if (!list.length) body.append(h('p.md-empty', 'No comments. A comment is kept in the text as <!-- comment: … --> and does not show in the document.'));
      for (const c of list) {
        const del = h('button.md-icon-btn', { title: 'Delete the comment' }, MD.icon('trash', 14));
        const item = h('div.md-comment', h('button.md-comment-text', { title: 'Go to line ' + c.line }, h('span.md-comment-line', 'Line ' + c.line), c.text), del);
        item.querySelector('.md-comment-text').addEventListener('click', () => E().goToLine(c.line - 1));
        del.addEventListener('click', () => {
          const cur = comments().find((x) => x.text === c.text && x.from === c.from) || comments().find((x) => x.text === c.text);
          if (!cur) return;
          const text = E().get();
          const lineStart = text.lastIndexOf('\n', cur.from - 1) + 1;
          const alone = text.slice(lineStart, cur.from).trim() === '' && /^[ \t]*(\n|$)/.test(text.slice(cur.to));
          const from = alone ? lineStart : cur.from, to = alone ? Math.min(text.length, cur.to + (/^[ \t]*\n/.exec(text.slice(cur.to)) || [''])[0].length) : cur.to;
          E().view.dispatch({ changes: { from, to, insert: '' }, userEvent: 'input' });
          this.render();
        });
        body.append(item);
      }
      root.replaceChildren(head('Comments'), body);
    },
  };
})();
