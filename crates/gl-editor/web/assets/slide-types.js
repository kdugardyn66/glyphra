/* Slide types: the layouts of the presentation (New slide, Layout).
 *
 * A slide type is a small definition:
 *   id      unique name ("two-50")
 *   name    shown in the menus
 *   cat     the group it is listed under (MD.slideTypes.categories)
 *   cls     the class of the slide marker: <!-- slide class="…" --> (unique for each type, the style is in slides.css)
 *   attrs   other attributes of the marker the type sets: bg, bg-side, bg-size, bg-fit, bg-brightness, paginate, footer
 *   body    the Markdown that New slide inserts (sample text; the text between the \u0001 marks is selected)
 *   thumb   the wireframe in the gallery
 *
 * The built-in types are below. Your own are files in the slide-types folder (see the server: slide_types.rs);
 * File > "Save slide as slide type…" makes one from the slide you are on. A type with the id of a built-in one replaces it.
 * Third parties and scripts add one with MD.slideTypes.register({ … }).
 */
(function () {
  'use strict';
  const MD = window.MD;
  const h = (...a) => MD.h(...a);
  const S = '\u0001';

  // ------------------------------------------------------------------ the wireframes (a slide is 32 × 18)
  const T = (c) => c || 'currentColor';
  const bar = (x, y, w, c) => '<rect x="' + x + '" y="' + y + '" width="' + w + '" height="1.5" rx=".4" fill="' + T(c) + '" opacity=".85"/>';
  const lines = (x, y, w, n, c) => Array.from({ length: n }, (_, i) => '<rect x="' + x + '" y="' + (y + i * 1.9) + '" width="' + (i === n - 1 ? w * 0.7 : w) + '" height=".7" rx=".3" fill="' + T(c) + '" opacity=".4"/>').join('');
  const box = (x, y, w, h, c) => '<rect x="' + x + '" y="' + y + '" width="' + w + '" height="' + h + '" rx="1" fill="none" stroke="' + T(c) + '" stroke-width=".6" opacity=".7"/>';
  const fill = (x, y, w, h, o, c) => '<rect x="' + x + '" y="' + y + '" width="' + w + '" height="' + h + '" rx=".6" fill="' + T(c) + '" opacity="' + (o || 0.25) + '"/>';
  const pic = (x, y, w, h) => fill(x, y, w, h, 0.22) + '<path d="M' + x + ' ' + (y + h) + 'l' + w * 0.35 + ' -' + h * 0.55 + 'l' + w * 0.25 + ' ' + h * 0.3 + 'l' + w * 0.15 + ' -' + h * 0.2 + 'l' + w * 0.25 + ' ' + h * 0.45 + 'z" fill="currentColor" opacity=".35"/>';
  const circ = (x, y, r, o, c) => '<circle cx="' + x + '" cy="' + y + '" r="' + r + '" fill="' + T(c) + '" opacity="' + (o || 0.5) + '"/>';
  const full = (o, c) => '<rect x="0" y="0" width="32" height="18" fill="' + T(c) + '" opacity="' + (o || 0.85) + '"/>';
  const num = (x, y, c) => '<text x="' + x + '" y="' + y + '" font-size="5" font-weight="800" fill="' + T(c) + '" opacity=".8" font-family="sans-serif">01</text>';
  const cols = (n, x, y, w, h, gap) => { const cw = (w - gap * (n - 1)) / n; return Array.from({ length: n }, (_, i) => fill(x + i * (cw + gap), y, cw, h, 0.18)).join(''); };
  const W = '#fff';

  // ------------------------------------------------------------------ the groups of the menus
  const categories = [
    { id: 'cover', name: 'Cover', short: 'Cover' },
    { id: 'divider', name: 'Section divider', short: 'Divider' },
    { id: 'focus', name: 'Single focus', short: 'Single focus' },
    { id: 'two', name: 'Two columns', short: 'Two columns' },
    { id: 'compare', name: 'Comparison', short: 'Comparison' },
    { id: 'kpi', name: 'Big numbers', short: 'Big numbers' },
    { id: 'quote', name: 'Quote and testimonial', short: 'Quote' },
    { id: 'process', name: 'Timeline and process', short: 'Timeline' },
    { id: 'grid', name: 'Grid and bento', short: 'Grid' },
    { id: 'bleed', name: 'Full-bleed media', short: 'Full-bleed' },
    { id: 'end', name: 'Closing', short: 'Closing' },
    { id: 'blank', name: 'Blank', short: 'Blank' },
    { id: 'mine', name: 'My slide types', short: 'My types' },
  ];

  const A = '{{author}}', D = '{{date}}';
  const who = (ini, name, role, extra) => '<div class="sl-who">\n  <div class="sl-av">' + ini + '</div>\n  <div><b>' + name + '</b><br><span class="sl-muted">' + role + '</span></div>' + (extra || '') + '\n</div>';
  const kpi = (items) => '<div class="sl-kpis">\n' + items.map(([b, t]) => '  <div class="sl-kpi"><b>' + b + '</b><span>' + t + '</span></div>').join('\n') + '\n</div>';
  const col = (ic, h3, ...ps) => '<div class="sl-col">\n<div class="sl-ic">' + ic + '</div>\n\n### ' + h3 + '\n\n' + ps.join('\n\n') + '\n\n</div>';
  const steps = (items) => '<div class="sl-timeline">\n' + items.map(([h3, t], i) => '  <div class="sl-step"><i>' + (i + 1) + '</i><h3>' + h3 + '</h3>' + t + '</div>').join('\n') + '\n</div>';
  const card = (h3, t, cls) => '  <div class="sl-card' + (cls ? ' ' + cls : '') + '"><h3>' + h3 + '</h3>' + t + '</div>';
  const team = (ini, n, r) => '  <div class="sl-card team"><div class="sl-av">' + ini + '</div><h3>' + n + '</h3>' + r + '</div>';
  const sa = (type, items) => '```smartart {type=' + type + '}\n' + items.map((x) => '- ' + x).join('\n') + '\n```';
  const chart = (type, label, data) => '```chart\n' + JSON.stringify({ type, data: { labels: ['Q1', 'Q2', 'Q3', 'Q4'], datasets: [{ label, data }] } }) + '\n```';
  const barChart = chart('bar', 'Adoption (%)', [12, 24, 41, 63]);
  const smallChart = chart('line', 'Growth', [3, 8, 14, 30]);
  const twoBody = (h3, tail) => '## ' + S + 'Slide title' + S + '\n\n<div class="sl-cols">\n<div>\n\n### ' + h3 + '\n\n- Text lives in one column\n- The visual lives in the other\n- ' + tail + '\n\n</div>\n<div>\n\n' + smallChart + '\n\n</div>\n</div>';
  const NOPAGE = { paginate: 'false', footer: '' };

  // ------------------------------------------------------------------ the built-in types
  const BUILTIN = [
    // Cover
    { id: 'cover-hero', name: 'Cover: hero background', cat: 'cover', cls: 'sl-cover hero', attrs: { bg: 'images/cover.jpg', 'bg-brightness': '0.75', ...NOPAGE }, quick: true, short: 'Cover',
      body: '<div class="sl-kicker">Cover</div>\n\n# ' + S + 'Presentation title' + S + '\n\nEvery layout you need, in one Markdown deck\n\n**' + A + '** · ' + D, th: () => full(0.75) + bar(3, 7, 16, W) + lines(3, 10.5, 12, 2, W) },
    { id: 'cover-right', name: 'Cover: image on the right', cat: 'cover', cls: 'sl-cover side-r', attrs: { bg: 'images/side.jpg', 'bg-side': 'right', 'bg-size': '42%', ...NOPAGE },
      body: '<div class="sl-kicker">Cover</div>\n\n# ' + S + 'Main headline goes here' + S + '\n\nA supporting subtitle that frames the talk\n\n<p class="sl-muted">' + A + ' · Team · ' + D + '</p>', th: () => pic(18, 0, 14, 18) + bar(3, 6, 11) + lines(3, 9.5, 10, 2) },
    { id: 'cover-left', name: 'Cover: image on the left', cat: 'cover', cls: 'sl-cover side-l', attrs: { bg: 'images/photo.jpg', 'bg-side': 'left', 'bg-size': '42%', ...NOPAGE },
      body: '<div class="sl-kicker">Cover</div>\n\n# ' + S + 'Quarterly business review' + S + '\n\nResults, lessons and priorities\n\n<p class="sl-muted">' + A + ' · ' + D + '</p>', th: () => pic(0, 0, 14, 18) + bar(18, 6, 11) + lines(18, 9.5, 10, 2) },

    // Section divider
    { id: 'divider-number', name: 'Divider with section number', cat: 'divider', cls: 'sl-divider', quick: true, short: 'Divider',
      body: '<div class="sl-num">01</div>\n\n# ' + S + 'Section title' + S + '\n\nWith section number, dark background', th: () => full(0.8) + num(3, 9, W) + bar(3, 11, 14, W) },
    { id: 'divider-accent', name: 'Divider, title only (accent)', cat: 'divider', cls: 'sl-divider accent',
      body: '# ' + S + 'Chapter title' + S + '\n\nWithout section number, accent background', th: () => full(0.55) + bar(3, 8, 16, W) + lines(3, 11, 10, 1, W) },

    // Single focus
    { id: 'focus-text', name: 'Text', cat: 'focus', cls: 'sl-text',
      body: '## ' + S + 'Single focus: text' + S + '\n\nOne idea deserves one canvas. Use this layout when the audience should read a short argument without competing visuals.\n\nKeep paragraphs to **two or three lines**, highlight the *one phrase* that matters, and finish with a clear takeaway.\n\n> **Takeaway:** if it needs more than one slide of prose, it belongs in a document.', th: () => bar(3, 3, 12) + lines(3, 7, 26, 3) + fill(3, 13.5, 26, 2.5, 0.15) },
    { id: 'focus-list', name: 'List', cat: 'focus', cls: 'sl-list', quick: true, short: 'List',
      body: '## ' + S + 'Slide title' + S + '\n\n- **Clarify the goal** before choosing a layout\n- **Limit each slide** to one message\n  - Supporting detail goes one level down\n  - Never go three levels deep\n- **Show, don\'t tell** when a visual is stronger\n- **End with an action** the audience can take', th: () => bar(3, 3, 12) + [0, 1, 2, 3].map((i) => circ(4, 8 + i * 2.6, 0.5, 0.7) + lines(6, 7.7 + i * 2.6, 18, 1)).join('') },
    { id: 'focus-numbered', name: 'Numbered list', cat: 'focus', cls: 'sl-numbered',
      body: '## ' + S + 'Slide title' + S + '\n\n1. Define the audience\n2. Write the headline of every slide\n3. Choose the layout that fits the message\n4. Add evidence: data, quotes, images\n5. Cut everything that does not support the headline', th: () => bar(3, 3, 12) + [0, 1, 2, 3].map((i) => '<text x="3.5" y="' + (9 + i * 2.6) + '" font-size="1.8" font-family="sans-serif" fill="currentColor" opacity=".7">' + (i + 1) + '</text>' + lines(6, 8.3 + i * 2.6, 18, 1)).join('') },
    { id: 'focus-table', name: 'Table', cat: 'focus', cls: 'sl-table',
      body: '## ' + S + 'Slide title' + S + '\n\n| Plan | Users | Storage | Support | Price / month |\n|:-----|------:|--------:|:-------:|--------------:|\n| Starter | 5 | 10 GB | Email | €19 |\n| Team | 25 | 100 GB | Chat | €79 |\n| Business | 100 | 1 TB | Priority | €249 |\n| Enterprise | Unlimited | Custom | Dedicated | On request |\n\n<p class="sl-muted">Sample data for illustration.</p>', th: () => bar(3, 3, 12) + fill(3, 7, 26, 2, 0.5) + [0, 1, 2].map((i) => fill(3, 9.4 + i * 2.4, 26, 2, i % 2 ? 0.1 : 0.2)).join('') },
    { id: 'focus-picture', name: 'Picture', cat: 'focus', cls: 'sl-picture',
      body: '## ' + S + 'Slide title' + S + '\n\n![Replace with your own image](images/picture.jpg "Figure 1: replace with your own image and caption")', th: () => bar(3, 3, 12) + pic(6, 6.5, 20, 9) },
    { id: 'focus-video', name: 'Video', cat: 'focus', cls: 'sl-video',
      body: '## ' + S + 'Slide title' + S + '\n\n![Demo video](media/demo.mp4)', th: () => bar(3, 3, 12) + box(6, 6.5, 20, 9) + '<path d="M14.5 9.3v3.4l3.2-1.7z" fill="currentColor" opacity=".7"/>' },
    { id: 'focus-code', name: 'Code', cat: 'focus', cls: 'sl-code',
      body: '## ' + S + 'Slide title' + S + '\n\n```python\nfrom dataclasses import dataclass\n\n@dataclass\nclass Slide:\n    title: str\n    layout: str = "single-focus"\n\n    def render(self) -> str:\n        return f"## {self.title} ({self.layout})"\n\ndeck = [Slide("Intro"), Slide("Results", "kpi")]\nprint("\\n".join(s.render() for s in deck))\n```', th: () => bar(3, 3, 12) + fill(3, 6.5, 26, 9, 0.18) + lines(5, 8, 12, 1) + lines(7, 10, 14, 1) + lines(7, 12, 9, 1) },
    { id: 'focus-diagram', name: 'Diagram', cat: 'focus', cls: 'sl-diagram',
      body: '## ' + S + 'Slide title' + S + '\n\n```mermaid\nflowchart LR\n  A[Client] --> B[API]\n  B --> C[(Database)]\n  B --> D[Queue] --> E[Worker]\n```', th: () => bar(3, 3, 12) + box(4, 8, 6, 3) + box(13, 8, 6, 3) + box(22, 8, 6, 3) + '<path d="M10 9.5h3M19 9.5h3" stroke="currentColor" stroke-width=".5"/>' },
    { id: 'focus-chart', name: 'Chart', cat: 'focus', cls: 'sl-chart',
      body: '## ' + S + 'Slide title' + S + '\n\n' + barChart + '\n\n<p class="sl-muted sl-center">Adoption rate (%) per quarter, sample data</p>', th: () => bar(3, 3, 12) + fill(6, 12, 3, 3.5, 0.4) + fill(11, 10, 3, 5.5, 0.4) + fill(16, 8, 3, 7.5, 0.4) + fill(21, 6.5, 3, 9, 0.4) },
    { id: 'smart-process', name: 'SmartArt: process', cat: 'focus', cls: 'sl-smart',
      body: '## ' + S + 'Slide title' + S + '\n\n' + sa('process', ['Discover', 'Design', 'Build', 'Launch']), th: () => bar(3, 3, 12) + [0, 1, 2, 3].map((i) => fill(3 + i * 6.7, 8, 6.2, 4, 0.45)).join('') },
    { id: 'smart-pyramid', name: 'SmartArt: pyramid', cat: 'focus', cls: 'sl-smart sl-pyr',
      body: '## ' + S + 'Slide title' + S + '\n\n' + sa('pyramid', ['Vision', 'Strategy', 'Initiatives', 'Daily operations']), th: () => bar(3, 3, 12) + [0, 1, 2, 3].map((i) => fill(16 - (i + 1) * 3, 6.5 + i * 2.6, (i + 1) * 6, 2.2, 0.45)).join('') },
    { id: 'smart-cycle', name: 'SmartArt: cycle', cat: 'focus', cls: 'sl-smart sl-cyc',
      body: '## ' + S + 'Slide title' + S + '\n\n' + sa('cycle', ['Plan', 'Do', 'Check', 'Act']), th: () => bar(3, 3, 12) + circ(16, 11, 4.5, 0.12) + circ(16, 6.8, 1.6, 0.5) + circ(20.5, 11, 1.6, 0.5) + circ(16, 15.2, 1.6, 0.5) + circ(11.5, 11, 1.6, 0.5) },

    // Two columns
    { id: 'two-50', name: '50 / 50: text and chart', cat: 'two', cls: 'sl-two', quick: true, short: 'Two columns',
      body: twoBody('Growth is accelerating', 'Both columns get equal weight'), th: () => bar(3, 3, 12) + lines(3, 7, 11, 4) + pic(17, 6.5, 12, 9) },
    { id: 'two-swap', name: '50 / 50, mirrored', cat: 'two', cls: 'sl-two swap',
      body: twoBody('Same markup, mirrored', 'The class "swap" puts the visual first'), th: () => bar(3, 3, 12) + pic(3, 6.5, 12, 9) + lines(18, 7, 11, 4) },
    { id: 'two-60', name: '60 / 40: text leads', cat: 'two', cls: 'sl-two r60',
      body: twoBody('Text leads', 'Use it when the argument matters most'), th: () => bar(3, 3, 12) + lines(3, 7, 15, 4) + pic(21, 6.5, 8, 9) },
    { id: 'two-40', name: '40 / 60: visual leads', cat: 'two', cls: 'sl-two r40',
      body: twoBody('Visual leads', 'Use it for detailed charts'), th: () => bar(3, 3, 12) + lines(3, 7, 8, 4) + pic(14, 6.5, 15, 9) },

    // Comparison
    { id: 'compare-2', name: 'Comparison: 2 columns', cat: 'compare', cls: 'sl-compare c2',
      body: '## ' + S + 'Option A or option B' + S + '\n\n<div class="sl-multi">\n' + col('🛠️', 'Option A: build', 'Full control over features and roadmap.', 'Higher upfront cost and a longer time to value.') + '\n' + col('🛡️', 'Option B: buy', 'Live within weeks, with vendor support.', 'Less flexibility and a recurring licence fee.') + '\n</div>', th: () => bar(3, 3, 12) + cols(2, 3, 7, 26, 9, 2) },
    { id: 'compare-3', name: 'Comparison: 3 columns', cat: 'compare', cls: 'sl-compare c3', quick: true, short: '3 columns',
      body: '## ' + S + 'Slide title' + S + '\n\n<div class="sl-multi">\n' + col('⚡', 'Fast', 'Ship a first version in two weeks and learn from real use.') + '\n' + col('🛡️', 'Safe', 'Review security and privacy before any data moves.') + '\n' + col('📈', 'Scalable', 'Design for ten times today\'s load from the start.') + '\n</div>', th: () => bar(3, 3, 12) + cols(3, 3, 7, 26, 9, 1.5) },
    { id: 'compare-4', name: 'Comparison: 4 columns', cat: 'compare', cls: 'sl-compare c4',
      body: '## ' + S + 'Slide title' + S + '\n\n<div class="sl-multi">\n' + col('⚡', 'Speed', 'Short cycles and quick feedback.') + '\n' + col('🛡️', 'Trust', 'Secure by default and auditable.') + '\n' + col('📈', 'Scale', 'Grows with demand, not with headcount.') + '\n' + col('👥', 'People', 'Easy to learn, pleasant to use.') + '\n</div>', th: () => bar(3, 3, 12) + cols(4, 3, 7, 26, 9, 1) },

    // Big numbers
    { id: 'kpi-1', name: 'Big number: one stat', cat: 'kpi', cls: 'sl-kpi-slide k1',
      body: '## ' + S + 'Slide title' + S + '\n\n' + kpi([['87%', 'of users complete onboarding on day one (sample)']]), th: () => bar(3, 3, 12) + fill(9, 6.5, 14, 9, 0.18) + '<text x="16" y="12.8" text-anchor="middle" font-size="5" font-weight="800" font-family="sans-serif" fill="currentColor" opacity=".8">87%</text>' },
    { id: 'kpi-2', name: 'Big numbers: two stats', cat: 'kpi', cls: 'sl-kpi-slide k2',
      body: '## ' + S + 'Slide title' + S + '\n\n' + kpi([['3.2×', 'faster release cycle'], ['−41%', 'fewer support tickets']]), th: () => bar(3, 3, 12) + cols(2, 4, 6.5, 24, 9, 2) },
    { id: 'kpi-3', name: 'Big numbers: three stats', cat: 'kpi', cls: 'sl-kpi-slide k3', quick: true, short: '3 numbers',
      body: '## ' + S + 'Slide title' + S + '\n\n' + kpi([['€1.8M', 'annual recurring revenue'], ['99.95%', 'service availability'], ['72', 'net promoter score']]), th: () => bar(3, 3, 12) + cols(3, 3, 6.5, 26, 9, 1.5) },

    // Quote
    { id: 'quote-avatar', name: 'Quote with attribution', cat: 'quote', cls: 'quote sl-q1', quick: true, short: 'Quote',
      body: '> ' + S + 'Placeholder quote: describe the problem you had, what changed, and the result you can measure.' + S + '\n\n' + who('AB', 'Attribution name', 'Job title, Company'), th: () => '<text x="3" y="9" font-size="8" font-family="Georgia,serif" fill="currentColor" opacity=".5">“</text>' + lines(8, 6, 20, 3) + circ(5, 14.5, 1.6, 0.5) + lines(8, 14, 8, 1) },
    { id: 'quote-logo', name: 'Testimonial with logo', cat: 'quote', cls: 'quote sl-q2',
      body: '> ' + S + 'Placeholder testimonial: one or two sentences in the customer\'s own words work best.' + S + '\n\n' + who('CD', 'Attribution name', 'Job title, ExampleCo', '\n  <div class="sl-logo">ExampleCo</div>'), th: () => '<text x="3" y="9" font-size="8" font-family="Georgia,serif" fill="currentColor" opacity=".5">“</text>' + lines(8, 6, 20, 3) + circ(5, 14.5, 1.6, 0.5) + lines(8, 14, 8, 1) + fill(22, 13.5, 7, 2, 0.35) },
    { id: 'quote-image', name: 'Quote beside an image', cat: 'quote', cls: 'quote sl-q3', attrs: { bg: 'images/side.jpg', 'bg-side': 'right', 'bg-size': '36%' },
      body: '> ' + S + 'A short, bold quote beside an image.' + S + '\n\n' + who('EF', 'Attribution name', 'Job title, Company'), th: () => pic(21, 0, 11, 18) + '<text x="3" y="9" font-size="8" font-family="Georgia,serif" fill="currentColor" opacity=".5">“</text>' + lines(8, 6, 11, 3) + circ(5, 14.5, 1.6, 0.5) },

    // Timeline and process
    { id: 'time-3', name: 'Timeline: 3 stages', cat: 'process', cls: 'sl-time t3',
      body: '## ' + S + 'Slide title' + S + '\n\n' + steps([['Assess', 'Map the current state and pain points'], ['Pilot', 'Test with one team for six weeks'], ['Scale', 'Roll out with training and support']]), th: () => bar(3, 3, 12) + '<path d="M6 9h20" stroke="currentColor" stroke-width=".5" opacity=".5"/>' + [6, 16, 26].map((x) => circ(x, 9, 1.6, 0.7)).join('') + [4, 14, 24].map((x) => lines(x, 12.5, 5, 2)).join('') },
    { id: 'time-4', name: 'Timeline: 4 stages', cat: 'process', cls: 'sl-time t4', quick: true, short: 'Timeline',
      body: '## ' + S + 'Slide title' + S + '\n\n' + steps([['Q1', 'Research and requirements'], ['Q2', 'Prototype and user tests'], ['Q3', 'Beta with early adopters'], ['Q4', 'General availability']]), th: () => bar(3, 3, 12) + '<path d="M5 9h22" stroke="currentColor" stroke-width=".5" opacity=".5"/>' + [5, 13, 21, 28].map((x) => circ(x, 9, 1.5, 0.7)).join('') + [3, 11, 19, 26].map((x) => lines(x, 12.5, 4, 2)).join('') },
    { id: 'time-5', name: 'Process: 5 stages', cat: 'process', cls: 'sl-time t5',
      body: '## ' + S + 'Slide title' + S + '\n\n' + steps([['Plan', 'Agree on goals'], ['Design', 'Sketch the solution'], ['Build', 'Deliver in sprints'], ['Test', 'Verify quality'], ['Release', 'Ship and monitor']]), th: () => bar(3, 3, 12) + '<path d="M4 9h24" stroke="currentColor" stroke-width=".5" opacity=".5"/>' + [4, 10, 16, 22, 28].map((x) => circ(x, 9, 1.3, 0.7)).join('') + [2.5, 8.5, 14.5, 20.5, 26.5].map((x) => lines(x, 12.5, 3.2, 2)).join('') },
    { id: 'time-vertical', name: 'Process: vertical', cat: 'process', cls: 'sl-time vert',
      body: '## ' + S + 'Slide title' + S + '\n\n<div class="sl-vertical">\n  <div><b>1 · Request</b><br>A team submits a need through the intake form</div>\n  <div><b>2 · Triage</b><br>The product owner sets priority and scope</div>\n  <div><b>3 · Deliver</b><br>The squad builds, reviews and releases</div>\n  <div><b>4 · Learn</b><br>Usage data feeds the next cycle</div>\n</div>', th: () => bar(3, 3, 12) + [0, 1, 2, 3].map((i) => fill(3, 6.5 + i * 2.8, 26, 2.2, 0.2) + fill(3, 6.5 + i * 2.8, 0.7, 2.2, 0.7)).join('') },

    // Grid and bento
    { id: 'grid-2x2', name: 'Grid 2×2: features', cat: 'grid', cls: 'sl-grid-slide g2', quick: true, short: 'Grid',
      body: '## ' + S + 'Slide title' + S + '\n\n<div class="sl-grid">\n' + [card('⚡ Instant search', 'Find any record in under a second.'), card('🔒 Single sign-on', 'One identity across every tool.'), card('📊 Live dashboards', 'Metrics refresh as events arrive.'), card('🔌 Open API', 'Connect the systems you already use.')].join('\n') + '\n</div>', th: () => bar(3, 3, 12) + fill(3, 6.5, 12.5, 4.5, 0.18) + fill(16.5, 6.5, 12.5, 4.5, 0.18) + fill(3, 11.5, 12.5, 4.5, 0.18) + fill(16.5, 11.5, 12.5, 4.5, 0.18) },
    { id: 'grid-3x2', name: 'Grid 3×2: key takeaways', cat: 'grid', cls: 'sl-grid-slide g3',
      body: '## ' + S + 'Slide title' + S + '\n\n<div class="sl-grid three">\n' + [card('1. Focus', 'One message per slide.'), card('2. Contrast', 'Make the important thing obvious.'), card('3. Rhythm', 'Use dividers to reset attention.'), card('4. Evidence', 'Back claims with numbers.'), card('5. Space', 'Leave room to breathe.'), card('6. Action', 'Close with a next step.')].join('\n') + '\n</div>', th: () => bar(3, 3, 12) + [0, 1, 2].map((i) => fill(3 + i * 8.8, 6.5, 8, 4.5, 0.18) + fill(3 + i * 8.8, 11.5, 8, 4.5, 0.18)).join('') },
    { id: 'grid-team', name: 'Grid 3×2: team', cat: 'grid', cls: 'sl-grid-slide g3 team',
      body: '## ' + S + 'The team' + S + '\n\n<div class="sl-grid three">\n' + [team('AB', 'Name One', 'Product lead'), team('CD', 'Name Two', 'Architect'), team('EF', 'Name Three', 'Designer'), team('GH', 'Name Four', 'Engineer'), team('IJ', 'Name Five', 'Data analyst'), team('KL', 'Name Six', 'Customer success')].join('\n') + '\n</div>', th: () => bar(3, 3, 12) + [0, 1, 2].map((i) => circ(7 + i * 8.8, 8.2, 1.4, 0.5) + circ(7 + i * 8.8, 13.4, 1.4, 0.5)).join('') },
    { id: 'grid-bento', name: 'Bento: asymmetric', cat: 'grid', cls: 'sl-grid-slide bento',
      body: '## ' + S + 'Slide title' + S + '\n\n<div class="sl-bento">\n' + [card('Headline feature', 'The large tile carries the main message. Smaller tiles add proof and detail.', 'big'), card('Fast', 'Sub-second response'), card('Secure', 'Encrypted end to end'), card('Extensible', 'Plugins, webhooks and an open API', 'wide')].join('\n') + '\n</div>', th: () => bar(3, 3, 12) + fill(3, 6.5, 13, 9.5, 0.5) + fill(17.5, 6.5, 5.5, 4.5, 0.18) + fill(23.5, 6.5, 5.5, 4.5, 0.18) + fill(17.5, 11.5, 11.5, 4.5, 0.18) },

    // Full-bleed media
    { id: 'bleed-card', name: 'Full-bleed image with text card', cat: 'bleed', cls: 'sl-bleed card', attrs: { bg: 'images/photo.jpg', footer: '' },
      body: '<div class="sl-overlay">\n\n### ' + S + 'Overlaid text card' + S + '\n\nA short message that sits on top of the image.\n\n</div>', th: () => pic(0, 0, 32, 18) + fill(3, 8, 12, 7, 0.9, W) + lines(4.5, 9.5, 9, 3) },
    { id: 'bleed-caption', name: 'Full-bleed image with caption bar', cat: 'bleed', cls: 'sl-bleed bar', attrs: { bg: 'images/side.jpg', footer: '' },
      body: '<div class="sl-caption"><b>' + S + 'Bottom caption bar:' + S + '</b> location, context or photo credit</div>', th: () => pic(0, 0, 32, 18) + fill(0, 14, 32, 4, 0.8) },
    { id: 'bleed-video', name: 'Full-bleed video', cat: 'bleed', cls: 'sl-bleed vid', attrs: { footer: '' },
      body: '<video class="sl-bgvideo" autoplay muted loop playsinline src="media/demo.mp4"></video>\n\n<div class="sl-caption"><b>' + S + 'Full-bleed video:' + S + '</b> plays muted and loops while you present</div>', th: () => fill(0, 0, 32, 18, 0.3) + '<path d="M14 6.5v5l4.6-2.5z" fill="currentColor" opacity=".7"/>' + fill(0, 14, 32, 4, 0.8) },

    // Closing and blank
    { id: 'closing', name: 'Closing', cat: 'end', cls: 'end', short: 'Closing',
      body: '# ' + S + 'Thank you' + S + '\n\nQuestions? · name@example.com', th: () => bar(10, 7, 12) + lines(11, 10.5, 10, 1) },
    { id: 'blank', name: 'Blank canvas', cat: 'blank', cls: 'blank', short: 'Blank',
      body: S + S, th: () => '' },
  ];

  // ------------------------------------------------------------------ the registry
  const reg = { categories, types: new Map(), user: new Set() };
  /** Makes the wireframe of a type (SVG). */
  const thumbSvg = (t, w, hh) => {
    let inner = '';
    try { inner = t.th ? t.th() : bar(3, 3, 12) + lines(3, 7, 24, 3); } catch (e) { inner = ''; }
    return '<svg class="md-st-thumb" viewBox="0 0 32 18" width="' + (w || 64) + '" height="' + (hh || 36) + '" aria-hidden="true"><rect x=".4" y=".4" width="31.2" height="17.2" rx="1.2" fill="var(--ui-surface,#fff)" stroke="currentColor" stroke-opacity=".35" stroke-width=".5"/>' + inner + '</svg>';
  };
  /** A type for MD.slideLayouts (the older name for the registry: name, icon, cls, body). */
  const layoutOf = (t) => ({ name: t.name, icon: 'slide-layout', cls: t.cls || '', attrs: t.attrs || {}, body: t.body || '', cat: t.cat, short: t.short, quick: !!t.quick, user: !!t.user });
  const sync = () => {
    const out = {};
    for (const [id, t] of reg.types) out[id] = layoutOf(t);
    MD.slideLayouts = out;
  };
  /** Adds (or replaces) a slide type. */
  reg.register = (def) => {
    if (!def || !def.id || typeof def.body !== 'string') throw new Error('A slide type needs an id and a body');
    const known = categories.some((c) => c.id === def.cat);
    const t = Object.assign({ cat: 'mine', cls: '', attrs: {}, name: def.id }, def, { cat: known ? def.cat : 'mine' });
    reg.types.set(t.id, t);
    if (t.user) reg.user.add(t.id);
    sync();
    return t;
  };
  reg.unregister = (id) => { reg.types.delete(id); reg.user.delete(id); sync(); };
  reg.get = (id) => reg.types.get(id);
  reg.list = (cat) => [...reg.types.values()].filter((t) => !cat || t.cat === cat);
  reg.thumb = thumbSvg;
  reg.sampleBody = (id) => (reg.get(id) || {}).body || '';
  for (const t of BUILTIN) reg.register(t);

  // ------------------------------------------------------------------ the user's own types
  reg.loadUser = async () => {
    try {
      const r = await MD.api('/api/slide-types');
      for (const id of [...reg.user]) reg.unregister(id);
      reg.dir = r.dir;
      for (const u of r.types || []) reg.register({ id: u.id, name: u.name || u.id, cat: u.cat || 'mine', cls: u.cls || '', attrs: u.attrs || {}, body: u.body || '', user: true });
    } catch (e) { /* the folder is optional */ }
    return reg;
  };
  /** The slide the cursor is on, as {cls, attrs, body} (null when it is not a presentation). */
  const currentSlide = () => {
    const E = MD.editor;
    if (!MD.isDeck()) { MD.toast('Open a presentation first'); return null; }
    const [a, b] = E.slideRange(E.currentSlide());
    const lines = E.get().split('\n').slice(a - 1, b);
    let cls = '', attrs = {};
    if (/^\s*<!--\s*slide\b/.test(lines[0] || '')) {
      const m = lines.shift();
      for (const x of m.matchAll(/([\w-]+)\s*=\s*"([^"]*)"/g)) { if (x[1] === 'class') cls = x[2]; else attrs[x[1]] = x[2]; }
    }
    return { cls, attrs, body: lines.join('\n').replace(/^\s+|\s+$/g, '') };
  };
  const catName = (id) => (categories.find((c) => c.id === id) || {}).name || id;
  /** Asks for a name and a group (a dropdown with all the groups). Resolves {name, cat} or null. */
  const askNameGroup = async (title, name, cat) => {
    const input = h('input.md-input', { value: name || '', spellcheck: false });
    const sel = MD.select(categories.map((c) => [c.id, c.name]), cat);
    const v = await MD.dialog({
      title,
      body: h('div', MD.field('Group', sel, 'The slide type appears in this group.'), MD.field('Name of the slide type', input)),
      buttons: [{ label: 'Cancel', value: null }, { label: 'Save', value: () => ({ name: input.value.trim(), cat: sel.value }), primary: true }],
      onOpen: (dlg) => setTimeout(() => { input.focus(); input.select(); }, 30),
    });
    return v && v.name ? v : null;
  };
  const idOf = (name) => String(name).trim().toLowerCase().replace(/[^a-z0-9_-]/g, '-').replace(/^-+|-+$/g, '').slice(0, 60);
  const write = async (t) => {
    const r = await MD.api('/api/slide-types', { id: t.id, name: t.name, cat: t.cat, cls: t.cls, attrs: t.attrs, body: t.body });
    await reg.loadUser();
    return r;
  };
  /** Saves the slide the cursor is on as a slide type in a group; an own type with that name is replaced. */
  reg.saveCurrent = async (group) => {
    const cur = currentSlide();
    if (!cur) return;
    const known = [...reg.types.values()].find((t) => !t.user && (t.cls || '') === cur.cls);
    const r = await askNameGroup('Save slide as slide type', '', (group && categories.some((c) => c.id === group)) ? group : (known && known.cat !== 'mine') ? known.cat : 'mine');
    if (!r) return;
    let id = idOf(r.name);
    if (!id) { MD.toast('Give the slide type a name'); return; }
    const old = reg.types.get(id);
    if (old && !old.user) id += '-own'; // never hide a built-in type
    const mine = reg.types.get(id);
    if (mine && mine.user && !(await MD.confirm('Replace slide type', '“' + mine.name + '” already exists in ' + catName(mine.cat) + '. Replace it?', 'Replace', 'Cancel'))) return;
    try {
      await write({ id, name: r.name, cat: r.cat, ...cur });
      MD.toast('Saved “' + r.name + '” in ' + catName(r.cat));
    } catch (e) { MD.toast('Could not save the slide type: ' + e.message); }
  };
  /** Puts the slide the cursor is on in an existing own type (name and group stay). */
  reg.replace = async (id) => {
    const t = reg.get(id);
    if (!t || !t.user) return;
    const cur = currentSlide();
    if (!cur) return;
    if (!(await MD.confirm('Replace slide type', 'Replace “' + t.name + '” with the current slide?', 'Replace', 'Cancel'))) return;
    try { await write({ id, name: t.name, cat: t.cat, ...cur }); MD.toast('Replaced “' + t.name + '”'); } catch (e) { MD.toast('Could not replace it: ' + e.message); }
  };
  /** Changes the name and the group of an own type. */
  reg.edit = async (id) => {
    const t = reg.get(id);
    if (!t || !t.user) return;
    const r = await askNameGroup('Slide type', t.name, t.cat);
    if (!r) return;
    try { await write({ id, name: r.name, cat: r.cat, cls: t.cls, attrs: t.attrs, body: t.body }); } catch (e) { MD.toast('Could not save it: ' + e.message); }
  };
  reg.remove = async (id) => {
    const t = reg.get(id);
    if (!t || !t.user) return;
    if (!(await MD.confirm('Remove slide type', 'Remove “' + t.name + '” from ' + catName(t.cat) + '?', 'Remove', 'Cancel'))) return;
    try { await MD.api('/api/slide-types/delete', { id }); await reg.loadUser(); } catch (e) { MD.toast('Could not remove it: ' + e.message); }
  };
  /** The menu of an own type (right-click on its tile). The gallery stays open; `reopen` shows it again after an action. */
  reg.menu = (id, at, reopen) => {
    document.querySelectorAll('.md-st-ctx').forEach((n) => n.remove());
    const el = h('div.md-popup.md-menu.md-submenu.md-st-ctx');
    const off = () => { el.remove(); document.removeEventListener('mousedown', away, true); };
    const away = (e) => { if (!el.contains(e.target)) off(); };
    const item = (label, fn) => {
      const b = h('button.md-menu-item', h('span.md-menu-label', label));
      b.addEventListener('click', async () => { off(); MD.closeMenu(); await fn(); if (reopen) reopen(); });
      el.append(b);
    };
    item('Replace with current slide', () => reg.replace(id));
    item('Rename or move to another group…', () => reg.edit(id));
    item('Remove', () => reg.remove(id));
    document.getElementById('md-menu-root').append(el);
    const w = el.getBoundingClientRect();
    el.style.left = Math.min(at.x, innerWidth - w.width - 8) + 'px';
    el.style.top = Math.min(at.y, innerHeight - w.height - 8) + 'px';
    document.addEventListener('mousedown', away, true);
  };

  MD.slideTypes = reg;
  MD.slideThumb = thumbSvg;
  reg.loadUser();
})();
