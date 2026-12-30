/* mdcraft — UI primitives: element builder, modal dialogs, popup menus, the native bridge. */
(function () {
  'use strict';
  const MD = window.MD = window.MD || {};
  const ML = window.ML;

  // ------------------------------------------------------------------ element builder
  /** h('div.cls#id', {attrs}, children…) — children may be strings, nodes, arrays or null. */
  function h(spec, attrs, ...kids) {
    const m = /^([a-z0-9-]+)?((?:[.#][\w-]+)*)$/i.exec(spec) || [];
    const el = document.createElement(m[1] || 'div');
    (m[2] || '').replace(/([.#])([\w-]+)/g, (_, k, v) => { if (k === '.') el.classList.add(v); else el.id = v; });
    if (attrs && (typeof attrs !== 'object' || attrs instanceof Node || Array.isArray(attrs))) { kids.unshift(attrs); attrs = null; }
    for (const [k, v] of Object.entries(attrs || {})) {
      if (v == null || v === false) continue;
      if (k.startsWith('on') && typeof v === 'function') el.addEventListener(k.slice(2), v);
      else if (k === 'class') el.className += (el.className ? ' ' : '') + v;
      else if (k === 'style' && typeof v === 'object') Object.assign(el.style, v);
      else if (k === 'html') el.innerHTML = v;
      else if (k === 'dataset') Object.assign(el.dataset, v);
      else if (k in el && k !== 'list' && k !== 'form') { try { el[k] = v; } catch (e) { el.setAttribute(k, v); } }
      else el.setAttribute(k, v === true ? '' : v);
    }
    const add = (k) => { if (k == null || k === false) return; if (Array.isArray(k)) k.forEach(add); else el.append(k instanceof Node ? k : document.createTextNode(String(k))); };
    kids.forEach(add);
    return el;
  }
  MD.h = h;
  MD.esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  MD.icon = (name, size) => { const s = h('span.md-ic'); s.innerHTML = window.MDIcons.icon(name, size); return s; };
  MD.toast = (msg, ms) => ML.toast(msg, ms);
  MD.isMac = /Mac|iPhone|iPad/.test(navigator.platform);
  MD.modKey = MD.isMac ? '⌘' : 'Ctrl+';
  MD.keyLabel = (k) => (k || '').replace(/Mod\+/g, MD.isMac ? '⌘' : 'Ctrl+').replace(/Shift\+/g, MD.isMac ? '⇧' : 'Shift+').replace(/Alt\+/g, MD.isMac ? '⌥' : 'Alt+');

  // ------------------------------------------------------------------ server
  MD.api = async (url, body) => {
    const r = await fetch(url, body === undefined ? { cache: 'no-store' } : { method: 'POST', body: JSON.stringify(body), headers: { 'Content-Type': 'application/json' } });
    let v = null;
    try { v = await r.json(); } catch (e) { /* not json */ }
    if (!r.ok) throw new Error((v && v.error) || ('HTTP ' + r.status));
    return v;
  };

  // ------------------------------------------------------------------ native bridge (wry IPC)
  const pending = new Map();
  let nextId = 1;
  MD.isNative = () => !!(window.ipc && typeof window.ipc.postMessage === 'function');
  /** Calls the desktop shell; resolves with its answer (null when cancelled). */
  MD.native = (cmd, args) => new Promise((resolve, reject) => {
    if (!MD.isNative()) { reject(new Error('not in the desktop app')); return; }
    const id = nextId++;
    pending.set(id, { resolve, reject });
    window.ipc.postMessage(JSON.stringify(Object.assign({ cmd, id }, args || {})));
    if (['pipette', 'ai-chat', 'chat-rect', 'app-appearance', 'ai-tools', 'ai-tool', 'ai-tools-list', 'set-title', 'quit', 'open-external', 'fullscreen', 'new-window', 'ready', 'zoom', 'theme', 'reveal'].includes(cmd)) { pending.delete(id); resolve(null); }
  });
  /** The shell answers here (`window.__mdReply(id, value, error)`). */
  window.__mdReply = (id, value, error) => {
    const p = pending.get(id);
    if (!p) return;
    pending.delete(id);
    if (error) p.reject(new Error(error)); else p.resolve(value);
  };
  ML.native = MD.native;
  ML.isNative = MD.isNative;

  // ------------------------------------------------------------------ menus / popups
  let openMenu = null;
  /** Closes the open popup menu. */
  const subMenus = []; // open submenus (children of a menu item), closed with the menu
  const dropSubs = () => { while (subMenus.length) subMenus.pop().remove(); };
  /** Closes the submenus opened below `own` (the submenu a hovered item sits in; null at the top level). */
  const dropBelow = (own) => { while (subMenus.length && subMenus[subMenus.length - 1] !== own) subMenus.pop().remove(); };
  MD.closeMenu = () => { dropSubs(); if (openMenu) { const m = openMenu; openMenu = null; m.el.remove(); m.onClose && m.onClose(); } };
  /**
   * Shows `content` (a node) as a popup under `anchor` (a node or {x, y}).
   */
  MD.popup = (anchor, content, opts) => {
    // where the anchor is, before the menu that holds it (a collapsed ribbon group) goes away
    const r = anchor instanceof Node ? anchor.getBoundingClientRect() : { left: anchor.x, right: anchor.x, top: anchor.y, bottom: anchor.y };
    MD.closeMenu();
    const el = h('div.md-popup.md-menu', content);
    if (opts && opts.cls) el.classList.add(...opts.cls.split(' '));
    document.getElementById('md-menu-root').append(el);
    const W = innerWidth, H = innerHeight;
    const rect = el.getBoundingClientRect();
    let x = r.left, y = r.bottom + 2;
    if (x + rect.width > W - 8) x = Math.max(8, W - rect.width - 8);
    if (y + rect.height > H - 8) y = Math.max(8, (r.top - rect.height - 2 > 8 ? r.top - rect.height - 2 : H - rect.height - 8));
    el.style.left = x + 'px'; el.style.top = y + 'px';
    openMenu = { el, anchor, onClose: opts && opts.onClose };
    MDIcons.fill(el);
    const first = el.querySelector('button:not([disabled]), input');
    if (first && !(opts && opts.noFocus)) setTimeout(() => first.focus(), 0);
    return el;
  };
  /** A menu of items: {label, icon, cmd|run, shortcut, checked, disabled, sep, hint}. */
  function menuList(items) {
    const list = h('div.md-menu-list', { role: 'menu' });
    for (const it of items) {
      if (!it) continue;
      if (it.sep) { list.append(h('div.md-menu-sep')); continue; }
      if (it.header) { list.append(h('div.md-menu-header', it.header)); continue; }
      const b = h('button.md-menu-item', { role: 'menuitem', disabled: !!it.disabled, title: it.hint || '' },
        h('span.md-menu-check', it.checked ? MD.icon('check', 14) : null),
        it.icon ? MD.icon(it.icon, 18) : h('span.md-ic'),
        h('span.md-menu-label', it.label, it.sub ? h('small', it.sub) : null),
        h('span.md-menu-key', it.children ? MD.icon('chevron-right', 12) : MD.keyLabel(it.shortcut || '')));
      if (it.preview) b.prepend(it.preview);
      if (it.children) {
        // a submenu: opens beside the item (on hover, click or →)
        const open = () => {
          dropBelow(b.closest('.md-submenu'));
          const sm = h('div.md-popup.md-menu.md-submenu', menuList(it.children));
          document.getElementById('md-menu-root').append(sm);
          const r = b.getBoundingClientRect(), w = sm.getBoundingClientRect();
          let x = r.right - 2;
          if (x + w.width > innerWidth - 8) x = Math.max(8, r.left - w.width + 2);
          sm.style.left = x + 'px'; sm.style.top = Math.max(8, Math.min(r.top - 4, innerHeight - w.height - 8)) + 'px';
          MDIcons.fill(sm);
          subMenus.push(sm);
          return sm;
        };
        b.addEventListener('click', (e) => { e.stopPropagation(); open(); });
        b.addEventListener('mouseenter', open);
        b.addEventListener('keydown', (e) => { if (e.key === 'ArrowRight') { e.preventDefault(); e.stopPropagation(); open().querySelector('.md-menu-item')?.focus(); } });
      } else {
        b.addEventListener('mouseenter', () => dropBelow(b.closest('.md-submenu')));
        b.addEventListener('click', () => { MD.closeMenu(); if (it.run) it.run(); else if (it.cmd) MD.run(it.cmd, it.args); });
      }
      list.append(b);
    }
    list.addEventListener('keydown', (e) => {
      const items = [...list.querySelectorAll('.md-menu-item:not([disabled])')];
      const i = items.indexOf(document.activeElement);
      if (e.key === 'ArrowDown') { e.preventDefault(); items[(i + 1) % items.length]?.focus(); }
      else if (e.key === 'ArrowUp') { e.preventDefault(); items[(i - 1 + items.length) % items.length]?.focus(); }
      else if (e.key === 'ArrowLeft' && list.closest('.md-submenu')) { e.preventDefault(); const sm = list.closest('.md-submenu'); subMenus.splice(subMenus.indexOf(sm), 1); sm.remove(); openMenu && openMenu.el.querySelector('.md-menu-item:focus-within, .md-menu-item')?.focus(); }
    });
    return list;
  }
  MD.menu = (anchor, items, opts) => MD.popup(anchor, menuList(items), opts);
  document.addEventListener('mousedown', (e) => {
    if (openMenu && !openMenu.el.contains(e.target) && !e.target.closest('.md-submenu') && !(openMenu.anchor instanceof Node && openMenu.anchor.contains(e.target))) MD.closeMenu();
  }, true);
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && openMenu) { e.stopPropagation(); MD.closeMenu(); } }, true);
  addEventListener('resize', () => MD.closeMenu());

  // ------------------------------------------------------------------ modal dialogs
  const stack = [];
  /**
   * Opens a dialog. opts: {title, body (node), buttons: [{label, value, primary, danger}], width,
   * onKey}. Resolves with the clicked button's value (or the value passed to close()), null on Esc.
   */
  MD.dialog = (opts) => new Promise((resolve) => {
    MD.closeMenu();
    const prevFocus = document.activeElement;
    const close = (v) => {
      const i = stack.indexOf(dlg); if (i >= 0) stack.splice(i, 1);
      back.remove();
      if (prevFocus && prevFocus.focus && document.contains(prevFocus)) prevFocus.focus();
      resolve(v === undefined ? null : v);
    };
    const btns = h('div.md-dlg-buttons');
    for (const b of opts.buttons || [{ label: 'OK', value: true, primary: true }]) {
      const el = h('button.md-btn', { class: (b.primary ? 'md-primary' : '') + (b.danger ? ' md-danger' : '') }, b.label);
      el.addEventListener('click', async () => {
        if (b.validate) { const ok = await b.validate(); if (!ok) return; }
        close(typeof b.value === 'function' ? b.value() : b.value);
      });
      if (b.left) { el.classList.add('md-left'); }
      btns.append(el);
    }
    const dlg = h('div.md-dialog', { role: 'dialog', 'aria-modal': 'true', style: { width: opts.width ? opts.width + 'px' : null } },
      h('div.md-dlg-head', h('div.md-dlg-title', opts.title || ''), h('button.md-icon-btn', { title: 'Close (Esc)', onclick: () => close(null) }, MD.icon('x', 16))),
      h('div.md-dlg-body', opts.body || ''),
      (opts.buttons === null) ? null : btns);
    const back = h('div.md-modal-back', dlg);
    back.addEventListener('mousedown', (e) => { if (e.target === back && opts.dismiss !== false) close(null); });
    dlg.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close(null); }
      else if (e.key === 'Enter' && !e.shiftKey && e.target.tagName !== 'TEXTAREA' && !(e.target.isContentEditable) && e.target.tagName !== 'BUTTON') {
        const p = btns.querySelector('.md-primary'); if (p) { e.preventDefault(); p.click(); }
      } else if (opts.onKey) opts.onKey(e, close);
    });
    document.getElementById('md-modal-root').append(back);
    MDIcons.fill(dlg);
    stack.push(dlg);
    dlg.close = close;
    if (opts.onOpen) opts.onOpen(dlg, close);
    setTimeout(() => { const f = dlg.querySelector('[autofocus], input, textarea, select, .md-dlg-body button') || btns.querySelector('.md-primary'); f && f.focus(); if (f && f.select && f.tagName === 'INPUT') f.select(); }, 0);
  });
  MD.dialogOpen = () => stack.length > 0;

  MD.alert = (title, msg) => MD.dialog({ title, body: h('p.md-dlg-text', msg), buttons: [{ label: 'OK', value: true, primary: true }] });
  MD.confirm = (title, msg, ok, cancel) => MD.dialog({ title, body: h('p.md-dlg-text', msg), buttons: [{ label: cancel || 'Cancel', value: false }, { label: ok || 'OK', value: true, primary: true }] });
  /** A one-field prompt. Resolves with the text or null. */
  MD.prompt = async (title, label, value, opts) => {
    const input = h('input.md-input', { value: value || '', placeholder: (opts && opts.placeholder) || '', spellcheck: false });
    const v = await MD.dialog({ title, body: h('label.md-field', h('span', label), input), buttons: [{ label: 'Cancel', value: null }, { label: (opts && opts.ok) || 'OK', value: () => input.value, primary: true }] });
    return v;
  };

  // ------------------------------------------------------------------ form helpers
  MD.field = (label, control, hint) => h('label.md-field', h('span', label), control, hint ? h('small.md-hint', hint) : null);
  MD.select = (options, value) => {
    const s = h('select.md-input');
    for (const o of options) { const [v, l] = Array.isArray(o) ? o : [o, o]; s.append(h('option', { value: v, selected: String(v) === String(value) }, l)); }
    return s;
  };
  MD.checkbox = (label, checked, hint) => {
    const c = h('input', { type: 'checkbox', checked: !!checked });
    const l = h('label.md-check', c, h('span', label, hint ? h('small.md-hint', hint) : null));
    l.input = c;
    return l;
  };
  MD.fmtDate = (secs) => {
    if (!secs) return '';
    const d = new Date(secs * 1000), now = new Date();
    const same = d.toDateString() === now.toDateString();
    const y = new Date(now); y.setDate(now.getDate() - 1);
    const time = d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
    if (same) return 'Today ' + time;
    if (d.toDateString() === y.toDateString()) return 'Yesterday ' + time;
    return d.toLocaleDateString([], { day: 'numeric', month: 'short', year: d.getFullYear() === now.getFullYear() ? undefined : 'numeric' });
  };
  MD.fmtSize = (n) => (n < 1024 ? n + ' B' : n < 1048576 ? (n / 1024).toFixed(1) + ' KB' : (n / 1048576).toFixed(1) + ' MB');
  MD.basename = (p) => String(p || '').split(/[\\/]/).pop();
  MD.dirname = (p) => { const s = String(p || ''); const i = Math.max(s.lastIndexOf('/'), s.lastIndexOf('\\')); return i > 0 ? s.slice(0, i) : s.slice(0, i + 1); };
  MD.join = (dir, name) => (dir.endsWith('/') || dir.endsWith('\\') ? dir + name : dir + (MD.app && MD.app.sep || '/') + name);
})();

