// Glyphra shows this page inside a frame of its own window. The native window of MdCraft is
// replaced by the host: what the page sent to the desktop shell goes to the parent window,
// and the answers (and a few commands) come back the same way.
(function () {
  'use strict';
  if (window.parent === window) return;
  document.documentElement.classList.add('md-embedded');
  window.ipc = {
    postMessage: function (s) {
      var m = null;
      try { m = JSON.parse(s); } catch (e) { return; }
      window.parent.postMessage({ mdcraft: m }, '*');
    },
  };
  window.addEventListener('message', function (ev) {
    if (ev.source !== window.parent) return;
    var d = ev.data || {};
    if (d.mdreply) {
      if (window.__mdReply) window.__mdReply(d.mdreply.id, d.mdreply.value, d.mdreply.error || null);
    } else if (d.mdnative) {
      var n = window.__mdNative;
      var f = n && n[d.mdnative.fn];
      if (typeof f === 'function') f.apply(n, d.mdnative.args || []);
    } else if (d.mdhost && window.MD && window.MD.host) {
      window.MD.host.run(d.mdhost);
    }
  });
})();
