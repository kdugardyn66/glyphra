// What Glyphra (the host window) can ask of the editor: put the text of an AI answer into the
// document, or tell what is selected. Used through window messages (see embed.js).
(function () {
  'use strict';
  const MD = window.MD = window.MD || {};
  const E = () => MD.editor;
  MD.host = {
    /** `{op, text, id}`; `selection` and `text` answer to the parent window. */
    run(msg) {
      const e = E();
      if (!e || !msg) return;
      const reply = (value) => { try { window.parent.postMessage({ mdcraft: { cmd: 'host-reply', id: msg.id, value } }, '*'); } catch (_) { /* no parent */ } };
      switch (msg.op) {
        case 'insert': {
          // at the cursor, over the selection; a cursor at the very start of a document with
          // front matter means "the body": the text goes after the front matter, not into it
          const ins = String(msg.text || '');
          const pos = e.cursorPos();
          const t = e.get();
          if (pos.line === 1 && pos.col === 1 && !pos.sel && /^---[ \t]*\r?\n/.test(t)) {
            const m = /\r?\n---[ \t]*(\r?\n|$)/.exec(t.slice(3));
            if (m) {
              const end = 3 + m.index + m[0].length;
              e.replaceAll(t.slice(0, end) + '\n' + ins.replace(/\n+$/, '') + '\n' + t.slice(end).replace(/^\n+/, '\n'));
              break;
            }
          }
          e.insert(ins);
          break;
        }
        case 'append': {
          const t = e.get();
          e.replaceAll(t + (t.endsWith('\n') || !t ? '' : '\n') + (t ? '\n' : '') + String(msg.text || '') + '\n');
          break;
        }
        case 'replace-all': e.replaceAll(String(msg.text || '')); break;
        case 'command': if (MD.run) MD.run(String(msg.cmd || '')); break;
        case 'selection': reply(e.selectedText()); break;
        case 'text': reply(e.get()); break;
        default: break;
      }
    },
  };
})();