// ---- colour dialog and screen pipette (the web view has no system colour window)
(() => {
  const h = MD.h;
  const hex = (r, g, b) => '#' + [r, g, b].map((v) => Math.round(v).toString(16).padStart(2, '0')).join('').toUpperCase();
  const hsv2rgb = (h, s, v) => { const f = (n) => { const k = (n + h / 60) % 6; return v - v * s * Math.max(0, Math.min(k, 4 - k, 1)); }; return [f(5) * 255, f(3) * 255, f(1) * 255]; };
  const rgb2hsv = (r, g, b) => { r /= 255; g /= 255; b /= 255; const mx = Math.max(r, g, b), d = mx - Math.min(r, g, b); let h = 0;
    if (d) h = mx === r ? ((g - b) / d + 6) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4; return [h * 60, mx ? d / mx : 0, mx]; };
  const parse = (t) => { const m = /^#?([0-9a-f]{6})$/i.exec(String(t).trim()); return m ? [0, 2, 4].map((i) => parseInt(m[1].slice(i, i + 2), 16)) : null; };

  MD.colorDialog = async (start) => {
    let [hh, ss, vv] = rgb2hsv(...(parse(start) || [255, 0, 0]));
    const sv = h('div.md-cd-sv', h('div.md-cd-knob'));
    const hue = h('input.md-cd-hue', { type: 'range', min: 0, max: 359, step: 1 });
    const text = h('input.md-input', { spellcheck: false, maxlength: 7 });
    const swatch = h('div.md-cd-swatch');
    const rgbIn = ['R', 'G', 'B'].map(() => h('input.md-input', { type: 'number', min: 0, max: 255 }));
    const draw = (skip) => {
      const c = hsv2rgb(hh, ss, vv), x = hex(...c);
      sv.style.background = `linear-gradient(to top,#000,transparent),linear-gradient(to right,#fff,hsl(${hh},100%,50%))`;
      sv.firstChild.style.left = ss * 100 + '%'; sv.firstChild.style.top = (1 - vv) * 100 + '%';
      swatch.style.background = x; hue.value = hh;
      if (skip !== text) text.value = x;
      rgbIn.forEach((e, i) => { if (skip !== e) e.value = Math.round(c[i]); });
    };
    const fromPoint = (e) => { const r = sv.getBoundingClientRect(); ss = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)); vv = 1 - Math.min(1, Math.max(0, (e.clientY - r.top) / r.height)); draw(); };
    sv.addEventListener('pointerdown', (e) => { sv.setPointerCapture(e.pointerId); fromPoint(e); sv.onpointermove = fromPoint; });
    sv.addEventListener('pointerup', () => { sv.onpointermove = null; });
    hue.addEventListener('input', () => { hh = +hue.value; draw(); });
    text.addEventListener('input', () => { const c = parse(text.value); if (c) { [hh, ss, vv] = rgb2hsv(...c); draw(text); } });
    rgbIn.forEach((e) => e.addEventListener('input', () => { const c = rgbIn.map((x) => Math.min(255, Math.max(0, +x.value || 0))); [hh, ss, vv] = rgb2hsv(...c); draw(e); }));
    draw();
    const body = h('div.md-cd', sv, h('div.md-cd-row', swatch, hue), h('div.md-cd-row', MD.field('Hex', text), ...['R', 'G', 'B'].map((l, i) => MD.field(l, rgbIn[i]))));
    return MD.dialog({ title: 'Custom color', width: 340, body, buttons: [{ label: 'Cancel', value: null }, { label: 'OK', value: () => hex(...hsv2rgb(hh, ss, vv)), primary: true }] });
  };

  /** Click any colour in the window: the text colour of text (when `text`), else the background under the pointer. */
  MD.pickColorFromWindow = (text) => new Promise((resolve) => {
    const svg = "<svg xmlns='http://www.w3.org/2000/svg' width='32' height='32' viewBox='0 0 32 32'><path d='M3 29l2-6 12-12 6 6-12 12z' fill='%23fff' stroke='%23000' stroke-width='1.6' stroke-linejoin='round'/><path d='M15 9l8 8 3-3a3 3 0 0 0-8-8z' fill='%23444' stroke='%23000' stroke-width='1.6' stroke-linejoin='round'/></svg>";
    const veil = h('div', { style: { position: 'fixed', inset: '0', zIndex: 99999, cursor: "url(\"data:image/svg+xml;utf8," + svg + "\") 3 29, crosshair" } });
    const dot = h('div', { style: { position: 'fixed', zIndex: 100000, width: '34px', height: '34px', borderRadius: '50%', border: '3px solid #fff', boxShadow: '0 0 0 1px #000, 0 2px 8px #0006', pointerEvents: 'none' } });
    const tip = h('div', { style: { position: 'fixed', zIndex: 100000, padding: '2px 8px', borderRadius: '4px', background: '#222', color: '#fff', font: '12px sans-serif', pointerEvents: 'none' } });
    let at = [0, 0], now = null;
    const find = (x, y) => {
      veil.style.pointerEvents = 'none';
      let doc = document, el = doc.elementFromPoint(x, y), ox = 0, oy = 0;
      while (el && el.tagName === 'IFRAME') { try { const r = el.getBoundingClientRect(); ox += r.left; oy += r.top; doc = el.contentDocument; el = doc.elementFromPoint(x - ox, y - oy); } catch (e) { break; } }
      veil.style.pointerEvents = '';
      return el;
    };
    const clear = (c) => !c || c === 'transparent' || /rgba\(.*,\s*0\)$/.test(c);
    const colourAt = (el) => {
      if (!el) return null;
      const w = el.ownerDocument.defaultView;
      if (text && !clear(w.getComputedStyle(el).color)) return w.getComputedStyle(el).color;
      for (let e = el; e; e = e.parentElement) { const b = w.getComputedStyle(e).backgroundColor; if (!clear(b)) return b; }
      return w.getComputedStyle(el).color;
    };
    const toHex = (c) => { const m = /(\d+(?:\.\d+)?)[ ,]+(\d+(?:\.\d+)?)[ ,]+(\d+(?:\.\d+)?)/.exec(c || ''); return m ? hex(+m[1], +m[2], +m[3]) : null; };
    const done = (v) => { veil.remove(); tip.remove(); dot.remove(); document.removeEventListener('keydown', key, true); resolve(v); };
    const key = (e) => { if (e.key === 'Escape') { e.preventDefault(); done(null); } else if (e.key === 'Enter') { e.preventDefault(); done(now); } };
    const move = (e) => {
      at = [e.clientX, e.clientY]; now = toHex(colourAt(find(e.clientX, e.clientY)));
      dot.style.left = e.clientX + 12 + 'px'; dot.style.top = e.clientY - 46 + 'px'; dot.style.background = now || 'transparent';
      tip.style.left = e.clientX + 52 + 'px'; tip.style.top = e.clientY - 38 + 'px'; tip.textContent = (now || '') + '  ·  Enter / click · Esc';
    };
    veil.addEventListener('mousemove', move);
    veil.addEventListener('click', (e) => { e.preventDefault(); e.stopPropagation(); done(toHex(colourAt(find(e.clientX, e.clientY)))); });
    document.addEventListener('keydown', key, true);
    document.body.append(veil, dot, tip);
  });
})();

/** The pipette: the system's (any screen, any app) where Glyphra has one, else a pipette over this window. */
MD.pickColor = async (text) => {
  const r = await new Promise((resolve) => { MD._pipetteDone = resolve; MD.native('pipette'); });
  if (r && r.color) return r.color;
  if (r && r.cancelled) return null;
  return MD.pickColorFromWindow(text);
};
