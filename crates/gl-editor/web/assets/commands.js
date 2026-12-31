/* mdcraft — commands. Everything the ribbon, the keyboard and command search do is a
 * command with an id (as in WordCraft): MD.run('format.bold'). */
(function () {
  'use strict';
  const MD = window.MD;
  const ML = window.ML;
  const E = MD.editor;
  const { h } = MD;
  const S = E.SEL;

  const commands = new Map();
  /** Registers a command. spec: {label, icon, key, run(args), checked(), enabled(), keywords, editing} */
  function C(id, spec) { spec.id = id; commands.set(id, spec); return spec; }
  MD.commands = commands;
  MD.command = (id) => commands.get(id);

  /** Runs a command by id. */
  MD.run = async (id, args) => {
    const c = commands.get(id);
    if (!c) { console.warn('unknown command', id); return; }
    if (c.enabled && !c.enabled()) return;
    if (c.editing && MD.mode !== 'editing') {
      MD.toast(MD.mode === 'viewing' ? 'Viewing: the document cannot be changed. Switch to Editing.' : 'Reviewing: the text is locked, only comments can be added. Switch to Editing.');
      return;
    }
    if (c.editing) {
      if (MD.backstageOpen && MD.backstageOpen()) MD.closeBackstage();
      if (MD.view && MD.view() === 'read') MD.setView('split');
    }
    try { await c.run(args); } catch (e) { console.error(e); MD.toast(c.label + ': ' + (e.message || e), 6000); }
    MD.refreshRibbon && MD.refreshRibbon();
  };

  let fmt = new Set();
  MD.updateFormatState = () => { fmt = E.activeFormats(); };

  // ================================================================== content libraries
  MD.diagrams = [
    { id: 'flowchart', group: 'Mermaid', name: 'Flowchart', icon: 'dg-flow', lang: 'mermaid', code: 'flowchart LR\n    A[Start] --> B{Decision?}\n    B -- Yes --> C[Do the thing]\n    B -- No --> D[Skip it]\n    C --> E((Done))\n    D --> E' },
    { id: 'sequence', group: 'Mermaid', name: 'Sequence diagram', icon: 'dg-sequence', lang: 'mermaid', code: 'sequenceDiagram\n    autonumber\n    participant U as User\n    participant A as App\n    participant S as Server\n    U->>A: Click "Save"\n    A->>S: POST /documents\n    S-->>A: 201 Created\n    A-->>U: Saved ✓' },
    { id: 'class', group: 'Mermaid', name: 'Class diagram', icon: 'dg-class', lang: 'mermaid', code: 'classDiagram\n    class Document {\n      +String title\n      +String body\n      +save()\n    }\n    class Template {\n      +String id\n      +instantiate() Document\n    }\n    Template ..> Document : creates' },
    { id: 'state', group: 'Mermaid', name: 'State diagram', icon: 'dg-state', lang: 'mermaid', code: 'stateDiagram-v2\n    [*] --> Draft\n    Draft --> Review : submit\n    Review --> Draft : changes requested\n    Review --> Published : approve\n    Published --> [*]' },
    { id: 'er', group: 'Mermaid', name: 'Entity relationship diagram (ERD)', icon: 'dg-er', lang: 'mermaid', code: 'erDiagram\n    CUSTOMER ||--o{ ORDER : places\n    ORDER ||--|{ LINE_ITEM : contains\n    PRODUCT ||--o{ LINE_ITEM : "ordered in"' },
    { id: 'gantt', group: 'Mermaid', name: 'Gantt (timeline)', icon: 'dg-gantt', lang: 'mermaid', code: 'gantt\n    title Project plan\n    dateFormat YYYY-MM-DD\n    section Discovery\n    Interviews        :a1, 2026-11-02, 10d\n    Synthesis         :a2, after a1, 5d\n    section Build\n    Prototype         :b1, after a2, 15d\n    Pilot             :b2, after b1, 10d' },
    { id: 'pie', group: 'Mermaid', name: 'Pie', icon: 'chart-pie', lang: 'mermaid', code: 'pie title Time spent\n    "Writing" : 45\n    "Editing" : 30\n    "Meetings" : 15\n    "Coffee" : 10' },
    { id: 'mindmap', group: 'Mermaid', name: 'Mind map', icon: 'dg-mindmap', lang: 'mermaid', code: 'mindmap\n  root((Product))\n    Users\n      Writers\n      Teams\n    Features\n      Editor\n      Templates\n      Slides\n    Platforms\n      macOS\n      Windows\n      Linux' },
    { id: 'timeline', group: 'Mermaid', name: 'Timeline', icon: 'dg-timeline', lang: 'mermaid', code: 'timeline\n    title Roadmap\n    Q1 : Research : Hiring\n    Q2 : Beta release\n    Q3 : General availability\n    Q4 : Enterprise features' },
    { id: 'journey', group: 'Mermaid', name: 'User journey', icon: 'dg-journey', lang: 'mermaid', code: 'journey\n    title Writing a report\n    section Draft\n      Pick a template: 5: Writer\n      Write the content: 3: Writer\n    section Share\n      Export to PDF: 4: Writer\n      Present to the team: 5: Writer, Team' },
    { id: 'quadrant', group: 'Mermaid', name: 'Quadrant', icon: 'dg-quadrant', lang: 'mermaid', code: 'quadrantChart\n    title Impact vs effort\n    x-axis Low effort --> High effort\n    y-axis Low impact --> High impact\n    quadrant-1 Plan carefully\n    quadrant-2 Quick wins\n    quadrant-3 Fill-ins\n    quadrant-4 Avoid\n    Templates: [0.3, 0.8]\n    Plugins: [0.75, 0.6]\n    Dark mode: [0.2, 0.35]' },
    { id: 'git', group: 'Mermaid', name: 'Git graph', icon: 'dg-git', lang: 'mermaid', code: 'gitGraph\n    commit\n    branch feature\n    checkout feature\n    commit\n    commit\n    checkout main\n    merge feature\n    commit' },
    { id: "gv-flow", group: "Graphviz", name: "Processes, flows & logic (dot)", icon: "dg-graphviz", lang: "dot", code: "digraph Flowchart {\n    rankdir=LR;\n    node [shape=box, style=rounded];\n    Start -> Validate;\n    Validate [shape=diamond, style=\"\"];\n    Validate -> Process [label=\"valid\"];\n    Validate -> Error [label=\"invalid\"];\n    Process -> End;\n}" },
    { id: "gv-arch", group: "Graphviz", name: "Architecture & infrastructure (dot, fdp)", icon: "dg-component", lang: "dot", code: "digraph Architecture {\n    rankdir=LR;\n    subgraph cluster_edge {\n        label=\"Edge Tier\";\n        Client -> \"Load Balancer\" -> \"API Gateway\";\n    }\n    subgraph cluster_services {\n        label=\"Backend\";\n        \"API Gateway\" -> \"Auth Service\";\n        \"API Gateway\" -> \"Order Service\" -> Postgres;\n    }\n}" },
    { id: "gv-deps", group: "Graphviz", name: "Software & build dependencies (dot, sfdp)", icon: "dg-sankey", lang: "dot", code: "digraph Dependencies {\n    \"app\" -> {\"auth\" \"billing\" \"utils\"};\n    \"auth\" -> {\"crypto\" \"utils\"};\n    \"billing\" -> {\"db\" \"utils\"};\n}" },
    { id: "gv-data", group: "Graphviz", name: "Data, schemas & models (dot, neato)", icon: "dg-er", lang: "dot", code: "digraph ERD {\n    rankdir=LR;\n    node [shape=record];\n    Users [label=\"{Users|id : int PK\\nemail : varchar}\"];\n    Orders [label=\"{Orders|id : int PK\\nuser_id : int FK}\"];\n    Users -> Orders [label=\"1..*\"];\n}" },
    { id: "gv-radial", group: "Graphviz", name: "Hierarchies, radial & circular maps (twopi, circo)", icon: "sa-cycle", lang: "dot", code: "digraph RadialMap {\n    layout=twopi;\n    root=\"Core\";\n    \"Core\" -> {\"Network\" \"Storage\" \"Compute\"};\n    \"Network\" -> {\"DNS\" \"CDN\"};\n    \"Storage\" -> {\"S3\" \"Redis\"};\n}" },
    { id: "pu-sequence", group: "PlantUML", sub: "UML diagrams", name: "Sequence diagram", icon: "dg-sequence", lang: "plantuml", code: "@startuml\nactor Writer\nparticipant Glyphra\nWriter -> Glyphra : open template\nGlyphra --> Writer : new document\nWriter -> Glyphra : save\n@enduml" },
    { id: "pu-usecase", group: "PlantUML", sub: "UML diagrams", name: "Use case diagram", icon: "dg-usecase", lang: "plantuml", code: "@startuml\nleft to right direction\nactor User\nrectangle App {\n  User --> (Open a document)\n  User --> (Export to PDF)\n  (Export to PDF) .> (Print) : include\n}\n@enduml" },
    { id: "pu-class", group: "PlantUML", sub: "UML diagrams", name: "Class diagram", icon: "dg-class", lang: "plantuml", code: "@startuml\nclass Document {\n  +title : String\n  +save()\n}\nclass Template\nTemplate <|-- Document\n@enduml" },
    { id: "pu-object", group: "PlantUML", sub: "UML diagrams", name: "Object diagram", icon: "dg-class", lang: "plantuml", code: "@startuml\nobject report {\n  title = \"Q4 report\"\n  pages = 12\n}\nobject author {\n  name = \"Kris\"\n}\nreport --> author : written by\n@enduml" },
    { id: "pu-activity", group: "PlantUML", sub: "UML diagrams", name: "Activity diagram", icon: "dg-activity", lang: "plantuml", code: "@startuml\nstart\n:Write;\nif (Ready?) then (yes)\n  :Publish;\nelse (no)\n  :Review;\nendif\nstop\n@enduml" },
    { id: "pu-component", group: "PlantUML", sub: "UML diagrams", name: "Component diagram", icon: "dg-component", lang: "plantuml", code: "@startuml\n[Editor] --> [Renderer]\n[Renderer] --> [Preview]\ndatabase Files\n[Editor] --> Files\n@enduml" },
    { id: "pu-deploy", group: "PlantUML", sub: "UML diagrams", name: "Deployment diagram", icon: "dg-block", lang: "plantuml", code: "@startuml\nnode \"Laptop\" {\n  artifact \"Glyphra.app\" as app\n}\nnode \"Server\" {\n  database \"Documents\" as db\n}\napp --> db : sync\n@enduml" },
    { id: "pu-state", group: "PlantUML", sub: "UML diagrams", name: "State diagram", icon: "dg-state", lang: "plantuml", code: "@startuml\n[*] --> Draft\nDraft --> Review : submit\nReview --> Published : approve\nPublished --> [*]\n@enduml" },
    { id: "pu-timing", group: "PlantUML", sub: "UML diagrams", name: "Timing diagram", icon: "dg-wavedrom", lang: "plantuml", code: "@startuml\nrobust \"Web Browser\" as WB\nconcise \"Web User\" as WU\n\n@0\nWU is Idle\nWB is Idle\n\n@100\nWU is Waiting\nWB is Processing\n\n@300\nWB is Waiting\n@enduml" },
    { id: "pu-json", group: "PlantUML", sub: "Other diagrams", name: "JSON data", icon: "file-code", lang: "plantuml", code: "@startjson\n{\n  \"title\": \"Report\",\n  \"pages\": 12,\n  \"tags\": [\"draft\", \"internal\"],\n  \"author\": { \"name\": \"Kris\" }\n}\n@endjson" },
    { id: "pu-yaml", group: "PlantUML", sub: "Other diagrams", name: "YAML data", icon: "file-code", lang: "plantuml", code: "@startyaml\ntitle: Report\npages: 12\ntags:\n  - draft\n  - internal\nauthor:\n  name: Kris\n@endyaml" },
    { id: "pu-nwdiag", group: "PlantUML", sub: "Other diagrams", name: "Network diagram (nwdiag)", icon: "dg-block", lang: "plantuml", code: "@startuml\nnwdiag {\n  network dmz {\n    address = \"210.x.x.x/24\"\n    web01 [address = \"210.x.x.1\"];\n    web02 [address = \"210.x.x.2\"];\n  }\n  network internal {\n    address = \"172.x.x.x/24\";\n    web01 [address = \"172.x.x.1\"];\n    db01;\n  }\n}\n@enduml" },
    { id: "pu-salt", group: "PlantUML", sub: "Other diagrams", name: "Wireframe graphical interface", icon: "dg-block", lang: "plantuml", code: "@startsalt\n{\n  Login    | \"MyName   \"\n  Password | \"****     \"\n  [Cancel] | [  OK   ]\n}\n@endsalt" },
    { id: "pu-archimate", group: "PlantUML", sub: "Other diagrams", name: "Archimate diagram", icon: "dg-component", lang: "plantuml", code: "@startuml\n!include <archimate/Archimate>\nBusiness_Actor(customer, \"Customer\")\nBusiness_Service(orders, \"Order service\")\nApplication_Component(shop, \"Web shop\")\nRel_Serving(orders, customer, \"serves\")\nRel_Realization(shop, orders)\n@enduml" },
    { id: "pu-sdl", group: "PlantUML", sub: "Other diagrams", name: "Specification & description language (SDL)", icon: "dg-activity", lang: "plantuml", code: "@startuml\nstart\n:Ready;\n:next(o); <<procedure>>\n:Receiving;\nsplit\n  :nak(i); <<input>>\n  :ack(o); <<output>>\nsplit again\n  :ack(i); <<input>>\n  :i := i + 1; <<task>>\n  :ack(o); <<output>>\nsplit again\n  :check; <<save>>\nend split\n:finish;\nstop\n@enduml" },
    { id: "pu-ditaa", group: "PlantUML", sub: "Other diagrams", name: "Ditaa diagram", icon: "dg-block", lang: "plantuml", code: "@startditaa\n+--------+   +-------+    +-------+\n|        | --+ ditaa +--> |       |\n|  Text  |   +-------+    |diagram|\n|Document|   |!magic!|    |       |\n|     {d}|   |       |    |       |\n+---+----+   +-------+    +-------+\n    :                         ^\n    |       Lots of work      |\n    +-------------------------+\n@endditaa" },
    { id: "pu-gantt", group: "PlantUML", sub: "Other diagrams", name: "Gantt diagram", icon: "dg-gantt", lang: "plantuml", code: "@startgantt\nProject starts 2026-01-05\n[Prototype design] lasts 15 days\n[Test prototype] lasts 10 days\n[Test prototype] starts at [Prototype design]'s end\n@endgantt" },
    { id: "pu-mindmap", group: "PlantUML", sub: "Other diagrams", name: "Mind map diagram", icon: "dg-mindmap", lang: "plantuml", code: "@startmindmap\n* Product\n** Users\n** Features\n*** Editor\n*** Slides\n@endmindmap" },
    { id: "pu-wbs", group: "PlantUML", sub: "Other diagrams", name: "Work breakdown structure diagram (WBS)", icon: "sa-hierarchy", lang: "plantuml", code: "@startwbs\n* Launch\n** Design phase\n*** Prototype\n*** Review\n** Build phase\n*** Develop\n*** Test\n@endwbs" },
    { id: "pu-math", group: "PlantUML", sub: "Other diagrams", name: "Mathematics (AsciiMath or JLaTeXMath)", icon: "eq-sum", lang: "plantuml", code: "@startmath\nf(t)=(a_0)/2 + sum_(n=1)^ooo (a_n cos((n pi t)/L) + b_n sin((n pi t)/L))\n@endmath" },
    { id: "pu-erd", group: "PlantUML", sub: "Other diagrams", name: "Entity relationship diagram (ERD)", icon: "dg-er", lang: "plantuml", code: "@startuml\nentity User {\n  *id : number <<generated>>\n  --\n  *name : text\n}\nentity Order {\n  *id : number <<generated>>\n  --\n  user_id : number <<FK>>\n}\nUser ||--o{ Order\n@enduml" },
    { id: "wd-signal", group: "WaveDrom", name: "Digital timing & waveform diagrams (signal)", icon: "dg-wavedrom", lang: "wavedrom", code: "{\n  signal: [\n    { name: 'clk',  wave: 'p.....|...' },\n    { name: 'Data', wave: 'x.345x|=.x', data: ['head', 'body', 'tail', 'data'] },\n    { name: 'Req',  wave: '0.1..0|1.0', node: '..a..b....' },\n    {},\n    { name: 'Ack',  wave: '0...10|..1', node: '....c....d' }\n  ],\n  edge: [\n    'a~>c t_ack',\n    'b~>d t_rel'\n  ]\n}" },
    { id: "wd-reg", group: "WaveDrom", name: "Register & bitfield maps (reg)", icon: "dg-bitfield", lang: "wavedrom", code: "{\n  reg: [\n    { bits: 4,  name: 'MODE',  attr: 'RW',  type: 7 },\n    { bits: 2,  name: 'EN',    rotate: -45, type: 6 },\n    { bits: 2,  name: 'IRQ',   rotate: -45, type: 5 },\n    { bits: 4 },\n    { bits: 4,  name: 'ERR',   attr: 'W1C', type: 2 },\n    { bits: 16, name: 'COUNT', attr: 'RO',  type: 3 }\n  ],\n  config: {\n    bits: 32,\n    lanes: 2,\n    hspace: 760\n  }\n}" },
    { id: "wd-assign", group: "WaveDrom", name: "Logic schematics (assign)", icon: "dg-block", lang: "wavedrom", code: "{\n  assign: [\n    ['xor_out', ['|',\n      ['&', ['~', 'a'], 'b'],\n      ['&', ['~', 'b'], 'a']\n    ]],\n    ['q_out', ['ffern', 'd', 'clk', 'en', 'rst_n']]\n  ]\n}" },
    { id: "wd-rtl", group: "WaveDrom", name: "Live simulation & RTL views (WaveQL / RTL Viz)", icon: "dg-block", lang: "wavedrom", code: "{\n  assign: [\n    ['sum', ['+', 'a', 'b']],\n    ['sel', ['?:', 'mode', 'sum', ['^', 'a', 'b']]],\n    ['q', ['ffe', 'sel', 'clk', 'en']]\n  ]\n}" },
  ];
  MD.charts = [
    { id: 'bar', name: 'Bar chart', icon: 'chart', code: '{\n  type: "bar",\n  data: {\n    labels: ["Q1", "Q2", "Q3", "Q4"],\n    datasets: [\n      { label: "2025", data: [12, 19, 15, 22] },\n      { label: "2026", data: [16, 23, 21, 30] }\n    ]\n  },\n  options: { plugins: { title: { display: true, text: "Revenue (k€)" } } }\n}' },
    { id: 'line', name: 'Line chart', icon: 'chart-line', code: '{\n  type: "line",\n  data: {\n    labels: ["Jan", "Feb", "Mar", "Apr", "May", "Jun"],\n    datasets: [{ label: "Active users", data: [120, 190, 260, 310, 420, 515], tension: 0.3, fill: true }]\n  },\n  options: { plugins: { title: { display: true, text: "Growth" } } }\n}' },
    { id: 'doughnut', name: 'Doughnut chart', icon: 'chart-pie', code: '{\n  type: "doughnut",\n  data: {\n    labels: ["Product", "Services", "Licences"],\n    datasets: [{ data: [55, 30, 15] }]\n  },\n  options: { plugins: { title: { display: true, text: "Revenue mix" } } }\n}' },
    { id: 'radar', name: 'Radar chart', icon: 'chart', code: '{\n  type: "radar",\n  data: {\n    labels: ["Speed", "Quality", "Cost", "Scope", "Risk"],\n    datasets: [{ label: "Plan A", data: [4, 5, 3, 4, 2] }, { label: "Plan B", data: [3, 4, 5, 3, 4] }]\n  }\n}' },
    { id: 'vega', name: 'Vega-Lite chart', icon: 'chart', lang: 'vega-lite', code: '{\n  "$schema": "https://vega.github.io/schema/vega-lite/v5.json",\n  "data": { "values": [\n    {"team": "North", "sales": 28}, {"team": "South", "sales": 55},\n    {"team": "East", "sales": 43}, {"team": "West", "sales": 91}\n  ]},\n  "mark": "bar",\n  "encoding": {\n    "x": {"field": "team", "type": "nominal"},\n    "y": {"field": "sales", "type": "quantitative"}\n  }\n}' },
    { id: 'csv', name: 'Chart from a CSV table', icon: 'csv', lang: 'csv {chart="bar" title="Units sold"}', code: 'Month,Units\nJan,120\nFeb,150\nMar,170\nApr,160' },
  ];
  MD.callouts = [
    { id: 'NOTE', name: 'Note', text: 'Useful information that readers should know.' },
    { id: 'TIP', name: 'Tip', text: 'A helpful suggestion for doing things better.' },
    { id: 'IMPORTANT', name: 'Important', text: 'Key information readers need to succeed.' },
    { id: 'WARNING', name: 'Warning', text: 'Urgent information that needs attention.' },
    { id: 'CAUTION', name: 'Caution', text: 'The risks or negative outcomes of an action.' },
  ];
  MD.codeLanguages = [['python', 'Python'], ['javascript', 'JavaScript'], ['typescript', 'TypeScript'], ['rust', 'Rust'], ['bash', 'Shell (bash)'], ['json', 'JSON'], ['yaml', 'YAML'], ['sql', 'SQL'], ['html', 'HTML'], ['css', 'CSS'], ['go', 'Go'], ['java', 'Java'], ['csharp', 'C#'], ['cpp', 'C++'], ['text', 'Plain text']];
  // A small "Hello, world!" example for every language in the code menu
  // A small example per language: each one does something different (not just "Hello, world")
  MD.hello = {
    "python": "# Prime numbers below 50 and a few statistics\nfrom statistics import mean, median\n\ndef primes(limit):\n    sieve = [True] * limit\n    sieve[0:2] = [False, False]\n    for i in range(2, int(limit ** 0.5) + 1):\n        if sieve[i]:\n            sieve[i * i::i] = [False] * len(sieve[i * i::i])\n    return [n for n, is_prime in enumerate(sieve) if is_prime]\n\nfound = primes(50)\nprint(\"Primes:\", found)\nprint(\"Count :\", len(found))\nprint(\"Mean  :\", round(mean(found), 2), \"median:\", median(found))",
    "javascript": "// Count the words in a text and show the most frequent ones\nconst text = \"the quick brown fox jumps over the lazy dog the end\";\nconst counts = {};\nfor (const word of text.split(\" \")) {\n  counts[word] = (counts[word] || 0) + 1;\n}\nconst top = Object.entries(counts)\n  .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))\n  .slice(0, 3);\nconsole.log(JSON.stringify(top));\nconsole.table(top.map(([word, n]) => ({ word, n })));",
    "typescript": "// A typed interface and a generic helper\ninterface Product {\n  name: string;\n  price: number;\n}\n\nfunction total<T>(items: T[], pick: (item: T) => number): number {\n  return items.reduce((sum, item) => sum + pick(item), 0);\n}\n\nconst cart: Product[] = [\n  { name: \"Notebook\", price: 4.5 },\n  { name: \"Pen\", price: 1.25 },\n  { name: \"Ruler\", price: 2 },\n];\nconsole.log(`Items: ${cart.length}, total: ${total(cart, (p) => p.price).toFixed(2)}`);",
    "java": "import java.util.*;\nimport java.util.stream.*;\n\npublic class Main {\n    record Person(String name, int age) {}\n\n    public static void main(String[] args) {\n        List<Person> people = List.of(new Person(\"Ada\", 36), new Person(\"Linus\", 28), new Person(\"Grace\", 45));\n        List<String> adults = people.stream()\n            .filter(p -> p.age() > 30)\n            .sorted(Comparator.comparing(Person::name))\n            .map(Person::name)\n            .collect(Collectors.toList());\n        System.out.println(\"Older than 30: \" + adults);\n        System.out.println(\"Average age: \" + people.stream().mapToInt(Person::age).average().orElse(0));\n    }\n}",
    "csharp": "using System;\nusing System.Linq;\n\nvar scores = new[] { 72, 91, 85, 64, 98 };\nvar passed = scores.Where(s => s >= 70).OrderByDescending(s => s);\nConsole.WriteLine($\"Passed: {string.Join(\", \", passed)}\");\nConsole.WriteLine($\"Average: {scores.Average():F1}\");",
    "c": "#include <stdio.h>\n\n/* Multiply two 2x2 matrices */\nint main(void) {\n    int a[2][2] = {{1, 2}, {3, 4}};\n    int b[2][2] = {{5, 6}, {7, 8}};\n    int c[2][2] = {{0}};\n    for (int i = 0; i < 2; i++)\n        for (int j = 0; j < 2; j++)\n            for (int k = 0; k < 2; k++)\n                c[i][j] += a[i][k] * b[k][j];\n    for (int i = 0; i < 2; i++)\n        printf(\"%d %d\\n\", c[i][0], c[i][1]);\n    return 0;\n}",
    "cpp": "#include <algorithm>\n#include <iostream>\n#include <map>\n#include <string>\n#include <vector>\n\nint main() {\n    std::vector<std::string> words = {\"pear\", \"apple\", \"fig\", \"apple\", \"pear\", \"apple\"};\n    std::map<std::string, int> counts;\n    for (const auto& w : words) counts[w]++;\n    std::vector<std::pair<std::string, int>> sorted(counts.begin(), counts.end());\n    std::sort(sorted.begin(), sorted.end(), [](auto& x, auto& y) { return x.second > y.second; });\n    for (const auto& [word, n] : sorted) std::cout << word << \": \" << n << \"\\n\";\n    return 0;\n}",
    "rust": "// A trait, two structs and an iterator\ntrait Shape {\n    fn area(&self) -> f64;\n}\n\nstruct Circle(f64);\nstruct Rect(f64, f64);\n\nimpl Shape for Circle {\n    fn area(&self) -> f64 { std::f64::consts::PI * self.0 * self.0 }\n}\nimpl Shape for Rect {\n    fn area(&self) -> f64 { self.0 * self.1 }\n}\n\nfn main() {\n    let shapes: Vec<Box<dyn Shape>> = vec![Box::new(Circle(1.5)), Box::new(Rect(2.0, 3.0))];\n    let total: f64 = shapes.iter().map(|s| s.area()).sum();\n    println!(\"Total area: {total:.2}\");\n}",
    "go": "package main\n\nimport (\n\t\"fmt\"\n\t\"sync\"\n)\n\n// Square numbers in parallel with goroutines\nfunc main() {\n\tvar wg sync.WaitGroup\n\tresults := make([]int, 5)\n\tfor i := range results {\n\t\twg.Add(1)\n\t\tgo func(n int) {\n\t\t\tdefer wg.Done()\n\t\t\tresults[n] = (n + 1) * (n + 1)\n\t\t}(i)\n\t}\n\twg.Wait()\n\tfmt.Println(\"Squares:\", results)\n}",
    "php": "<?php\n// Sort an associative array and format the output\n$stock = [\"apples\" => 12, \"pears\" => 4, \"plums\" => 9];\narsort($stock);\nforeach ($stock as $fruit => $count) {\n    printf(\"%-8s %3d\\n\", $fruit, $count);\n}\necho \"Total: \" . array_sum($stock) . \"\\n\";",
    "swift": "// An enum with associated values and a switch\nenum Weather {\n    case sunny\n    case rainy(mm: Int)\n    case snowy(cm: Int)\n}\n\nfunc describe(_ w: Weather) -> String {\n    switch w {\n    case .sunny: return \"Sunny: wear sunglasses\"\n    case .rainy(let mm): return \"Rain, \\(mm) mm: take an umbrella\"\n    case .snowy(let cm): return \"Snow, \\(cm) cm: take a scarf\"\n    }\n}\n\nfor w in [Weather.sunny, .rainy(mm: 6), .snowy(cm: 3)] {\n    print(describe(w))\n}",
    "kotlin": "data class Book(val title: String, val pages: Int)\n\nfun main() {\n    val books = listOf(Book(\"Short\", 90), Book(\"Medium\", 240), Book(\"Long\", 610))\n    val (long, short) = books.partition { it.pages > 200 }\n    println(\"Long: ${long.map { it.title }}\")\n    println(\"Short: ${short.map { it.title }}\")\n    println(\"Pages in total: ${books.sumOf { it.pages }}\")\n}",
    "dart": "// A class with a getter and a list transformation\nclass Rectangle {\n  final double width, height;\n  Rectangle(this.width, this.height);\n  double get area => width * height;\n}\n\nvoid main() {\n  final shapes = [Rectangle(2, 3), Rectangle(4, 5), Rectangle(1, 1)];\n  final areas = shapes.map((s) => s.area).toList()..sort();\n  print('Areas: $areas');\n  print('Largest: ${areas.last}');\n}",
    "objectivec": "#import <Foundation/Foundation.h>\n\nint main(int argc, const char * argv[]) {\n    @autoreleasepool {\n        NSArray *names = @[@\"Mia\", @\"Noah\", @\"Eva\", @\"Liam\"];\n        NSArray *sorted = [names sortedArrayUsingSelector:@selector(compare:)];\n        NSLog(@\"Sorted: %@\", [sorted componentsJoinedByString:@\", \"]);\n        NSLog(@\"Longest name has %lu letters\", (unsigned long)[[names valueForKeyPath:@\"@max.length\"] unsignedIntegerValue]);\n    }\n    return 0;\n}",
    "r": "# Summary statistics and a linear fit\nx <- c(1, 2, 3, 4, 5, 6, 7, 8)\ny <- c(2.1, 3.9, 6.2, 7.8, 10.1, 12.2, 13.8, 16.1)\nprint(summary(y))\nfit <- lm(y ~ x)\ncat(\"Slope:\", round(coef(fit)[2], 3), \"Intercept:\", round(coef(fit)[1], 3), \"\\n\")",
    "julia": "# Solve a small system of linear equations\nusing LinearAlgebra\n\nA = [2.0 1.0; 1.0 3.0]\nb = [3.0, 5.0]\nx = A \\ b\nprintln(\"Solution: \", round.(x, digits = 3))\nprintln(\"Determinant: \", det(A))",
    "fortran": "program integrate\n    implicit none\n    integer, parameter :: n = 1000\n    real(8) :: h, s\n    integer :: i\n    ! trapezoidal rule for sin(x) from 0 to pi\n    h = acos(-1.0d0) / n\n    s = 0.0d0\n    do i = 1, n - 1\n        s = s + sin(i * h)\n    end do\n    s = h * (s + 0.5d0 * (sin(0.0d0) + sin(n * h)))\n    print '(A, F8.5)', 'Integral of sin(x) from 0 to pi: ', s\nend program integrate",
    "sql": "-- A small table, some rows and a grouped query\nCREATE TABLE orders (customer TEXT, amount REAL);\nINSERT INTO orders VALUES ('Ada', 12.5), ('Bo', 40), ('Ada', 7.5), ('Bo', 10), ('Cy', 3);\n\nSELECT customer, COUNT(*) AS orders, SUM(amount) AS total\nFROM orders\nGROUP BY customer\nORDER BY total DESC;",
    "graphql": "# Ask for a user, their latest posts and a comment count\nquery UserWithPosts($id: ID!, $first: Int = 3) {\n  user(id: $id) {\n    name\n    posts(first: $first, orderBy: CREATED_AT_DESC) {\n      title\n      commentCount\n    }\n  }\n}",
    "cypher": "// People who know each other, and the friends of friends\nMATCH (a:Person {name: 'Ada'})-[:KNOWS]->(b:Person)-[:KNOWS]->(c:Person)\nWHERE c <> a\nRETURN DISTINCT c.name AS friendOfFriend\nORDER BY friendOfFriend",
    "json": "{\n  \"name\": \"glyphra\",\n  \"version\": \"0.3.1\",\n  \"scripts\": { \"build\": \"cargo build --release\" },\n  \"keywords\": [\"markdown\", \"editor\"],\n  \"private\": true\n}",
    "yaml": "# A small service definition\nservice:\n  name: web\n  replicas: 3\n  ports: [80, 443]\n  env:\n    LOG_LEVEL: info\n    FEATURES:\n      - search\n      - export",
    "xml": "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<library>\n  <book id=\"1\" lang=\"en\">\n    <title>Markdown in practice</title>\n    <author>A. Writer</author>\n  </book>\n  <book id=\"2\" lang=\"nl\">\n    <title>Schrijven met tekst</title>\n    <author>B. Schrijver</author>\n  </book>\n</library>",
    "toml": "# Application settings\ntitle = \"Glyphra\"\n\n[server]\nhost = \"127.0.0.1\"\nport = 8080\n\n[[plugins]]\nname = \"charts\"\nenabled = true",
    "bash": "# Count the files per extension in the current folder\nfor f in *; do\n  [ -f \"$f\" ] && echo \"${f##*.}\"\ndone | sort | uniq -c | sort -rn | head -5\necho \"Folder: $(basename \"$PWD\")\"",
    "powershell": "# Services sorted by name and a calculated property\n$numbers = 1..5\n$squares = $numbers | ForEach-Object { [pscustomobject]@{ Number = $_; Square = $_ * $_ } }\n$squares | Format-Table -AutoSize\n\"Sum of squares: $(($squares | Measure-Object Square -Sum).Sum)\"",
    "terraform": "variable \"environment\" {\n  type    = string\n  default = \"dev\"\n}\n\nresource \"local_file\" \"greeting\" {\n  filename = \"${path.module}/${var.environment}.txt\"\n  content  = \"Deployed to ${var.environment}\"\n}\n\noutput \"path\" {\n  value = local_file.greeting.filename\n}",
    "ansible": "- name: Prepare a web server\n  hosts: webservers\n  become: true\n  vars:\n    packages: [nginx, git]\n  tasks:\n    - name: Install packages\n      ansible.builtin.package:\n        name: \"{{ item }}\"\n        state: present\n      loop: \"{{ packages }}\"\n    - name: Start nginx\n      ansible.builtin.service:\n        name: nginx\n        state: started\n        enabled: true"
};
  // Code blocks by kind of language: [group, [[fence id, name], …]]
  MD.codeGroups = [
    ['General', [['python', 'Python'], ['javascript', 'JavaScript'], ['typescript', 'TypeScript'], ['java', 'Java'], ['csharp', 'C#'], ['c', 'C'], ['cpp', 'C++'], ['rust', 'Rust'], ['go', 'Go'], ['php', 'PHP']]],
    ['Mobile', [['swift', 'Swift'], ['kotlin', 'Kotlin'], ['dart', 'Dart'], ['javascript', 'JavaScript'], ['typescript', 'TypeScript'], ['java', 'Java'], ['objectivec', 'Objective-C']]],
    ['Statistics and mathematics', [['python', 'Python'], ['r', 'R'], ['julia', 'Julia'], ['fortran', 'Fortran']]],
    ['Database & data querying', [['sql', 'SQL'], ['graphql', 'GraphQL'], ['cypher', 'Cypher']]],
    ['Data serialization', [['json', 'JSON'], ['yaml', 'YAML'], ['xml', 'XML'], ['toml', 'TOML']]],
    ['Shell scripting', [['bash', 'Bash'], ['powershell', 'PowerShell'], ['terraform', 'Terraform'], ['yaml', 'Ansible', 'ansible']]],
  ];
  // Languages that can run in the preview ("Run code chunks" in the settings); they get a Code | Result frame
  MD.runnable = ['python', 'javascript', 'typescript', 'java', 'csharp', 'c', 'cpp', 'rust', 'go', 'php', 'swift', 'kotlin', 'dart', 'objectivec', 'r', 'julia', 'fortran', 'sql', 'bash', 'powershell'];
  MD.equations = [
    { name: 'Inline math', icon: 'eq-inline', tex: null, inline: true },
    { name: 'Display equation', icon: 'eq-display', tex: S + 'E = mc^2' + S },
    { name: 'Quadratic formula', icon: 'eq-quadratic', tex: 'x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}' },
    { name: 'Sum', icon: 'eq-sum', tex: '\\sum_{i=1}^{n} i = \\frac{n(n+1)}{2}' },
    { name: 'Integral', icon: 'eq-integral', tex: '\\int_0^\\infty e^{-x^2}\\,dx = \\frac{\\sqrt{\\pi}}{2}' },
    { name: 'Matrix', icon: 'eq-matrix', tex: 'A = \\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}' },
    { name: 'Aligned equations', icon: 'eq-aligned', tex: '\\begin{aligned}\nf(x) &= (x+1)^2 \\\\\n     &= x^2 + 2x + 1\n\\end{aligned}' },
    { name: 'Cases', icon: 'eq-cases', tex: '|x| = \\begin{cases} x & x \\ge 0 \\\\ -x & x < 0 \\end{cases}' },
    { name: 'Fraction', icon: 'eq-fraction', tex: '\\frac{a}{b} + \\frac{c}{d} = \\frac{ad + bc}{bd}' },
    { name: 'Limit', icon: 'eq-limit', tex: '\\lim_{x \\to 0} \\frac{\\sin x}{x} = 1' },
    { name: 'Chemical equation', icon: 'eq-chemical', tex: '\\ce{2H2 + O2 -> 2H2O}' },
  ];
  // the slide types (MD.slideLayouts) are in slide-types.js, loaded after this file
  MD.slideLayouts = MD.slideLayouts || {};
  MD.themes = [
    { id: 'office', name: 'Office', kind: 'document', colors: ['#1f3864', '#2e74b5', '#f2f2f2'], font: 'Source Sans 3' },
    { id: 'report', name: 'Report', kind: 'document', colors: ['#14324a', '#c0392b', '#f5f1e8'], font: 'Source Serif 4' },
    { id: 'classic', name: 'Classic', kind: 'document', colors: ['#111111', '#555555', '#ffffff'], font: 'Source Serif 4' },
    { id: 'modern', name: 'Modern', kind: 'document', colors: ['#0f766e', '#111827', '#ecfdf5'], font: 'Inter' },
    { id: 'letter', name: 'Letter', kind: 'document', colors: ['#2d3a4a', '#8a6d3b', '#fbfaf7'], font: 'Source Serif 4' },
    { id: 'newsletter', name: 'Newsletter', kind: 'document', colors: ['#7c2d12', '#ea580c', '#fff7ed'], font: 'Source Sans 3' },
    { id: 'github', name: 'GitHub', kind: 'document', colors: ['#1f2328', '#0969da', '#f6f8fa'], font: 'system-ui' },
    { id: 'paper', name: 'Paper', kind: 'deck', colors: ['#ffffff', '#1d4ed8', '#111827'], font: 'Inter' },
    { id: 'aurora', name: 'Aurora', kind: 'deck', colors: ['#120c2e', '#7c3aed', '#22d3ee'], font: 'Inter' },
    { id: 'midnight', name: 'Midnight', kind: 'deck', colors: ['#0b1220', '#38bdf8', '#e2e8f0'], font: 'Inter' },
    { id: 'sunrise', name: 'Sunrise', kind: 'deck', colors: ['#fff7ed', '#f97316', '#7c2d12'], font: 'Source Sans 3' },
    { id: 'corporate', name: 'Corporate', kind: 'deck', colors: ['#ffffff', '#1e3a8a', '#0ea5e9'], font: 'Source Sans 3' },
    { id: 'chalk', name: 'Chalkboard', kind: 'deck', colors: ['#1f3a2e', '#f1f5d8', '#facc15'], font: 'Source Serif 4' },
    { id: 'ocean', name: 'Ocean', kind: 'deck', colors: ['#063a4f', '#14b8a6', '#ecfeff'], font: 'Inter' },
  ];
  MD.emoji = ['smile', 'grin', 'wink', 'thinking', 'tada', 'rocket', 'fire', 'sparkles', 'star', 'heart', 'thumbsup', 'thumbsdown', 'clap', 'wave', 'eyes', 'bulb', 'memo', 'pushpin', 'calendar', 'chart_with_upwards_trend', 'chart_with_downwards_trend', 'bar_chart', 'warning', 'x', 'white_check_mark', 'heavy_check_mark', 'question', 'exclamation', 'lock', 'key', 'gear', 'wrench', 'hammer', 'package', 'zap', 'bug', 'books', 'book', 'link', 'email', 'phone', 'computer', 'globe_with_meridians', 'house', 'office', 'moneybag', 'dollar', 'euro', 'trophy', 'medal_sports', 'dart', 'hourglass', 'alarm_clock', 'coffee', 'pizza', 'sunny', 'cloud', 'umbrella', 'snowflake', 'seedling', 'evergreen_tree', 'earth_africa', 'airplane', 'car', 'red_circle', 'large_blue_circle', 'green_heart', 'arrow_right', 'arrow_up', 'arrow_down', '100'];
  MD.symbols = '© ® ™ § ¶ † ‡ • · … — – ± × ÷ ≈ ≠ ≤ ≥ ∞ → ← ↑ ↓ ⇒ ⇔ ✓ ✗ ★ ☆ € £ ¥ ¢ ° ‰ µ π Ω α β γ δ ε θ λ σ φ ω Σ Δ √ ∫ ∂ ∇ ∈ ∉ ⊂ ∪ ∩ ∀ ∃ ¼ ½ ¾ ² ³ « » „ “ ” ‘ ’'.split(' ');

  // ================================================================== file
  C('file.backstage', { label: 'File', icon: 'file', key: 'Alt+F', run: () => { if (MD.doc && MD.doc.open) { if (MD.backstageOpen()) MD.closeBackstage(); MD.selectTab('file'); } else MD.openBackstage('home'); } });
  C('file.recent', { label: 'Open recent…', icon: 'clock', keywords: 'recent files documents history', run: () => MD.showRecentPage() });
  C('file.openRecent', { label: 'Open Recent', icon: 'clock', keywords: 'recent files documents history list', run: () => MD.showRecentPage() });
  C('file.export', { label: 'Export…', icon: 'export', keywords: 'pdf html word docx office share', run: () => MD.exportDialog() });
  C('file.exportDocx', { label: 'Export as Office Document File (.docx)…', icon: 'file-text', keywords: 'word docx office microsoft', run: () => MD.exportDocx() });
  C('file.home', { label: 'Home', icon: 'home', keywords: 'glyphra start', enabled: () => MD.isNative(), run: () => MD.native('home') });
  C('file.close-backstage', { label: 'Back to the document', icon: 'arrow-left', run: () => MD.closeBackstage() });
  C('file.new', { label: 'New…', icon: 'file-plus', key: 'Mod+N', keywords: 'template create', run: () => (MD.doc && MD.doc.open ? MD.showNewPane() : MD.openBackstage('new')) });
  C('file.newBlank', { label: 'New blank document', icon: 'file-md', run: () => MD.uiNew('blank') });
  C('file.newDeck', { label: 'New blank presentation', icon: 'file-slides', run: () => MD.uiNew('blank-deck') });
  C('file.open', { label: 'Open…', icon: 'folder-open', key: 'Mod+O', run: () => MD.openDialog() });
  C('file.autosave', { label: 'AutoSave', keywords: 'save automatically', checked: () => !!MD.pref('autosave'), run: () => {
    MD.setPref('autosave', !MD.pref('autosave'));
    MD.toast(MD.pref('autosave') ? 'AutoSave is on: saved documents are saved while you type.' : 'AutoSave is off.');
  } });
  C('file.save', { label: 'Save', icon: 'save', key: 'Mod+S', enabled: () => !!MD.doc.open, run: () => MD.save() });
  C('file.saveAs', { label: 'Save As…', icon: 'save-as', key: 'Mod+Shift+S', run: () => MD.saveAs() });
  C('file.printPage', { label: 'Print', icon: 'printer', keywords: 'pdf paper page setup preview', run: () => (MD.doc && MD.doc.open ? MD.showPrintPane() : ML.print()) });
  C('file.print', { label: 'Print…', icon: 'printer', key: 'Mod+P', keywords: 'pdf paper', run: () => ML.print() });
  C('file.exportHtml', { label: 'Export as web page (HTML)…', icon: 'web', keywords: 'html share publish', run: () => MD.exportHtml() });
  C('file.exportPdf', { label: 'Export as PDF…', icon: 'pdf', keywords: 'pdf print', run: () => MD.exportPdf() });
  C('file.copyRich', { label: 'Copy as formatted text', icon: 'clipboard-rich', keywords: 'clipboard word outlook email paste rich html', run: () => MD.copyRich() });
  C('file.close', { label: 'Close Document', icon: 'x', run: () => MD.closeDocument() });
  C('file.newWindow', { label: 'New window', icon: 'window', key: 'Mod+Shift+N', run: () => MD.newWindow() });
  C('file.info', { label: 'Document properties', icon: 'info', keywords: 'title author metadata front matter', run: () => (MD.doc && MD.doc.open ? MD.showInfoPane() : MD.openBackstage('info')) });
  C('file.settings', { label: 'Settings', icon: 'settings', keywords: 'options preferences', key: 'Mod+,', run: () => { MD.native('settings', {}).catch(() => MD.toast('Settings are in Glyphra’s own window.')); } });
  C('file.recover', { label: 'Recover unsaved documents', icon: 'recover', run: () => MD.openBackstage('home') });

  // ================================================================== edit
  const ed = { editing: true };
  C('edit.undo', { label: 'Undo', icon: 'undo', key: 'Mod+Z', enabled: () => !!MD.doc.open, run: () => { E.undo(); E.focus(); } });
  C('edit.redo', { label: 'Redo', icon: 'redo', key: MD.isMac ? 'Mod+Shift+Z' : 'Mod+Y', enabled: () => !!MD.doc.open, run: () => { E.redo(); E.focus(); } });
  C('edit.cut', { ...ed, label: 'Cut', icon: 'cut', run: async () => { const t = E.selectedText(); if (!t) return; await clip(t); E.insert(''); } });
  C('edit.copy', { ...ed, label: 'Copy', icon: 'copy', run: async () => { const t = E.selectedText(); if (t) { await clip(t); MD.toast('Copied'); } } });
  C('edit.paste', { ...ed, label: 'Paste', icon: 'paste', run: async () => {
    try { const t = await navigator.clipboard.readText(); E.insert(t); }
    catch (e) { MD.toast('Use ' + MD.keyLabel('Mod+V') + ' to paste (the clipboard is protected)'); E.focus(); }
  } });
  C('edit.selectAll', { ...ed, label: 'Select all', icon: 'select-all', run: () => E.selectAll() });
  C('edit.find', { ...ed, label: 'Find…', icon: 'find', key: 'Mod+F', run: () => E.openFind() });
  C('edit.replace', { ...ed, label: 'Replace…', icon: 'replace', key: MD.isMac ? 'Mod+Alt+F' : 'Mod+H', run: () => MD.setPane('find') });
  C('edit.goto', { ...ed, label: 'Go to line…', icon: 'arrow-left', key: 'Mod+G', run: async () => { const v = await MD.prompt('Go to line', 'Line number', String(E.cursorPos().line)); if (v && +v) E.goToLine(+v - 1); } });
  async function clip(t) { try { await navigator.clipboard.writeText(t); } catch (e) { document.execCommand('copy'); } }

  // ================================================================== format
  C('format.bold', { ...ed, label: 'Bold', icon: 'bold', key: 'Mod+B', keywords: 'strong', run: () => E.toggleWrap('**'), checked: () => fmt.has('bold') });
  C('format.italic', { ...ed, label: 'Italic', icon: 'italic', key: 'Mod+I', keywords: 'emphasis', run: () => E.toggleWrap('*'), checked: () => fmt.has('italic') });
  C('format.underline', { ...ed, label: 'Underline', icon: 'underline', key: 'Mod+U', run: () => E.toggleWrap('<u>', '</u>'), checked: () => fmt.has('underline') });
  C('format.strike', { ...ed, label: 'Strikethrough', icon: 'strike', key: 'Mod+Shift+X', run: () => E.toggleWrap('~~'), checked: () => fmt.has('strike') });
  C('format.code', { ...ed, label: 'Inline code', icon: 'code', key: 'Mod+E', keywords: 'monospace', run: () => E.toggleWrap('`', '`', 'code'), checked: () => fmt.has('code') });
  // Highlight, font colour, font and size: <span style="…"> / <div style="…"> (see E.applyStyle).
  // args.color from the colour picker ('none' removes); without args the button applies the
  // last colour picked, or removes the highlight the cursor is in.
  const styleNow = () => { try { return E.styleAt(); } catch (e) { return new Map(); } };
  MD.cssFontName = (f) => (/^[A-Za-z][A-Za-z -]*$/.test(f) ? f : "'" + f.replace(/'/g, '') + "'");
  MD.plainFontName = (v) => String(v || '').split(',')[0].trim().replace(/^["']|["']$/g, '');
  const colorCmd = (prop, pref, fallback) => (a) => {
    if (a && a.color !== undefined) {
      if (a.color !== 'none') MD.setPref(pref, a.color);
      E.applyStyle({ [prop]: a.color === 'none' ? null : a.color });
      return;
    }
    // ==marked== text (checked now, not from the ribbon's state, which follows the cursor a moment later)
    if (prop === 'background-color' && E.activeFormats().has('highlight')) { E.toggleWrap('==', '=='); return; }
    if (styleNow().has(prop)) E.applyStyle({ [prop]: null });
    else E.applyStyle({ [prop]: MD.pref(pref) || fallback });
  };
  C('format.highlight', { ...ed, label: 'Highlight', icon: 'highlight', key: 'Mod+Shift+H', keywords: 'mark marker yellow background colour color', run: colorCmd('background-color', 'highlightColor', 'yellow'), checked: () => fmt.has('highlight') || styleNow().has('background-color') });
  C('format.color', { ...ed, label: 'Font color', icon: 'font-color', key: 'Mod+Shift+C', keywords: 'text colour color red', run: colorCmd('color', 'fontColor', '#c00000') });
  C('format.fontFamily', { ...ed, label: 'Font', icon: 'font', keywords: 'typeface family arial', run: (a) => {
    const f = a && a.family != null ? String(a.family).trim() : '';
    if (f) MD.rememberFont(f);
    E.applyStyle({ 'font-family': f ? MD.cssFontName(f) : null }, { block: !!(a && a.block) });
  } });
  C('format.fontSize', { ...ed, label: 'Font size', icon: 'font-size', keywords: 'points pt bigger smaller', run: (a) => {
    let v = a && a.size != null ? String(a.size).trim() : '';
    if (/^\d+(\.\d+)?$/.test(v)) v += 'pt';
    if (v && !/^\d+(\.\d+)?(pt|px|em|rem|%)$/.test(v)) { MD.toast('Font size: a number such as 12 or 12pt'); return; }
    E.applyStyle({ 'font-size': v || null }, { block: !!(a && a.block) });
  } });
  const SIZES = [8, 9, 10, 10.5, 11, 12, 14, 16, 18, 20, 22, 24, 26, 28, 36, 48, 72];
  MD.fontSizes = SIZES;
  const stepSize = (dir) => {
    const cur = parseFloat(styleNow().get('font-size')) || parseFloat(E.frontMatter().fontsize) || 12;
    const next = dir > 0 ? SIZES.find((s) => s > cur) || 96 : [...SIZES].reverse().find((s) => s < cur) || 6;
    MD.run('format.fontSize', { size: next + 'pt' });
  };
  C('format.grow', { ...ed, label: 'Increase font size', icon: 'font-grow', run: () => stepSize(1) });
  C('format.shrink', { ...ed, label: 'Decrease font size', icon: 'font-shrink', run: () => stepSize(-1) });
  /** Recently used fonts (first in the font list). */
  MD.rememberFont = (f) => { const r = (MD.pref('recentFonts') || []).filter((x) => x !== f); r.unshift(f); MD.setPref('recentFonts', r.slice(0, 8)); };
  /** The installed fonts ({family, mono, sans, serif, bundled}), from the server, once. */
  let fontsPromise = null;
  MD.fonts = () => (fontsPromise = fontsPromise || MD.api('/api/fonts').then((r) => r.fonts || []).catch(() => { fontsPromise = null; return []; }));
  // Title and Subtitle: a block with a font size (and weight / colour); written as HTML so that every
  // export shows it the same way
  const PARA_STYLES = { title: { 'font-size': '36px', 'font-weight': '700', 'line-height': '1.15' }, subtitle: { 'font-size': '24px', color: '#6b7280' } };
  const CLEAR_PARA = { 'font-size': null, 'font-weight': null, 'line-height': null, color: null };
  const paraStyle = () => { const fs = styleNow().get('font-size'); return fs === '36px' ? 'title' : fs === '24px' && styleNow().get('color') === '#6b7280' ? 'subtitle' : null; };
  // Title and Subtitle are blocks of their own (<div class="ml-title">): the theme and the style set decide how they look.
  // Documents with the older look (a font size on a block) are still recognised and are changed over.
  const classOf = { title: 'ml-title', subtitle: 'ml-subtitle' };
  const setPara = (name) => () => {
    const old = paraStyle();
    if (old) E.applyStyle(CLEAR_PARA, { block: true });
    if (old === name) return;
    E.setBlockClass(classOf[name]);
  };
  const isPara = (name) => E.blockClass() === classOf[name] || paraStyle() === name;
  C('format.title', { ...ed, label: 'Title', icon: 'heading', keywords: 'style document title big cover', run: setPara('title'), checked: () => isPara('title') });
  C('format.subtitle', { ...ed, label: 'Subtitle', icon: 'heading', keywords: 'style document subtitle cover', run: setPara('subtitle'), checked: () => isPara('subtitle') });

  // Change case, badges, alignment, shading, lists (Home › Font and Paragraph)
  C('format.case', { ...ed, label: 'Change case', icon: 'text-case', keywords: 'uppercase lowercase capitalize sentence toggle', run: (a) => { if (!E.changeCase((a && a.mode) || 'upper')) MD.toast('Select some text first'); } });
  const BADGES = {
    green: { 'background-color': '#dcfce7', color: '#166534', 'border-radius': '999px', padding: '0 .6em', 'font-size': '.85em', 'font-weight': '600' },
    amber: { 'background-color': '#fef3c7', color: '#92400e', 'border-radius': '999px', padding: '0 .6em', 'font-size': '.85em', 'font-weight': '600' },
    red: { 'background-color': '#fee2e2', color: '#991b1b', 'border-radius': '999px', padding: '0 .6em', 'font-size': '.85em', 'font-weight': '600' },
  };
  MD.badges = BADGES;
  const badgeNow = () => { const bg = styleNow().get('background-color'), r = styleNow().get('border-radius'); return r === '999px' ? Object.keys(BADGES).find((k) => BADGES[k]['background-color'] === bg) || null : null; };
  C('format.badge', { ...ed, label: 'Badge', icon: 'badge', keywords: 'status label pill green amber red', run: (a) => {
    const kind = (a && a.color) || 'green';
    if (kind === 'none') { E.applyStyle(Object.fromEntries(Object.keys(BADGES.green).map((k) => [k, null]))); return; }
    E.applyStyle(BADGES[kind] || BADGES.green);
  }, checked: () => !!badgeNow() });
  C('format.align', { ...ed, label: 'Alignment', icon: 'align-left', keywords: 'left center right justify', run: (a) => {
    const mode = (a && a.mode) || 'left';
    E.applyStyle({ 'text-align': mode === 'left' ? null : mode }, { block: true });
  }, checked: (a) => (styleNow().get('text-align') || 'left') === ((a && a.mode) || 'left') });
  C('format.shading', { ...ed, label: 'Shading', icon: 'shading', keywords: 'paragraph background colour color fill', run: (a) => {
    if (a && a.color !== undefined) {
      if (a.color !== 'none') MD.setPref('shadingColor', a.color);
      E.applyStyle({ 'background-color': a.color === 'none' ? null : a.color }, { block: true });
      return;
    }
    E.applyStyle({ 'background-color': MD.pref('shadingColor') || '#E7E6E6' }, { block: true });
  } });
  C('format.list', { ...ed, label: 'List', icon: 'list-bullet', hidden: true, run: (a) => E.setList(a || { kind: 'bullet' }) });
  C('format.listStart', { ...ed, label: 'Numbering starts at…', icon: 'list-number', hidden: true, run: async (a) => {
    const v = await MD.prompt('Numbering', 'Start at', '1');
    if (v && /^\d+$/.test(String(v).trim())) E.setList({ kind: 'number', delim: (a && a.delim) || '.', start: +v });
  } });
  // Lists get their look from properties on the <div> around the list: --md-b1 (bullet), --md-n1 / n2 / n3 (numbers)
  const wrapList = (props) => { if (E.restyleList(props)) return; E.selectList(); E.applyStyle({ '--md-ml': null, '--md-ns1': null, '--md-cp1': null, '--md-cs1': null, '--md-n1': null, '--md-n2': null, '--md-n3': null, '--md-b1': null, '--md-b2': null, '--md-b3': null, '--md-legal': null, ...props }, { block: true, reuse: true }); };
  C('format.bullet', { ...ed, label: 'Bullet library', icon: 'list-bullet', hidden: true, run: async (a) => {
    let id = (a && a.id) || 'disc', css;
    if (id === 'custom') {
      const v = await MD.prompt('Define new bullet', 'Bullet character', '•');
      if (!v || !String(v).trim()) return;
      css = "'" + String(v).trim().slice(0, 3).replace(/['";:\\]/g, '') + "  '";
    } else css = MD.bulletCss[id];
    E.selectList();
    if (id === 'none') { E.setList({ kind: 'none' }); return; }
    E.setList({ kind: 'bullet', marker: '-' });
    wrapList({ '--md-b1': css || null });
  } });
  C('format.numbering', { ...ed, label: 'Numbering', icon: 'list-number', key: 'Mod+Shift+7', keywords: 'list ordered', run: (a) => {
    if (!a || !a.id) { E.toggleLines('number'); return; }
    E.selectList();
    if (a.id === 'none') { E.setList({ kind: 'none' }); return; }
    E.setList({ kind: 'number', delim: a.id === 'decp' ? ')' : '.' });
    wrapList({ '--md-n1': MD.numberCss[a.id] || null });
  }, checked: () => fmt.has('number') });
  // ---- number formats: a number type (1, i, I, a, A, Greek, Cyrillic, Georgian) inside a text, for Numbering and for every level of a multilevel list
  const ALPHA = {
    grl: [...'αβγδεζηθικλμνξοπρστυφχψω'], gru: [...'ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ'],
    cyl: [...'абвгдежзиклмнопрстуфхцчшщэюя'], cyu: [...'АБВГДЕЖЗИКЛМНОПРСТУФХЦЧШЩЭЮЯ'],
    kal: Array.from({ length: 33 }, (_, i) => String.fromCodePoint(0x10d0 + i)), kau: Array.from({ length: 33 }, (_, i) => String.fromCodePoint(0x1c90 + i)),
  };
  const NUMS = [['dec', '1, 2, 3, …', 'decimal'], ['lr', 'i, ii, iii, …', 'lower-roman'], ['ur', 'I, II, III, …', 'upper-roman'], ['la', 'a, b, c, …', 'lower-alpha'], ['ua', 'A, B, C, …', 'upper-alpha'],
    ['grl', 'α, β, γ, … (Greek)', 'md-a-grl'], ['gru', 'Α, Β, Γ, … (Greek)', 'md-a-gru'], ['cyl', 'а, б, в, … (Cyrillic)', 'md-a-cyl'], ['cyu', 'А, Б, В, … (Cyrillic)', 'md-a-cyu'],
    ['kal', 'ა, ბ, გ, … (Georgian)', 'md-a-kal'], ['kau', 'Ა, Ბ, Გ, … (Georgian)', 'md-a-kau']];
  const cssStyle = (id) => NUMS.find((x) => x[0] === id)[2];
  const cleanText = (v, n) => String(v || '').replace(/['";\\{}]/g, '').slice(0, n);
  /** "Artikel <type>." -> ['Artikel ', '.'] (without <type> the number comes last) */
  const splitFormat = (f) => { const t = cleanText(f, 40), k = t.indexOf('<type>'); return k < 0 ? [t, ''] : [t.slice(0, k), t.slice(k + 6)]; };
  const token = (num) => numText(num, 1);
  const esc = (t) => t.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const standalone = (t) => new RegExp('(?<![\\p{L}\\p{N}])' + esc(t) + '(?![\\p{L}\\p{N}])', 'u');
  /** The template of the field text: the first number of the type is replaced by <type>. */
  const toTemplate = (text, num) => { const t = cleanText(text, 40), m = standalone(token(num)).exec(t); return m ? t.slice(0, m.index) + '<type>' + t.slice(m.index + m[0].length) : t; };
  const fromTemplate = (tpl, num) => String(tpl).replace('<type>', token(num));
  MD.numberFields = (init) => numberFields(init);
  const numberFields = (init) => {
    const num = MD.select(NUMS.map(([id, l]) => [id, l]), init.num);
    const format = h('input.md-input', { value: fromTemplate(init.format, init.num), placeholder: '1.', spellcheck: false, maxlength: 40 });
    let last = init.num;
    // another number type: the first number in the text follows it
    num.addEventListener('change', () => { format.value = fromTemplate(toTemplate(format.value, last), num.value); last = num.value; });
    return { num, format, set: (n, tpl) => { num.value = n; last = n; format.value = fromTemplate(tpl, n); }, template: () => toTemplate(format.value, num.value),
      nodes: [MD.field('Number type', num), MD.field('Number format', format, 'Text before and after the first number, e.g. Artikel 1.')] };
  };
  C('format.numberFormat', { ...ed, label: 'Define new number format…', icon: 'list-number', hidden: true, run: async () => {
    const f = numberFields({ num: 'dec', format: '<type>.' });
    const v = await MD.dialog({ title: 'Define new number format', body: h('div', ...f.nodes), buttons: [{ label: 'Cancel', value: null }, { label: 'OK', value: () => ({ num: f.num.value, format: f.template() }), primary: true }] });
    if (!v) return;
    const [, post] = splitFormat(v.format);
    E.selectList();
    E.setList({ kind: 'number', delim: post.trim().startsWith(')') ? ')' : '.' });
    // the same format on every level
    wrapList(levelCss(Array.from({ length: LEVELS }, () => ({ ...levelDefaults()[0], num: v.num, format: v.format, follow: 'space' }))));
  } });
  // A multilevel list of up to 6 levels: every level has its own number format, position and indent.
  const LEVELS = 6;
  const levelDefaults = () => Array.from({ length: LEVELS }, (_, i) => ({ num: ['dec', 'la', 'lr', 'dec', 'la', 'lr'][i], format: '<type>)', include: 0, start: 1, align: 'left', at: 0, indent: 0.64, follow: 'tab' }));
  const roman = (n, up) => { const r = [[1000, 'm'], [900, 'cm'], [500, 'd'], [400, 'cd'], [100, 'c'], [90, 'xc'], [50, 'l'], [40, 'xl'], [10, 'x'], [9, 'ix'], [5, 'v'], [4, 'iv'], [1, 'i']]; let o = ''; for (const [v, t] of r) while (n >= v) { o += t; n -= v; } return up ? o.toUpperCase() : o; };
  const alpha = (n, letters) => { let o = ''; const m = letters.length; while (n > 0) { n--; o = letters[n % m] + o; n = Math.floor(n / m); } return o; };
  const LAT = [...'abcdefghijklmnopqrstuvwxyz'], LATU = LAT.map((c) => c.toUpperCase());
  const numText = (num, n) => (num === 'lr' ? roman(n, false) : num === 'ur' ? roman(n, true) : num === 'la' ? alpha(n, LAT) : num === 'ua' ? alpha(n, LATU) : ALPHA[num] ? alpha(n, ALPHA[num]) : String(n));
  MD.numText = numText;
  MD.numIdOf = (style) => (NUMS.find((x) => x[2] === style) || NUMS[0])[0];
  const levelLabel = (L, idx) => {
    const me = L[idx], [pre, post] = splitFormat(me.format);
    let t = '';
    for (let j = me.include; j > 0 && j < idx + 1; j++) t += numText(L[j - 1].num, L[j - 1].start) + '.';
    return pre + t + numText(me.num, me.start) + post;
  };
  const levelCss = (L) => {
    const css = { '--md-ml': '1', '--md-n1': null, '--md-b1': null, '--md-legal': null, '--md-ns1': null };
    L.forEach((me, idx) => {
      const k = idx + 1, q = (t) => "'" + t + "'";
      const [pre, post] = splitFormat(me.format);
      let expr = pre ? q(pre) + ' ' : '';
      for (let j = me.include; j > 0 && j < k; j++) expr += 'counter(ml' + j + ', ' + cssStyle(L[j - 1].num) + ") '.' ";
      expr = me.glyph ? q(me.glyph + ' ') : expr + 'counter(ml' + k + ', ' + cssStyle(me.num) + ') ' + q(post + ' ');
      css['--md-m' + k] = expr;
      const dflt = (name, v, def) => { css[name + k] = v === def ? null : v; };
      dflt('--md-s', String(Math.max(0, me.start - 1)), '0');
      const tab = me.follow === 'tab';
      const boxWidth = Math.max(0, me.indent - me.at);
      dflt('--md-lp', me.indent + 'cm', '0.64cm');
      dflt('--md-bl', tab ? '0cm' : Math.round((me.at - me.indent) * 100) / 100 + 'cm', '0cm');
      dflt('--md-bp', tab ? 'absolute' : 'static', 'absolute');
      dflt('--md-ba', me.at + 'cm', '0cm');
      dflt('--md-bw', tab ? boxWidth + 'cm' : 'auto', '0.64cm');
      dflt('--md-j', me.align, 'left');
      dflt('--md-bg', me.follow === 'space' ? '.3em' : '0', '0');
    });
    return css;
  };
  const headingDefaults = () => Array.from({ length: LEVELS }, (_, i) => ({ ...levelDefaults()[i], num: 'dec', format: '<type>', include: i ? 1 : 0 }));
  const parseHeadingLevels = (text) => {
    const parts = String(text || '').split('|');
    if (parts.length !== LEVELS) return null;
    const out = parts.map((p) => { const [num, format, include] = p.split('~'); return NUMS.some((x) => x[0] === num) ? { ...levelDefaults()[0], num, format: format || '<type>', include: +include || 0 } : null; });
    return out.every(Boolean) ? out : null;
  };
  // the content of the number in front of a heading, as the page's CSS counters n1…n6 (and for the editor)
  const headingExpr = (L, k) => {
    const me = L[k - 1], [pre, post] = splitFormat(me.format), q = (t) => "'" + t + "'";
    let expr = pre ? q(pre) + ' ' : '';
    for (let j = me.include; j > 0 && j < k; j++) expr += 'counter(n' + j + ', ' + cssStyle(L[j - 1].num) + ") '.' ";
    return expr + 'counter(n' + k + ', ' + cssStyle(me.num) + ') ' + q(post + ' ');
  };
  MD.headingExprs = (text) => { const L = parseHeadingLevels(text); return L ? L.map((_, i) => headingExpr(L, i + 1)) : null; };
  MD.headingPresets = {
    dec: ["counter(n1) ' '", "counter(n1) '.' counter(n2) ' '", "counter(n1) '.' counter(n2) '.' counter(n3) ' '", "counter(n1) '.' counter(n2) '.' counter(n3) '.' counter(n4) ' '", null, null],
    chapter: ["'Chapter ' counter(n1) ' '", "counter(n1) '.' counter(n2) ' '", "counter(n1) '.' counter(n2) '.' counter(n3) ' '", "counter(n1) '.' counter(n2) '.' counter(n3) '.' counter(n4) ' '", null, null],
    article: ["'Article ' counter(n1, upper-roman) '. '", "'Section ' counter(n1) '.' counter(n2, decimal-leading-zero) '. '", "'(' counter(n3, lower-alpha) ') '", "'(' counter(n4, lower-roman) ') '", null, null],
    outline: ["counter(n1, upper-roman) '. '", "counter(n2, upper-alpha) '. '", "counter(n3) '. '", "counter(n4, lower-alpha) ') '", "'(' counter(n5) ') '", "'(' counter(n6, lower-alpha) ') '"],
    true: [null, "counter(n2) '. '", "counter(n2) '.' counter(n3) ' '", "counter(n2) '.' counter(n3) '.' counter(n4) ' '", null, null],
  };
  const defineLevels = async (heads, saved) => {
    const L = saved || (heads ? headingDefaults() : levelDefaults());
    let cur = 0;
    const levelBtns = h('div.md-ml-levels'), preview = h('div.md-ml-preview');
    const f = numberFields(L[0]);
    const include = MD.select([['0', '']], '0');
    const start = h('input.md-input', { type: 'number', min: 1, step: 1 });
    const align = MD.select([['left', 'Left'], ['center', 'Center'], ['right', 'Right']], 'left');
    const at = h('input.md-input', { type: 'number', step: 0.1, min: 0 });
    const indent = h('input.md-input', { type: 'number', step: 0.1, min: 0 });
    const follow = MD.select([['tab', 'Tab character'], ['space', 'Space'], ['none', 'Nothing']], 'tab');
    const restart = h('input', { type: 'checkbox', checked: true, disabled: true });
    const draw = () => {
      preview.replaceChildren(...L.map((me, i) => h('div.md-ml-line' + (i === cur ? '.sel' : ''), { style: { paddingLeft: (i * 22) + 'px' } }, h('span.md-ml-num', levelLabel(L, i)), h('span.md-ml-bar'))));
      levelBtns.replaceChildren(...L.map((_, i) => h('button.md-btn' + (i === cur ? '.md-primary' : ''), { type: 'button', onclick: () => { cur = i; load(); } }, String(i + 1))));
    };
    const read = () => {
      const me = L[cur];
      Object.assign(me, { num: f.num.value, format: f.template(), include: +include.value || 0, start: Math.max(1, parseInt(start.value, 10) || 1), align: align.value,
        at: Math.max(0, parseFloat(at.value) || 0), indent: Math.max(0, parseFloat(indent.value) || 0), follow: follow.value });
      draw();
    };
    const load = () => {
      const me = L[cur];
      f.set(me.num, me.format);
      include.replaceChildren(h('option', { value: '0' }, ''), ...Array.from({ length: cur }, (_, j) => h('option', { value: String(j + 1) }, 'Level ' + (j + 1))));
      include.value = String(me.include < cur + 1 ? me.include : 0); include.disabled = cur === 0;
      start.value = me.start; align.value = me.align; at.value = me.at; indent.value = me.indent; follow.value = me.follow;
      restart.disabled = true;
      draw();
    };
    for (const c of [f.num, f.format, include, start, align, at, indent, follow]) { c.addEventListener('input', read); c.addEventListener('change', read); }
    const right = heads ? [MD.field('Include level number', include)]
      : [MD.field('Include level number', include), MD.field('Start at', start), MD.field('Restart list', restart),
        h('div.md-ml-two', MD.field('Alignment', align), MD.field('at (cm)', at)), MD.field('Text indent (cm)', indent), MD.field('Follow number with', follow)];
    const body = h('div.md-ml-dlg',
      h('div.md-ml-left', ...f.nodes, h('div.md-ml-sel-label', heads ? 'Select heading level' : 'Select level'), h('div.md-ml-pick', levelBtns, preview)),
      h('div.md-ml-right', ...right));
    load();
    const ok = await MD.dialog({ title: heads ? 'Define new heading numbering' : 'Define new multilevel list', width: 760, body, buttons: [{ label: 'Cancel', value: false }, { label: 'OK', value: true, primary: true }] });
    return ok ? L : null;
  };
  C('format.multilevelDefine', { ...ed, label: 'Define new multilevel list…', icon: 'list-multilevel', hidden: true, run: async () => {
    const L = await defineLevels(false);
    if (!L) return;
    E.selectList();
    E.setList({ kind: 'number', delim: ')' });
    wrapList(levelCss(L));
  } });
  // The headings of the document with a numbering of their own: one format per heading level (front matter)
  C('format.headingNumberDefine', { ...ed, label: 'Define new heading numbering…', icon: 'list-multilevel', hidden: true, run: async () => {
    const L = await defineLevels(true, parseHeadingLevels(E.frontMatter()['numbered-levels']));
    if (!L) return;
    E.setFrontMatter({ numbered: 'custom', 'numbered-levels': L.map((me) => [me.num, me.format.replace(/[~|]/g, ''), me.include].join('~')).join('|') });
  } });
  C('format.multilevelList', { ...ed, label: 'Multilevel list (selected list)', icon: 'list-multilevel', hidden: true, run: (a) => {
    const id = (a && a.preset) || 'paren';
    E.selectList();
    if (id === 'plain') { wrapList({}); return; }
    const base = levelDefaults();
    const glyphs = id === 'arrows' ? ['➢', '✓', '–'] : ['●', '○', '■'];
    const L = id === 'legal' ? base.map((me, i) => ({ ...me, num: 'dec', format: '<type>.', include: i ? 1 : 0, follow: 'space' }))
      : id === 'bullets' || id === 'arrows' ? base.map((me, i) => ({ ...me, glyph: glyphs[i % 3], follow: 'space' }))
      : base.map((me, i) => ({ ...me, num: ['dec', 'la', 'lr'][i % 3], format: '<type>)' }));
    E.setList(id === 'bullets' || id === 'arrows' ? { kind: 'bullet', marker: '-' } : { kind: 'number', delim: id === 'legal' ? '.' : ')' });
    wrapList(levelCss(L));
  } });
  // The headings of the document numbered as a multilevel list (it starts with Heading 1)
  C('format.multilevel', { ...ed, label: 'Multilevel list', icon: 'list-multilevel', keywords: 'outline numbered headings 1.1 1.1.1', run: (a) => {
    const id = a && a.heading;
    E.setFrontMatter({ numbered: a && a.mode === 'none' ? null : id || 'dec' });
    if (!(a && a.mode === 'none')) {
      const first = /^\s{0,3}(#{1,6})\s/m.exec(E.get().replace(/^---\r?\n[\s\S]*?\r?\n(---|\.\.\.)\r?\n?/, ''));
      if (!first || first[1].length !== 1) MD.toast('A multilevel list starts with Heading 1');
    }
  }, checked: () => !!E.frontMatter().numbered && !/^(false|no|off)$/i.test(String(E.frontMatter().numbered)) });

  // Glyphra (the host window): AI Chat and AI Tools
  C('ai.chat', { label: 'AI Chat', icon: 'ai-chat', keywords: 'assistant ai panel', enabled: () => MD.isNative(), run: () => MD.native('ai-chat') });
  C('ai.tools', { label: 'AI Tools', icon: 'ai-tools', keywords: 'assistant ai translate proofread', enabled: () => MD.isNative(), run: () => MD.native('ai-tools') });
  C('edit.findReplace', { ...ed, label: 'Find & Replace…', icon: 'replace', keywords: 'search find replace', run: () => E.openReplace() });
  C('format.sub', { ...ed, label: 'Subscript', icon: 'subscript', key: 'Mod+=', run: () => E.toggleWrap('<sub>', '</sub>', '2'), checked: () => E.inTag && E.inTag('sub') });
  C('format.sup', { ...ed, label: 'Superscript', icon: 'superscript', key: 'Mod+Shift+=', run: () => E.toggleWrap('<sup>', '</sup>', '2'), checked: () => E.inTag && E.inTag('sup') });
  C('format.clear', { ...ed, label: 'Clear formatting', icon: 'clear', key: 'Mod+Space', run: () => E.clearFormatting() });
  C('format.normal', { ...ed, label: 'Normal', icon: 'pilcrow', key: 'Mod+Alt+0', run: () => { if (paraStyle()) E.applyStyle(CLEAR_PARA, { block: true }); else if (E.blockClass()) E.setBlockClass(null); else E.setHeading(0); }, checked: () => E.currentHeading() === 0 && !paraStyle() && !E.blockClass() });
  for (let i = 1; i <= 6; i++) C('format.h' + i, { ...ed, label: 'Heading ' + i, icon: 'heading', key: i <= 4 ? 'Mod+Alt+' + i : null, keywords: 'title style', run: () => E.setHeading(i), checked: () => E.currentHeading() === i });
  C('format.bullets', { ...ed, label: 'Bullets', icon: 'list-bullet', key: 'Mod+Shift+8', keywords: 'list unordered', run: () => E.toggleLines('bullet'), checked: () => fmt.has('bullet') });
  C('format.checklist', { ...ed, label: 'Checklist', icon: 'list-check', key: 'Mod+Shift+9', keywords: 'task todo', run: () => E.toggleLines('task'), checked: () => fmt.has('task') });
  C('format.quote', { ...ed, label: 'Quote', icon: 'quote', key: 'Mod+Shift+.', keywords: 'blockquote', run: () => E.toggleLines('quote'), checked: () => fmt.has('quote') });
  C('format.indent', { ...ed, label: 'Increase indent', icon: 'indent', key: 'Mod+]', run: () => { CM.indentMore(E.view); E.focus(); } });
  C('format.outdent', { ...ed, label: 'Decrease indent', icon: 'outdent', key: 'Mod+[', run: () => { CM.indentLess(E.view); E.focus(); } });

  // ================================================================== insert
  C('insert.table', { ...ed, label: 'Table', icon: 'table', keywords: 'grid rows columns', run: (a) => { const r = (a && a.rows) || 3, c = (a && a.cols) || 3; E.insertBlock(E.tableMarkdown(r, c)); } });
  C('insert.tableDialog', { ...ed, label: 'Insert table…', icon: 'table', run: async () => {
    const rows = h('input.md-input', { type: 'number', min: 2, max: 100, value: 4 });
    const cols = h('input.md-input', { type: 'number', min: 1, max: 20, value: 3 });
    const v = await MD.dialog({ title: 'Insert table', body: h('div.md-form-row', MD.field('Rows (with the header)', rows), MD.field('Columns', cols)), buttons: [{ label: 'Cancel', value: null }, { label: 'Insert', primary: true, value: () => ({ rows: +rows.value, cols: +cols.value }) }] });
    if (v) MD.run('insert.table', v);
  } });
  C('table.addRow', { ...ed, label: 'Add row', icon: 'plus', keywords: 'table', run: () => E.tableAddRow() });
  C('table.addCol', { ...ed, label: 'Add column', icon: 'plus', keywords: 'table', run: () => E.tableAddCol() });
  C('table.delRow', { ...ed, label: 'Delete row', icon: 'minus', keywords: 'table', run: () => E.tableDelRow() });
  C('table.format', { ...ed, label: 'Tidy table', icon: 'table', keywords: 'align pipes format', run: () => E.formatTable() });
  C('insert.csv', { ...ed, label: 'Table from CSV file…', icon: 'csv', keywords: 'spreadsheet import data excel', run: async () => {
    const p = await MD.pickFile({ title: 'Insert a CSV file', filter: 'data', extensions: ['csv', 'tsv'] });
    if (!p) return;
    const rel = await MD.relativeAsset(p, false);
    E.insertBlock('@import "' + rel + '" {caption="' + S + MD.basename(p).replace(/\.\w+$/, '') + S + '"}');
  } });
  MD.imageTypes = ['png', 'jpg', 'jpeg', 'gif', 'svg', 'webp', 'avif', 'bmp', 'ico', 'tif', 'tiff', 'heic'];
  const insertImage = (rel, alt) => E.insertBlock('![' + S + alt + S + '](' + encodePath(rel) + ' "' + alt + '")');
  // Image ▾ › from a file: the file is copied into the images folder of the document
  C('insert.picture', { ...ed, label: 'Image from file…', icon: 'picture', keywords: 'image picture photo figure png jpg', run: async () => {
    const p = await MD.pickFile({ title: 'Insert an image', filter: 'image', extensions: MD.imageTypes });
    if (!p) return;
    const rel = await MD.relativeAsset(p, true);
    insertImage(rel, MD.basename(p).replace(/\.\w+$/, '').replace(/[-_]+/g, ' '));
  } });
  // Image ▾ › from the clipboard: saved as a .png in the images folder of the document
  C('insert.pictureClipboard', { ...ed, label: 'Image from clipboard…', icon: 'picture-clipboard', keywords: 'paste image screenshot png', run: async () => {
    try {
      const v = await MD.api('/api/clipboard-image', { doc: MD.docPath ? MD.docPath() : '' });
      MD.toast(v.copied ? 'Image saved in the document’s images folder' : 'Image taken from the clipboard');
      insertImage(v.path, MD.basename(decodeURI(v.path)).replace(/\.\w+$/, ''));
    } catch (e) { MD.toast(String((e && e.message) || e).replace(/^.*?:\s*/, '') || 'There is no image on the clipboard.'); }
  } });
  C('insert.video', { ...ed, label: 'Video or audio…', icon: 'video', keywords: 'movie mp4 sound music youtube', run: async () => {
    const p = await MD.pickFile({ title: 'Insert a video or audio file', filter: 'image', extensions: ['mp4', 'webm', 'mkv', 'mov', 'avi', 'm4v', 'mp3', 'wav', 'ogg', 'm4a', 'flac'] });
    if (!p) return;
    const rel = await MD.relativeAsset(p, false);
    E.insertBlock('![' + S + MD.basename(p) + S + '](' + encodePath(rel) + '){width=640}');
  } });
  C('insert.online', { ...ed, label: 'Online video…', icon: 'video', keywords: 'youtube vimeo', run: async () => {
    const u = await MD.prompt('Online video', 'YouTube or Vimeo link', '', { placeholder: 'https://youtu.be/…' });
    if (u) E.insertBlock('![Video](' + u.trim() + ')');
  } });
  function encodePath(p) { return /[\s()]/.test(p) ? '<' + p + '>' : p; }
  C('insert.link', { ...ed, label: 'Link…', icon: 'link', key: 'Mod+K', keywords: 'hyperlink url', run: async () => {
    const sel = E.selectedText();
    const text = h('input.md-input', { value: /^https?:\/\//.test(sel) ? '' : sel, placeholder: 'Text to display' });
    const url = h('input.md-input', { value: /^https?:\/\//.test(sel) ? sel : '', placeholder: 'https://… or other-file.md or #heading', spellcheck: false });
    const browse = h('button.md-btn', { type: 'button' }, 'File…');
    browse.addEventListener('click', async () => { const p = await MD.pickFile({ title: 'Link to a file', filter: 'all' }); if (p) url.value = await MD.relativeAsset(p, false); });
    const heads = (ML.state.headings || []);
    const headSel = heads.length ? MD.select([['', 'Place in this document…'], ...heads.map((x) => ['#' + x.id, '  '.repeat(x.level - 1) + x.text])], '') : null;
    if (headSel) headSel.addEventListener('change', () => { if (headSel.value) { url.value = headSel.value; if (!text.value) text.value = headSel.selectedOptions[0].textContent.trim(); } });
    const v = await MD.dialog({ title: 'Insert link', width: 520, body: h('div', MD.field('Text', text), h('div.md-form-row', MD.field('Address', url), h('div.md-field-btn', browse)), headSel ? MD.field('Or a heading', headSel) : null), buttons: [{ label: 'Cancel', value: null }, { label: 'Insert', primary: true, value: () => ({ t: text.value, u: url.value.trim() }) }] });
    if (!v || !v.u) return;
    E.insert('[' + (v.t || v.u) + '](' + encodePath(v.u) + ')');
  } });
  C('insert.footnote', { ...ed, label: 'Footnote', icon: 'footnote', key: 'Mod+Alt+F', keywords: 'reference note citation', run: () => {
    const doc = E.get();
    let n = 1; while (doc.includes('[^' + n + ']')) n++;
    const pos = E.view.state.selection.main.to;
    const end = E.view.state.doc.length;
    const tail = (doc.endsWith('\n') ? '' : '\n') + '\n[^' + n + ']: ';
    E.view.dispatch({ changes: [{ from: pos, insert: '[^' + n + ']' }, { from: end, insert: tail + 'Footnote text.' }], selection: { anchor: end + ('[^' + n + ']').length + tail.length, head: end + ('[^' + n + ']').length + tail.length + 'Footnote text.'.length }, scrollIntoView: true });
    E.focus();
  } });
  C('insert.toc', { ...ed, label: 'Table of contents', icon: 'toc', keywords: 'contents toc index', run: () => E.insertBlock('## Contents\n\n[TOC]') });
  C('insert.pagebreak', { ...ed, label: 'Page break', icon: 'page-break', key: 'Mod+Enter', keywords: 'new page', run: () => {
    if (MD.isDeck()) MD.run('slides.new'); else E.insertBlock('<!-- pagebreak -->');
  } });
  /** A section break: the next page starts a new section; start= restarts the page numbering, format= changes its look. */
  C('insert.sectionbreak', { ...ed, label: 'Section break', icon: 'page-break', keywords: 'section break next page numbering restart roman', run: async (a) => {
    if (MD.isDeck()) { MD.toast('Section breaks are for documents'); return; }
    const h = MD.h;
    let start = a && a.start, format = a && a.format;
    if (a && a.ask) {
      const num = h('input.md-input', { type: 'number', min: '1', placeholder: 'continue', style: { width: '90px' } });
      const fmt = h('select.md-input', ...[['', 'Continue (as before)'], ['decimal', '1, 2, 3'], ['roman', 'i, ii, iii'], ['Roman', 'I, II, III'], ['alpha', 'a, b, c'], ['Alpha', 'A, B, C']].map(([v, t]) => h('option', { value: v }, t)));
      const r = await MD.dialog({ title: 'Section break', width: 420, body: h('div', h('p.md-hint', 'The next page starts a new section. The page numbering can restart there and change its look.'),
        h('label.md-field', h('span', 'Start page numbering at'), num), h('label.md-field', h('span', 'Number format'), fmt)),
        buttons: [{ label: 'Cancel', value: null }, { label: 'Insert', primary: true, value: () => ({ n: parseInt(num.value, 10), f: fmt.value }) }] });
      if (!r) return;
      start = r.n > 0 ? r.n : null; format = r.f || null;
    }
    E.insertBlock('<!-- sectionbreak' + (start ? ' start=' + start : '') + (format ? ' format=' + format : '') + ' -->');
  } });
  C('insert.cover', { ...ed, label: 'Cover page', icon: 'cover', keywords: 'title page front', run: () => {
    const fm = E.frontMatter();
    const title = fm.title || 'Untitled document';
    const block = '<!-- sectionbreak:cover start=1 -->\n\n<div class="cover">\n\n<div class="ml-title">\n\n' + S + title + S + '\n\n</div>\n\n<div class="ml-subtitle">\n\n' + (fm.subtitle || 'Subtitle') + '\n\n</div>\n\n**' + (fm.author || MD.app.author || 'Author') + '**  \n' + (fm.date || new Date().toLocaleDateString([], { day: 'numeric', month: 'long', year: 'numeric' })) + '\n\n</div>\n\n<!-- pagebreak -->';
    E.view.dispatch({ selection: { anchor: bodyStart() } });
    E.insertBlock(block);
  } });
  function bodyStart() { const m = /^---\r?\n[\s\S]*?\r?\n(---|\.\.\.)\r?\n?/.exec(E.get()); return m ? m[0].length : 0; }
  C('insert.code', { ...ed, label: 'Code block', icon: 'code-block', key: 'Mod+Alt+C', keywords: 'snippet program fence', run: (a) => E.insertBlock('```' + ((a && a.lang) || 'python') + (MD.runnable.includes((a && a.lang) || 'python') ? ' {cmd=true tabs=run}' : '') + '\n' + S + ((a && a.code) || (a && MD.hello[a.example || a.lang]) || (a && a.lang === 'text' ? 'text' : '# code')) + S + '\n```') });
  C('insert.mathInline', { ...ed, label: 'Inline equation', icon: 'sigma', key: 'Mod+Shift+M', keywords: 'math latex formula', run: () => { const s = E.selectedText(); E.insert('$' + S + (s || 'x^2') + S + '$'); } });
  C('insert.math', { ...ed, label: 'Equation', icon: 'math', keywords: 'math latex formula katex', run: (a) => E.insertBlock('$$\n' + ((a && a.tex) || S + 'E = mc^2' + S) + '\n$$') });
  C('insert.diagram', { ...ed, label: 'Diagram', icon: 'diagram', keywords: 'mermaid flowchart uml graph', run: (a) => { const d = MD.diagrams.find((x) => x.id === ((a && a.id) || 'flowchart')); E.insertBlock('```' + d.lang + ' {tabs=true}\n' + d.code + '\n```'); } });
  C('insert.chart', { ...ed, label: 'Chart', icon: 'chart', keywords: 'graph plot bar line pie chartjs', run: (a) => { const d = MD.charts.find((x) => x.id === ((a && a.id) || 'bar')); E.insertBlock('```' + (d.lang || 'chart') + '\n' + d.code + '\n```'); } });
  C('insert.callout', { ...ed, label: 'Callout', icon: 'callout', keywords: 'alert note tip warning admonition box', run: (a) => { const c = MD.callouts.find((x) => x.id === ((a && a.id) || 'NOTE')); const sel = E.selectedText(); E.insertBlock('> [!' + c.id + ']\n> ' + S + (sel || c.text) + S); } });
  C('insert.details', { ...ed, label: 'Collapsible section', icon: 'chevron-down', keywords: 'details summary spoiler fold', run: () => E.insertBlock('<details>\n<summary>' + S + 'Click to expand' + S + '</summary>\n\nHidden content.\n\n</details>') });
  C('insert.hr', { ...ed, label: 'Horizontal line', icon: 'hr', keywords: 'rule divider separator', run: () => E.insertBlock('---') });
  // Date & time follows the region of the application settings (Settings › Region); without it the browser's own
  C('insert.date', { ...ed, label: 'Date & time…', icon: 'calendar', keywords: 'today now', run: async (a) => {
    let fmts = [];
    try { fmts = ((await MD.api('/api/datetime')) || {}).formats || []; } catch (e) { /* use the browser's */ }
    if (!fmts.length) {
      const d = new Date();
      fmts = [d.toLocaleDateString([], { day: 'numeric', month: 'long', year: 'numeric' }), d.toLocaleDateString(), d.toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' }), d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }), d.toISOString().slice(0, 10)];
    }
    fmts = [...new Set(fmts)];
    if (a && a.quick) { E.insert(fmts[0]); return; }
    MD.menu(a && a.anchor || document.querySelector('[data-cmd="insert.date"]') || { x: innerWidth / 2, y: 120 }, fmts.map((f) => ({ label: f, run: () => E.insert(f) })));
  } });
  C('insert.emoji', { ...ed, label: 'Emoji', icon: 'emoji', keywords: 'smiley icon', run: (a) => {
    const grid = h('div.md-emoji-grid');
    for (const e of MD.emoji) { const b = h('button.md-emoji', { title: ':' + e + ':' }, ':' + e + ':'); b.dataset.code = e; grid.append(b); }
    grid.addEventListener('click', (ev) => { const b = ev.target.closest('.md-emoji'); if (b) { MD.closeMenu(); E.insert(':' + b.dataset.code + ':'); } });
    MD.popup(a && a.anchor || document.querySelector('[data-cmd="insert.emoji"]') || { x: innerWidth / 2, y: 120 }, h('div', h('div.md-menu-header', 'Emoji (rendered from :shortcodes:)'), grid));
    renderEmojiPreview(grid);
  } });
  function renderEmojiPreview(grid) {
    // ask the renderer for the glyphs (comrak's shortcode table)
    MD.api('/api/emoji-preview?names=' + encodeURIComponent(MD.emoji.join(','))).catch(() => null).then((map) => { if (!map) return; grid.querySelectorAll('.md-emoji').forEach((b) => { if (map[b.dataset.code]) b.textContent = map[b.dataset.code]; }); });
  }
  C('insert.symbol', { ...ed, label: 'Symbol', icon: 'omega', keywords: 'character special copyright arrow greek', run: (a) => {
    const grid = h('div.md-symbol-grid');
    for (const s of MD.symbols) grid.append(h('button.md-symbol', { title: 'U+' + s.codePointAt(0).toString(16).toUpperCase().padStart(4, '0') }, s));
    grid.addEventListener('click', (ev) => { const b = ev.target.closest('.md-symbol'); if (b) { MD.closeMenu(); E.insert(b.textContent); } });
    MD.popup(a && a.anchor || document.querySelector('[data-cmd="insert.symbol"]') || { x: innerWidth / 2, y: 120 }, h('div', h('div.md-menu-header', 'Symbols'), grid));
  } });
  C('insert.molecule', { ...ed, label: '3D molecule', icon: 'ch-3d', keywords: 'chemistry protein pdb smiles', run: (a) => E.insertBlock('```molstar {pdb=' + ((a && a.pdb) || '1CRN') + ' height=360 title="' + ((a && a.pdb) ? 'Protein ' + a.pdb : 'Crambin') + '" spin=true}\n```') });
  C('insert.smiles', { ...ed, label: 'Chemical structure', icon: 'ch-benzene', keywords: 'chemistry smiles', run: () => E.insertBlock('```smiles\nCC(=O)OC1=CC=CC=C1C(=O)O aspirin\nCN1C=NC2=C1C(=O)N(C(=O)N2C)C caffeine\n```') });
  // Include file: the file is copied into the files folder of the document and shown as a symbol with its name
  // (above, left, right or under it): a link `[name](files/x.pdf "file:under")`
  C('insert.import', { ...ed, label: 'Include file…', icon: 'file-text', keywords: 'attach embed document spreadsheet presentation pdf symbol link', run: async () => {
    const p = await MD.pickFile({ title: 'Include a file', filter: 'all' });
    if (!p) return;
    const name = MD.basename(p);
    const place = MD.select([['under', 'Under the symbol'], ['above', 'Above the symbol'], ['left', 'Left of the symbol'], ['right', 'Right of the symbol']], MD.pref('includePlace') || 'under');
    const label = h('input.md-input', { value: name, spellcheck: false });
    const v = await MD.dialog({ title: 'Include file', width: 460, body: h('div', h('p.md-hint', name), MD.field('Name shown with the symbol', label), MD.field('Place of the name', place)), buttons: [{ label: 'Cancel', value: null }, { label: 'Include', primary: true, value: () => ({ name: label.value.trim() || name, place: place.value }) }] });
    if (!v) return;
    MD.setPref('includePlace', v.place);
    const rel = await MD.relativeAsset(p, true, 'file');
    E.insertBlock('[' + v.name.replace(/[\[\]]/g, '') + '](' + encodePath(rel) + ' "file:' + v.place + '")');
  } });
  C('insert.importContent', { ...ed, label: 'Content of a file (@import)…', icon: 'file-doc', keywords: 'import include text markdown csv code', run: async () => {
    const p = await MD.pickFile({ title: 'Include the content of a file', filter: 'all' });
    if (!p) return;
    E.insertBlock('@import "' + await MD.relativeAsset(p, false) + '"');
  } });
  C('insert.properties', { ...ed, label: 'Properties (front matter)…', icon: 'front-matter', keywords: 'title author metadata yaml', run: () => MD.editProperties() });

  // ================================================================== design
  C('design.theme', { ...ed, label: 'Theme', icon: 'theme', keywords: 'style look colors fonts', run: (a) => {
    const id = a && a.id;
    if (!id) return;
    E.setFrontMatter({ theme: id === 'office' && !MD.isDeck() && !E.frontMatter().theme ? 'office' : id });
    MD.toast('Theme: ' + (MD.themes.find((x) => x.id === id) || {}).name);
  }, checked: (a) => a && MD.currentTheme() === a.id });
  C('design.themes', { ...ed, label: 'Themes', icon: 'theme', keywords: 'theme look fonts colors', run: () => {} });
  C('design.colors', { ...ed, label: 'Colors', icon: 'palette', keywords: 'color scheme palette accent', run: (a) => {
    const id = a && a.id;
    if (!id) return;
    E.setFrontMatter({ colors: id === 'theme' ? null : id });
    MD.toast('Colors: ' + (id === 'theme' ? 'the theme\'s' : (MD.colorSchemes.find((x) => x.id === id) || {}).name));
  }, checked: (a) => a && (E.frontMatter().colors || 'theme') === a.id });
  C('design.styles', { ...ed, label: 'Style set', icon: 'heading', keywords: 'title heading look style set', run: (a) => {
    const id = a && a.id;
    if (!id) return;
    E.setFrontMatter({ styles: id === 'default' ? null : id });
  }, checked: (a) => a && (E.frontMatter().styles || 'default') === a.id });
  // ------------------------------------------------------------------ page setup
  /** Paper sizes of the Size list (millimetres, portrait); `ledger` is an older name of tabloid. */
  MD.PAPERS = {
    a3: { mm: [297, 420], label: 'A3 (297 × 420 mm)' },
    tabloid: { mm: [279.4, 431.8], label: 'Tabloid/Ledger (11.0 × 17.0 in)' },
    legal: { mm: [215.9, 355.6], label: 'Legal (8.5 × 14.0 in)' },
    a4: { mm: [210, 297], label: 'A4 (210 × 297 mm)' },
    letter: { mm: [215.9, 279.4], label: 'Letter (8.5 × 11.0 in)' },
    a5: { mm: [148, 210], label: 'A5 (148 × 210 mm)' },
  };
  MD.MARGINS = {
    narrow: { mm: 12.7, label: 'Narrow (12.7 mm / 0.5 in)' },
    normal: { mm: 25.4, label: 'Normal (25.4 mm / 1.0 in)' },
    wide: { mm: 38.1, label: 'Wide (38.1 mm / 1.5 in)' },
  };
  MD.paperOf = (v) => { v = String(v || 'a4').toLowerCase(); if (v === 'ledger') v = 'tabloid'; return MD.PAPERS[v] ? v : 'a4'; };
  MD.marginOf = (v) => (MD.MARGINS[String(v || 'normal').toLowerCase()] ? String(v || 'normal').toLowerCase() : 'normal');

  // the document's fonts: mainfont, monofont, fontsize and monofontsize in the front matter
  const docFont = (key, label) => (a) => {
    if (!(a && a.value !== undefined)) { MD.selectTab('design'); setTimeout(() => document.querySelector('[data-fontbox="' + { mainfont: 'docMain', monofont: 'docMono', fontsize: 'docSize', monofontsize: 'docMonoSize' }[key] + '"]')?.focus(), 50); return; }
    let v = String(a.value || '').trim();
    const isSize = key === 'fontsize' || key === 'monofontsize';
    if (isSize && /^\d+(\.\d+)?$/.test(v)) v += 'pt';
    if (isSize && v && !/^\d+(\.\d+)?(pt|px)$/.test(v)) { MD.toast('Font size: a number such as 12 or 12pt'); return; }
    if (key === 'mainfont' && v) MD.rememberFont(v);
    E.setFrontMatter({ [key]: v || null });
    MD.toast(label + ': ' + (v || 'from the theme'));
  };
  C('design.mainfont', { ...ed, label: 'Body font', icon: 'font', keywords: 'mainfont body font typeface whole document', run: docFont('mainfont', 'Document font') });
  C('design.monofont', { ...ed, label: 'Code font', icon: 'code', keywords: 'monofont monospace code font fixed width', run: docFont('monofont', 'Code font') });
  C('design.fontsize', { ...ed, label: 'Body font size', icon: 'font-size', keywords: 'fontsize text size points', run: docFont('fontsize', 'Body size') });
  C('design.monosize', { ...ed, label: 'Code font size', icon: 'font-size', keywords: 'monofontsize code size points', run: docFont('monofontsize', 'Code size') });
  C('design.paper', { ...ed, label: 'Paper size', icon: 'page-size', keywords: 'a4 letter page size print', run: (a) => E.setFrontMatter({ paper: a && a.id && a.id !== 'a4' ? a.id : null }) });
  // the six named parts of a document (the ids are those of `<!-- section:id -->`)
  MD.SECTIONS = [['cover', 'Cover'], ['toc', 'Table of Content'], ['body', 'Main Body'], ['appendix', 'Appendix'], ['bibliography', 'Bibliography'], ['index', 'Index']];
  const PAGE_RE = /^<!--\s*page\s+([^>]*?)\s*-->$/i;
  const parsePage = (t) => { const m = PAGE_RE.exec(t.trim()); const o = {}; if (m) for (const w of m[1].split(/\s+/)) { const [k, v] = w.split('='); if (k && v) o[k.toLowerCase()] = v.replace(/^["']|["']$/g, ''); } return o; };
  /** The line of the marker that stands on the page of the cursor (the block with the cursor, or the page marker above it), or null. */
  function pageMarker() {
    const st = E.view.state, doc = st.doc;
    let ln = doc.lineAt(st.selection.main.head);
    while (ln.number > 1 && doc.line(ln.number - 1).text.trim() !== '') ln = doc.line(ln.number - 1);
    if (PAGE_RE.test(ln.text.trim())) return { line: ln, start: ln, set: parsePage(ln.text) };
    let k = ln.number - 1;
    while (k >= 1 && doc.line(k).text.trim() === '') k--;
    if (k >= 1 && PAGE_RE.test(doc.line(k).text.trim())) return { line: doc.line(k), start: ln, set: parsePage(doc.line(k).text) };
    return { line: null, start: ln, set: {} };
  }
  /** What the page with the cursor says about itself: { color, orientation }. */
  E.pageSetup = () => { try { const m = pageMarker(); return { color: m.set.color || '', orientation: m.set.orientation || '' }; } catch (e) { return {}; } };
  /** Sets (or, with null, removes) the colour or the orientation of the page with the cursor. */
  function setPage(patch) {
    const m = pageMarker();
    const set = { ...m.set, ...patch };
    const parts = ['color', 'orientation'].filter((k) => set[k]).map((k) => k + '=' + set[k]);
    const text = parts.length ? '<!-- page ' + parts.join(' ') + ' -->' : null;
    if (m.line) {
      if (text) E.view.dispatch({ changes: { from: m.line.from, to: m.line.to, insert: text } });
      else E.view.dispatch({ changes: { from: m.line.from, to: Math.min(E.view.state.doc.length, m.line.to + 1) } });
    } else if (text) E.view.dispatch({ changes: { from: m.start.from, insert: text + '\n\n' } });
  }
  C('design.orientation', { ...ed, label: 'Orientation', icon: 'orientation', keywords: 'portrait landscape print page section', run: (a) => {
    const v = a && a.id === 'landscape' ? 'landscape' : 'portrait';
    const scope = (a && a.scope) || 'document';
    if (scope === 'document') E.setFrontMatter({ orientation: v === 'landscape' ? 'landscape' : null });
    else if (scope === 'page') setPage({ orientation: v });
    else E.setFrontMatter({ [scope + '-orientation']: v });
  } });
  C('design.margins', { ...ed, label: 'Margins', icon: 'margins', keywords: 'print page', run: (a) => E.setFrontMatter({ margins: a && a.id !== 'normal' ? a.id : null }) });
  C('design.pageColorSetup', { ...ed, label: 'Page color (document / section)', icon: 'shading', keywords: 'page color background document section', run: (a) => MD.pageColorDialog(a && a.tab) });
  C('design.orientationSetup', { ...ed, label: 'Orientation (document / section)', icon: 'orientation', keywords: 'orientation portrait landscape document section', run: (a) => MD.orientationDialog(a && a.tab) });
  C('design.headerFooter', { ...ed, label: 'Header & Footer', icon: 'header-footer', keywords: 'header footer page number title author date field section', run: (a) => MD.headerFooterDialog(a && a.tab) });
  C('design.pageColor', { ...ed, label: 'Page color', icon: 'shading', keywords: 'page background colour color fill', run: (a) => {
    const c = a && a.color;
    const scope = (a && a.scope) || 'document';
    if (c === undefined) { if (a && a.scope && MD.pageColorPicker) MD.pageColorPicker(scope); return; }
    if (c && c !== 'none') MD.setPref('pageColor', c);
    const v = !c || c === 'none' ? null : c;
    if (scope === 'document') E.setFrontMatter({ pagecolor: v });
    else if (scope === 'page') setPage({ color: v });
    else E.setFrontMatter({ [scope + '-pagecolor']: v });
  } });
  // Pages: a ready-made page with a heading and a place for the text; each starts on a new page
  C('design.pages', { ...ed, label: 'Pages', icon: 'cover', keywords: 'cover copyright contents main body appendix bibliography index', run: () => {} });
  C('design.page', { ...ed, label: 'Insert page', icon: 'cover', keywords: 'cover copyright contents main body appendix bibliography index', run: (a) => {
    const id = a && a.id;
    if (id === 'cover') { MD.run('insert.cover'); return; }
    const sec = { toc: '<!-- section: ToC start=1 -->', body: '<!-- section:body start=1 -->', appendix: '<!-- section:appendix -->', bibliography: '<!-- section:bibliography -->', index: '<!-- section:index -->' };
    const text = {
      toc: 'Table of Contents\n\n[TOC]\n',
      body: '# ' + S + 'Introduction' + S + '\n\nStart of the main text.\n\n',
      appendix: '# ' + S + 'Appendix' + S + '\n\n## Appendix A\n\nSupporting material.\n',
      bibliography: '# Bibliography\n\n[BIBLIOGRAPHY]\n',
      index: '# Index\n\n_Index entries go here._\n',
    };
    const atEnd = id === 'appendix' || id === 'bibliography' || id === 'index';
    if (!sec[id]) return;
    // two page breaks in a row are two page breaks: no second break when the text before already ends with one
    const before = atEnd ? E.get() : E.get().slice(0, E.view.state.selection.main.from);
    const ends = (() => {
      const lines = before.split('\n').map((l) => l.trim()).filter((l) => l && !/^<!--\s*section(\s*-?\s*break)?\s*:?[^>]*-->$/i.test(l));
      return /^<!--\s*(pagebreak|page-break|page break|newpage)\s*-->$/i.test(lines[lines.length - 1] || '');
    })();
    const p = [sec[id] + '\n\n' + (ends ? '' : '<!-- pagebreak -->\n\n') + text[id], atEnd];
    // appendix, bibliography and index go at the end of the document, the others where the cursor is
    if (p[1]) { E.view.dispatch({ selection: { anchor: E.view.state.doc.length } }); E.insert('\n\n' + p[0].replace(/\n+$/, '\n')); }
    else E.insertBlock(p[0].replace(/\n+$/, ''));
  } });
  C('design.watermark', { ...ed, label: 'Watermark…', icon: 'watermark', keywords: 'draft confidential', run: async (a) => {
    let v = a && a.text;
    if (v === undefined) v = await MD.prompt('Watermark', 'Text shown diagonally behind every page (empty = none)', E.frontMatter().watermark || 'DRAFT');
    if (v === null) return;
    E.setFrontMatter({ watermark: v.trim() || null });
  } });
  C('design.numbered', { ...ed, label: 'Numbered headings', icon: 'list-number', keywords: 'section numbers 1.1', run: () => { const on = !isOn(E.frontMatter().numbered); E.setFrontMatter({ numbered: on ? 'true' : null }); }, checked: () => isOn(E.frontMatter().numbered) });
  C('design.justify', { ...ed, label: 'Justify text', icon: 'pilcrow', keywords: 'align', run: () => { const on = !isOn(E.frontMatter().justify); E.setFrontMatter({ justify: on ? 'true' : null }); }, checked: () => isOn(E.frontMatter().justify) });
  function isOn(v) { return v === true || v === 'true' || v === 'yes'; }

  // ================================================================== slides
  C('slides.new', { ...ed, label: 'New slide', icon: 'slide-new', key: 'Mod+M', keywords: 'add page', run: (a) => { E.newSlide(a && a.layout || 'blank'); fillAuthor(); } });
  C('slides.saveType', { ...ed, label: 'Save slide as slide type…', icon: 'slide-new', keywords: 'slide layout template my types', run: (a) => MD.slideTypes.saveCurrent(a && a.group) });
  function fillAuthor() {
    const doc = E.get();
    if (doc.includes('{{author}}') || doc.includes('{{date}}')) {
      const v = E.view.state;
      const changes = [];
      const re = /\{\{(author|date)\}\}/g;
      let m;
      while ((m = re.exec(doc))) changes.push({ from: m.index, to: m.index + m[0].length, insert: m[1] === 'author' ? (MD.app.author || 'Your name') : new Date().toLocaleDateString([], { day: 'numeric', month: 'long', year: 'numeric' }) });
      E.view.dispatch({ changes, selection: v.selection.map(v.changes(changes)) });
    }
  }
  C('slides.layout', { ...ed, label: 'Layout', icon: 'slide-layout', keywords: 'slide design', run: (a) => { if (a && a.layout !== undefined) { const L = MD.slideLayouts[a.layout]; if (L) E.setSlideLayout(L.cls, L.attrs); else E.setSlideClass(a.layout); } },
    checked: (a) => { if (!a || !MD.isDeck()) return false; const L = MD.slideLayouts[a.layout]; return !!L && MD.currentSlideClass() === L.cls; } });
  C('slides.duplicate', { ...ed, label: 'Duplicate slide', icon: 'copy', run: () => E.duplicateSlide() });
  C('slides.delete', { ...ed, label: 'Delete slide', icon: 'trash', run: () => E.deleteSlide() });
  C('slides.up', { ...ed, label: 'Move slide up', icon: 'chevron-up', key: 'Mod+Alt+Up', run: () => E.moveSlide(-1) });
  C('slides.down', { ...ed, label: 'Move slide down', icon: 'chevron-down', key: 'Mod+Alt+Down', run: () => E.moveSlide(1) });
  C('slides.notes', { ...ed, label: 'Speaker notes', icon: 'notes', keywords: 'presenter notes', run: () => E.addNotes() });
  C('slides.background', { ...ed, label: 'Background color…', icon: 'background', run: async (a) => {
    const colors = ['', '#ffffff', '#f8fafc', '#fef3c7', '#dcfce7', '#dbeafe', '#ede9fe', '#fce7f3', '#111827', '#0b1220', '#1e3a8a', '#065f46', '#7c2d12', '#581c87'];
    const grid = h('div.md-swatches');
    for (const c of colors) { const b = h('button.md-swatch', { title: c || 'Theme default', style: { background: c || 'linear-gradient(135deg,#fff 45%,#e11d48 47%,#e11d48 53%,#fff 55%)' } }); b.dataset.c = c; grid.append(b); }
    grid.addEventListener('click', (e) => { const b = e.target.closest('.md-swatch'); if (b) { MD.closeMenu(); E.setSlideAttr('data-background-color', b.dataset.c); } });
    MD.popup((a && a.anchor) || document.querySelector('[data-cmd="slides.background"]') || { x: innerWidth / 2, y: 120 }, h('div', h('div.md-menu-header', 'Slide background'), grid));
  } });
  C('slides.present', { only: 'deck', label: 'From beginning', icon: 'present', key: 'F5', keywords: 'slideshow presentation fullscreen play', run: () => MD.present(1) });
  /** The slide to start from: the one last clicked or put the cursor in. */
  MD.currentSlideNumber = () => (MD.lastSlide && MD.lastSlide <= E.slideCount() ? MD.lastSlide : E.currentSlide());
  C('slides.presentCurrent', { label: 'From current slide', icon: 'present-current', key: 'Shift+F5', keywords: 'slideshow presentation', run: () => MD.present(MD.currentSlideNumber()) });
  C('slides.fromHeadings', { ...ed, label: 'Convert to slides', icon: 'slides-grid', keywords: 'outline headings deck powerpoint', run: async () => {
    if (MD.isDeck()) { MD.toast('This document already has slides'); return; }
    const ok = await MD.confirm('Convert to slides', 'Start a new slide at every level-2 heading (##) and switch to a slide theme? You can undo this.', 'Convert');
    if (!ok) return;
    const doc = E.view.state.doc;
    const changes = [];
    let inFence = false;
    let first = true;
    for (let i = 1; i <= doc.lines; i++) {
      const l = doc.line(i);
      if (/^\s*(```|~~~)/.test(l.text)) inFence = !inFence;
      if (inFence) continue;
      if (/^##\s/.test(l.text) || (/^#\s/.test(l.text) && !first)) {
        if (first && !/^#\s/.test(l.text)) { /* content before the first ## is slide 1 */ }
        changes.push({ from: l.from, insert: '<!-- slide -->\n\n' });
      }
      if (/^#{1,2}\s/.test(l.text)) first = false;
    }
    if (!changes.length) { MD.toast('No ## headings to split at'); return; }
    E.view.dispatch({ changes, userEvent: 'input' });
    const th = MD.themes.find((x) => x.id === MD.currentTheme());
    if (!th || th.kind !== 'deck') E.setFrontMatter({ theme: 'paper' });
    MD.toast('Converted into ' + (changes.length + 1) + ' slides');
  } });

  // ================================================================== review
  C('review.spelling', { label: 'Check spelling as you type', icon: 'spell', key: 'F7', keywords: 'spellcheck proofing', run: () => MD.setPref('spellcheck', !MD.pref('spellcheck')), checked: () => !!MD.pref('spellcheck') });
  C('review.wordcount', { label: 'Word count', icon: 'wordcount', key: 'Mod+Shift+G', keywords: 'statistics characters reading time', run: () => MD.wordCountDialog() });
  C('review.accessibility', { label: 'Check accessibility', icon: 'accessibility', keywords: 'a11y alt text headings', run: () => MD.accessibilityDialog() });
  C('review.outline', { label: 'Outline', icon: 'outline', keywords: 'headings structure navigation', run: () => MD.setNav(true, 'outline') });

  // ================================================================== view
  C('view.write', { label: 'Write', icon: 'view-write', keywords: 'editor only', run: () => MD.setView('write'), checked: () => MD.view() === 'write' });
  C('view.split', { label: 'Split', icon: 'view-split', keywords: 'editor preview side by side', run: () => MD.setView('split'), checked: () => MD.view() === 'split' });
  C('view.page', { only: 'doc', label: 'Page view', icon: 'view-page', keywords: 'pages printed print layout under each other', run: () => MD.setView('page'), checked: () => MD.view() === 'page' });
  C('view.booklet', { only: 'doc', label: 'Booklet view', icon: 'view-booklet', keywords: 'two pages book spread', run: () => MD.setView('booklet'), checked: () => MD.view() === 'booklet' });
  C('view.slides', { only: 'deck', label: 'Slides view', icon: 'view-slides', keywords: 'presentation slides only', run: () => MD.setView('slides'), checked: () => MD.view() === 'slides' });
  C('view.notes', { only: 'deck', label: 'Slides and notes view', icon: 'view-notes', keywords: 'presentation speaker notes', run: () => MD.setView('notes'), checked: () => MD.view() === 'notes' });
  // Comments (a pane) and the three ways to work in a document: Editing, Reviewing (the text is locked, comments can be added), Viewing (read only)
  C('view.comments', { label: 'Show / hide comments', icon: 'comment', keywords: 'comments review notes pane', run: () => MD.setPane(MD.pane() === 'comments' ? null : 'comments'), checked: () => MD.pane() === 'comments' });
  MD.mode = 'editing';
  MD.MODES = [['editing', 'Editing', 'pencil', 'Edit the document'], ['reviewing', 'Reviewing', 'spell', 'The text is locked, comments can be added'], ['viewing', 'Viewing', 'eye', 'Read only']];
  MD.setMode = (m) => {
    if (!MD.MODES.some((x) => x[0] === m)) return;
    MD.mode = m;
    E.setReadOnly(m !== 'editing');
    if (m === 'viewing' && ['write', 'split'].includes(MD.view())) MD.setView('read');
    if (m === 'reviewing' && MD.pane() !== 'comments') MD.setPane('comments');
    MD.syncModeButton && MD.syncModeButton();
    MD.refreshRibbon && MD.refreshRibbon();
  };
  for (const [id, label, icon, tip] of MD.MODES) C('mode.' + id, { label, icon, keywords: 'editing reviewing viewing mode read only', run: () => MD.setMode(id), checked: () => MD.mode === id, tip });
  C('view.read', { label: 'Read', icon: 'view-read', keywords: 'preview only reading mode', run: () => MD.setView('read'), checked: () => MD.view() === 'read' });
  C('view.nav', { label: 'Navigation pane', icon: 'nav-pane', key: 'Mod+\\', keywords: 'outline sidebar headings slides thumbnails', run: () => MD.setNav(!MD.navOpen()), checked: () => MD.navOpen() });
  C('view.lineNumbers', { label: 'Line numbers', icon: 'line-numbers', run: () => MD.setPref('lineNumbers', !MD.pref('lineNumbers')), checked: () => !!MD.pref('lineNumbers') });
  C('view.wrap', { label: 'Word wrap', icon: 'wrap', key: 'Alt+Z', run: () => MD.setPref('wrap', !MD.pref('wrap')), checked: () => !!MD.pref('wrap') });
  C('view.sync', { label: 'Scroll with the cursor', icon: 'sync', keywords: 'sync follow', run: () => MD.setPref('sync', !MD.pref('sync')), checked: () => !!MD.pref('sync') });
  C('view.zoomIn', { label: 'Zoom in', icon: 'zoom-in', run: () => ML.setZoom(ML.state.zoom + 0.1) });
  C('view.zoomOut', { label: 'Zoom out', icon: 'zoom-out', run: () => ML.setZoom(ML.state.zoom - 0.1) });
  C('view.zoomReset', { label: '100%', icon: 'zoom-100', key: 'Mod+0', run: () => ML.setZoom(1) });
  C('view.pageWidth', { label: 'Page width', icon: 'page-width', keywords: 'fit zoom', run: () => MD.zoomToWidth() });
  MD.setAppearance = (v) => { if (MD.isNative()) MD.native('app-appearance', { value: v }); else MD.setPref('appearance', v); };
  C('view.light', { label: 'Light', icon: 'sun', keywords: 'theme appearance', run: () => MD.setAppearance('light'), checked: () => MD.pref('appearance') === 'light' });
  C('view.dark', { label: 'Dark', icon: 'moon', keywords: 'theme appearance night', run: () => MD.setAppearance('dark'), checked: () => MD.pref('appearance') === 'dark' });
  C('view.system', { label: 'Use system setting', icon: 'contrast', keywords: 'theme appearance auto', run: () => MD.setAppearance('system'), checked: () => !MD.pref('appearance') || MD.pref('appearance') === 'system' });
  C('view.darkPage', { label: 'Dark page', icon: 'moon', keywords: 'night mode preview page dark', run: () => MD.setPref('darkPage', !MD.pref('darkPage')), checked: () => !!MD.pref('darkPage') });
  C('view.ribbon', { label: 'Collapse the ribbon', icon: 'chevron-up', key: 'Mod+F1', run: () => MD.setPref('ribbonCollapsed', !MD.pref('ribbonCollapsed')), checked: () => !!MD.pref('ribbonCollapsed') });
  C('view.focus', { label: 'Focus', icon: 'focus', key: 'F11', keywords: 'distraction free zen fullscreen', run: () => MD.toggleFocus(), checked: () => document.body.classList.contains('md-focus') });
  C('view.refresh', { label: 'Refresh preview', icon: 'refresh', key: 'Mod+R', keywords: 'rerender reload diagrams', run: () => document.getElementById('ml-btn-refresh').click() });
  C('view.mathEngine', { label: 'Math: KaTeX / MathJax', icon: 'math-engine', keywords: 'latex katex mathjax', run: () => ML.toggleMathEngine && ML.toggleMathEngine() });
  C('view.runCode', { label: 'Run code chunks', icon: 'run', keywords: 'python execute script', run: () => { ML.post('/api/allow-scripts'); MD.toast('Code chunks run in this session (File › Options to always allow)'); } });

  // ================================================================== help
  C('help.search', { label: 'Search commands', icon: 'search', key: 'Alt+Q', keywords: 'tell me palette', run: () => { const s = document.getElementById('md-search'); s.focus(); s.select(); } });
  C('help.palette', { label: 'Command palette', icon: 'command', key: 'Mod+Shift+P', run: () => MD.run('help.search') });
  C('help.shortcuts', { label: 'Keyboard shortcuts', icon: 'keyboard', key: 'Mod+/', run: () => MD.shortcutsDialog() });
  C('help.about', { label: 'About Glyphra', icon: 'logo', run: () => MD.openBackstage('about') });
  C('help.markdown', { label: 'Markdown guide', icon: 'help', keywords: 'syntax help manual tour', run: () => MD.uiNew('welcome') });

  // ================================================================== keyboard
  function keyOf(e) {
    const mod = MD.isMac ? e.metaKey : e.ctrlKey;
    let k = e.key;
    if (/^Digit\d$/.test(e.code)) k = e.code.slice(5);
    else if (e.code === 'Equal') k = '=';
    else if (e.code === 'Minus') k = '-';
    else if (e.code === 'Period') k = '.';
    else if (e.code === 'Comma') k = ',';
    else if (e.code === 'Backslash') k = '\\';
    else if (e.code === 'BracketLeft') k = '[';
    else if (e.code === 'BracketRight') k = ']';
    else if (e.code === 'Slash') k = '/';
    else if (e.code === 'Space') k = 'Space';
    else if (e.code && /^Key[A-Z]$/.test(e.code)) k = e.code.slice(3);
    else if (k === 'ArrowUp') k = 'Up'; else if (k === 'ArrowDown') k = 'Down';
    else if (k.length === 1) k = k.toUpperCase();
    return (mod ? 'Mod+' : '') + (e.altKey ? 'Alt+' : '') + (e.shiftKey ? 'Shift+' : '') + k;
  }
  const byKey = new Map();
  MD.indexKeys = () => { byKey.clear(); for (const c of commands.values()) if (c.key) byKey.set(c.key.replace(/\+([a-z])$/, (m, x) => '+' + x.toUpperCase()), c.id); };
  MD.indexKeys();
  document.addEventListener('keydown', (e) => {
    if (e.defaultPrevented || e.isComposing) return;
    if (MD.dialogOpen() || (MD.presenting && MD.presenting())) return;
    const k = keyOf(e);
    if (k === 'Escape') { if (MD.backstageOpen && MD.backstageOpen()) { e.preventDefault(); MD.closeBackstage(); } else if (document.body.classList.contains('md-focus')) MD.toggleFocus(); return; }
    const id = byKey.get(k);
    if (!id) return;
    const c = commands.get(id);
    // plain typing keys never trigger commands; Mod/Alt/F-keys do
    if (!/Mod\+|Alt\+|^F\d|Shift\+F\d/.test(k)) return;
    if (MD.backstageOpen && MD.backstageOpen() && c.editing) return;
    // inside an input field, leave clipboard/undo/select keys alone
    const tag = (document.activeElement && document.activeElement.tagName) || '';
    if (/INPUT|TEXTAREA|SELECT/.test(tag) && /^Mod\+[ACVXZY]$/.test(k)) return;
    e.preventDefault(); e.stopPropagation();
    MD.run(id);
  }, true);
  MD.keyOf = keyOf;
})();
