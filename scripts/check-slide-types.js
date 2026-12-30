#!/usr/bin/env node
// Checks the built-in slide types (crates/gl-editor/web/assets/slide-types.js): unique ids and classes,
// known categories, a wireframe for each. `node scripts/check-slide-types.js`
const path = require('path');
global.window = { MD: { api: async () => ({ types: [] }) } };
require(path.join(__dirname, '..', 'crates/gl-editor/web/assets/slide-types.js'));
const ST = window.MD.slideTypes;
const ids = new Set(), cls = new Set();
let bad = 0;
const fail = (m) => { console.error('slide types: ' + m); bad++; };
for (const t of ST.list()) {
  if (ids.has(t.id)) fail('duplicate id ' + t.id);
  if (cls.has(t.cls)) fail('duplicate class "' + t.cls + '" (' + t.id + ')');
  ids.add(t.id); cls.add(t.cls);
  if (!ST.categories.some((c) => c.id === t.cat)) fail('unknown category of ' + t.id);
  if (!ST.thumb(t).includes('<svg')) fail('no wireframe for ' + t.id);
  if (!t.body.trim() && t.id !== 'blank') fail('empty body of ' + t.id);
  if ((t.body.match(/\u0001/g) || []).length % 2) fail('unbalanced selection marks in ' + t.id);
  if (/<!--\s*slide\b/.test(t.body)) fail('a slide marker inside the body of ' + t.id);
}
console.log(ids.size + ' slide types checked' + (bad ? ', ' + bad + ' problems' : ', all fine'));
process.exit(bad ? 1 : 0);
