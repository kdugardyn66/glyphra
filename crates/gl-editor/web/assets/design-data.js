/* Design ribbon data (0.3.3): the document themes (font + six colours), the colour schemes and the style sets.
 * The same values are in themes.css (generated together); change both when you change one. */
(() => {
  const MD = window.MD;
  const NEW = [
 {
  "id": "office",
  "name": "Office",
  "kind": "document",
  "dk2": "#15283F",
  "colors": [
   "#2E5F7F",
   "#DA7842",
   "#346A2E",
   "#489CD0",
   "#94358F",
   "#66A542"
  ],
  "font": "Source Sans 3",
  "head": "\"Source Sans 3\",\"Segoe UI\",sans-serif",
  "body": "\"Source Sans 3\",\"Segoe UI\",sans-serif"
 },
 {
  "id": "office2013",
  "name": "Office 2013 - 2022 Theme",
  "kind": "document",
  "dk2": "#475468",
  "colors": [
   "#4F71BE",
   "#DF8344",
   "#A5A5A5",
   "#F6C343",
   "#6A9AD0",
   "#7EAC55"
  ],
  "font": "Calibri",
  "head": "\"Calibri\",\"Source Sans 3\",\"Segoe UI\",sans-serif",
  "body": "\"Calibri\",\"Source Sans 3\",\"Segoe UI\",sans-serif"
 },
 {
  "id": "atlas",
  "name": "Atlas",
  "kind": "document",
  "dk2": "#454545",
  "colors": [
   "#E43A24",
   "#EC7F36",
   "#B2BF56",
   "#71C2A1",
   "#5593C0",
   "#AA65CE"
  ],
  "font": "Rockwell",
  "head": "\"Rockwell\",\"Roboto Slab\",\"Source Serif 4\",serif",
  "body": "\"Rockwell\",\"Roboto Slab\",\"Source Serif 4\",serif"
 },
 {
  "id": "badge",
  "name": "Badge",
  "kind": "document",
  "dk2": "#281B04",
  "colors": [
   "#EEB648",
   "#666A5B",
   "#65B0B4",
   "#92A982",
   "#C6746C",
   "#7D6375"
  ],
  "font": "Impact",
  "head": "\"Impact\",\"Haettenschweiler\",\"Arial Narrow Bold\",sans-serif",
  "body": "\"Gill Sans MT\",\"Gill Sans\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "berlin",
  "name": "Berlin",
  "kind": "document",
  "dk2": "#913D1D",
  "colors": [
   "#E3983B",
   "#BFB675",
   "#67AD78",
   "#6DA4BD",
   "#C681F2",
   "#EA8565"
  ],
  "font": "Trebuchet MS",
  "head": "\"Trebuchet MS\",\"Source Sans 3\",sans-serif",
  "body": "\"Trebuchet MS\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "celestial",
  "name": "Celestial",
  "kind": "document",
  "dk2": "#1B2768",
  "colors": [
   "#9F46BB",
   "#537ACB",
   "#65B099",
   "#99B95C",
   "#D4A048",
   "#D25C4E"
  ],
  "font": "Calibri",
  "head": "\"Calibri\",\"Source Sans 3\",\"Segoe UI\",sans-serif",
  "body": "\"Calibri\",\"Source Sans 3\",\"Segoe UI\",sans-serif"
 },
 {
  "id": "crop",
  "name": "Crop",
  "kind": "document",
  "dk2": "#191B0F",
  "colors": [
   "#8C8D87",
   "#E0C276",
   "#877C64",
   "#93AA91",
   "#80A1B9",
   "#D58895"
  ],
  "font": "Franklin Gothic Book",
  "head": "\"Franklin Gothic Book\",\"Libre Franklin\",\"Source Sans 3\",sans-serif",
  "body": "\"Franklin Gothic Book\",\"Libre Franklin\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "depth",
  "name": "Depth",
  "kind": "document",
  "dk2": "#4B5E52",
  "colors": [
   "#61ACBB",
   "#AAE7D6",
   "#ABCE5E",
   "#6B8E48",
   "#F1DF5C",
   "#F1B445"
  ],
  "font": "Tw Cen MT",
  "head": "\"Tw Cen MT\",\"Source Sans 3\",sans-serif",
  "body": "\"Tw Cen MT\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "droplet",
  "name": "Droplet",
  "kind": "document",
  "dk2": "#3B506F",
  "colors": [
   "#54A1E8",
   "#70C8AE",
   "#93C065",
   "#D09F51",
   "#C16C40",
   "#9A61CB"
  ],
  "font": "Tw Cen MT",
  "head": "\"Tw Cen MT\",\"Source Sans 3\",sans-serif",
  "body": "\"Tw Cen MT\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "facet",
  "name": "Facet",
  "kind": "document",
  "dk2": "#2F3C42",
  "colors": [
   "#9BC146",
   "#679E39",
   "#DFBB46",
   "#D76E32",
   "#B53D28",
   "#8F875B"
  ],
  "font": "Trebuchet MS",
  "head": "\"Trebuchet MS\",\"Source Sans 3\",sans-serif",
  "body": "\"Trebuchet MS\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "feathered",
  "name": "Feathered",
  "kind": "document",
  "dk2": "#121316",
  "colors": [
   "#616371",
   "#83A7A4",
   "#B1AD92",
   "#A68283",
   "#D9C293",
   "#95A188"
  ],
  "font": "Century Gothic",
  "head": "\"Century Gothic\",\"Source Sans 3\",sans-serif",
  "body": "\"Century Gothic\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "gallery",
  "name": "Gallery",
  "kind": "document",
  "dk2": "#454545",
  "colors": [
   "#A82F45",
   "#CD538C",
   "#B276E9",
   "#7560AA",
   "#5D6EA2",
   "#71919F"
  ],
  "font": "Gill Sans MT",
  "head": "\"Gill Sans MT\",\"Gill Sans\",\"Source Sans 3\",sans-serif",
  "body": "\"Gill Sans MT\",\"Gill Sans\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "headlines",
  "name": "Headlines",
  "kind": "document",
  "dk2": "#1D1A1D",
  "colors": [
   "#5C9CB4",
   "#D68F5F",
   "#D6B85F",
   "#629F98",
   "#7D5D80",
   "#615239"
  ],
  "font": "Tw Cen MT",
  "head": "\"Tw Cen MT\",\"Source Sans 3\",sans-serif",
  "body": "\"Tw Cen MT\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "integral",
  "name": "Integral",
  "kind": "document",
  "dk2": "#3D5A72",
  "colors": [
   "#52ABDF",
   "#4381C1",
   "#64CBD5",
   "#66B899",
   "#528758",
   "#71A29F"
  ],
  "font": "Tw Cen MT",
  "head": "\"Tw Cen MT\",\"Source Sans 3\",sans-serif",
  "body": "\"Tw Cen MT\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "ion",
  "name": "Ion",
  "kind": "document",
  "dk2": "#2C5054",
  "colors": [
   "#A2291F",
   "#DA6C2F",
   "#DFB94A",
   "#79AB92",
   "#5F8398",
   "#956198"
  ],
  "font": "Century Gothic",
  "head": "\"Century Gothic\",\"Source Sans 3\",sans-serif",
  "body": "\"Century Gothic\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "ionboardroom",
  "name": "Ion Boardroom",
  "kind": "document",
  "dk2": "#393157",
  "colors": [
   "#A42765",
   "#D24B70",
   "#D46747",
   "#DD984D",
   "#946DEA",
   "#C54ACA"
  ],
  "font": "Century Gothic",
  "head": "\"Century Gothic\",\"Source Sans 3\",sans-serif",
  "body": "\"Century Gothic\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "madison",
  "name": "Madison",
  "kind": "document",
  "dk2": "#222D29",
  "colors": [
   "#ACD593",
   "#7AC599",
   "#67ABCC",
   "#CAB865",
   "#D89F4B",
   "#99BFC0"
  ],
  "font": "Gill Sans MT",
  "head": "\"Gill Sans MT\",\"Gill Sans\",\"Source Sans 3\",sans-serif",
  "body": "\"Gill Sans MT\",\"Gill Sans\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "mainevent",
  "name": "Main Event",
  "kind": "document",
  "dk2": "#424242",
  "colors": [
   "#A9271E",
   "#A49980",
   "#859975",
   "#6F959E",
   "#9577AE",
   "#7E747A"
  ],
  "font": "Impact",
  "head": "\"Impact\",\"Haettenschweiler\",\"Arial Narrow Bold\",sans-serif",
  "body": "\"Gill Sans MT\",\"Gill Sans\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "mesh",
  "name": "Mesh",
  "kind": "document",
  "dk2": "#383D45",
  "colors": [
   "#6F6F6F",
   "#BFBFA8",
   "#DAD18E",
   "#E1C16E",
   "#DFA34E",
   "#C37641"
  ],
  "font": "Century Gothic",
  "head": "\"Century Gothic\",\"Source Sans 3\",sans-serif",
  "body": "\"Century Gothic\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "organic",
  "name": "Organic",
  "kind": "document",
  "dk2": "#212121",
  "colors": [
   "#87993E",
   "#569573",
   "#4E6F99",
   "#964338",
   "#CC7D3C",
   "#D7B556"
  ],
  "font": "Garamond",
  "head": "\"Garamond\",\"EB Garamond\",\"Source Serif 4\",Georgia,serif",
  "body": "\"Garamond\",\"EB Garamond\",\"Source Serif 4\",Georgia,serif"
 },
 {
  "id": "parallax",
  "name": "Parallax",
  "kind": "document",
  "dk2": "#212121",
  "colors": [
   "#58AAE7",
   "#8FC15F",
   "#D8A051",
   "#C65443",
   "#C65286",
   "#9D69DA"
  ],
  "font": "Gill Sans MT",
  "head": "\"Gill Sans MT\",\"Gill Sans\",\"Source Sans 3\",sans-serif",
  "body": "\"Gill Sans MT\",\"Gill Sans\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "parcel",
  "name": "Parcel",
  "kind": "document",
  "dk2": "#4C5356",
  "colors": [
   "#EAA641",
   "#9FAFB4",
   "#BC6C3E",
   "#9EA386",
   "#857A60",
   "#9F988D"
  ],
  "font": "Gill Sans MT",
  "head": "\"Gill Sans MT\",\"Gill Sans\",\"Source Sans 3\",sans-serif",
  "body": "\"Gill Sans MT\",\"Gill Sans\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "retrospect",
  "name": "Retrospect",
  "kind": "document",
  "dk2": "#667055",
  "colors": [
   "#D78835",
   "#B15E38",
   "#7F5844",
   "#97845D",
   "#C1BC87",
   "#96A08A"
  ],
  "font": "Calibri",
  "head": "\"Calibri\",\"Source Sans 3\",\"Segoe UI\",sans-serif",
  "body": "\"Calibri\",\"Source Sans 3\",\"Segoe UI\",sans-serif"
 },
 {
  "id": "savon",
  "name": "Savon",
  "kind": "document",
  "dk2": "#3E83A1",
  "colors": [
   "#52ABDF",
   "#4381C1",
   "#64CBD5",
   "#66B899",
   "#528758",
   "#71A29F"
  ],
  "font": "Century Gothic",
  "head": "\"Century Gothic\",\"Source Sans 3\",sans-serif",
  "body": "\"Century Gothic\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "slice",
  "name": "Slice",
  "kind": "document",
  "dk2": "#2E6090",
  "colors": [
   "#122E5E",
   "#97237F",
   "#45947D",
   "#769D38",
   "#DA8347",
   "#B6352E"
  ],
  "font": "Century Gothic",
  "head": "\"Century Gothic\",\"Source Sans 3\",sans-serif",
  "body": "\"Century Gothic\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "vaportrail",
  "name": "Vapor Trail",
  "kind": "document",
  "dk2": "#454545",
  "colors": [
   "#CD4034",
   "#EE873A",
   "#E3C152",
   "#8EBA55",
   "#64C4AA",
   "#5F99D7"
  ],
  "font": "Century Gothic",
  "head": "\"Century Gothic\",\"Source Sans 3\",sans-serif",
  "body": "\"Century Gothic\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "view",
  "name": "View",
  "kind": "document",
  "dk2": "#46464A",
  "colors": [
   "#6F6F74",
   "#97A9B8",
   "#AAB78E",
   "#B6A58C",
   "#876574",
   "#957565"
  ],
  "font": "Calibri",
  "head": "\"Calibri\",\"Source Sans 3\",\"Segoe UI\",sans-serif",
  "body": "\"Calibri\",\"Source Sans 3\",\"Segoe UI\",sans-serif"
 },
 {
  "id": "wisp",
  "name": "Wisp",
  "kind": "document",
  "dk2": "#756F57",
  "colors": [
   "#98391E",
   "#D18335",
   "#9B8458",
   "#768659",
   "#97A959",
   "#79AB93"
  ],
  "font": "Century Gothic",
  "head": "\"Century Gothic\",\"Source Sans 3\",sans-serif",
  "body": "\"Century Gothic\",\"Source Sans 3\",sans-serif"
 },
 {
  "id": "woodtype",
  "name": "Wood Type",
  "kind": "document",
  "dk2": "#686464",
  "colors": [
   "#C3522B",
   "#8F3627",
   "#9F8F6F",
   "#8E6454",
   "#8F8585",
   "#7F5F5E"
  ],
  "font": "Rockwell",
  "head": "\"Rockwell\",\"Roboto Slab\",\"Source Serif 4\",serif",
  "body": "\"Rockwell\",\"Roboto Slab\",\"Source Serif 4\",serif"
 }
];
  const old = MD.themes;
  MD.themes = [...NEW, ...old.filter((t) => t.id !== 'office').map((t) => (t.kind === 'document' ? { ...t, hidden: true } : t))];
  MD.colorSchemes = [{"id": "col-office", "name": "Office", "colors": ["#15283F", "#E8E8E8", "#2E5F7F", "#DA7842", "#346A2E", "#489CD0", "#94358F", "#66A542"]}, {"id": "col-office20132022", "name": "Office 2013 - 2022", "colors": ["#475468", "#E7E6E6", "#4F71BE", "#DF8344", "#A5A5A5", "#F6C343", "#6A9AD0", "#7EAC55"]}, {"id": "col-office20072010", "name": "Office 2007 - 2010", "colors": ["#2A4879", "#EEECE2", "#5B80B8", "#B35751", "#A2BA66", "#7C659E", "#66AAC3", "#EA9B57"]}, {"id": "col-grayscale", "name": "Grayscale", "colors": ["#000000", "#F8F8F8", "#DDDDDD", "#B2B2B2", "#969696", "#808080", "#5F5F5F", "#4D4D4D"]}, {"id": "col-bluewarm", "name": "Blue Warm", "colors": ["#25284F", "#B2CAF5", "#5065A7", "#709CCD", "#437DCF", "#828FA7", "#6CA0AC", "#9B919F"]}, {"id": "col-blue", "name": "Blue", "colors": ["#223F6A", "#DFEFF8", "#326EC0", "#459BD4", "#5FCDD7", "#60CC9F", "#8EC86F", "#ABC15C"]}, {"id": "col-blueii", "name": "Blue II", "colors": ["#3D5A72", "#E0E3E5", "#52ABDF", "#4381C1", "#64CBD5", "#66B899", "#528758", "#71A29F"]}, {"id": "col-bluegreen", "name": "Blue Green", "colors": ["#373544", "#D1DBE5", "#5192B6", "#71B4BE", "#86BBA8", "#7E8C8E", "#8CABB5", "#4381C1"]}, {"id": "col-green", "name": "Green", "colors": ["#4B5E52", "#E2DED3", "#679C47", "#94B74B", "#C3CF56", "#429478", "#68B3C2", "#3D87AD"]}, {"id": "col-greenyellow", "name": "Green Yellow", "colors": ["#4B5E52", "#E2DFCE", "#A4CA52", "#73A448", "#59A574", "#6ABFA5", "#6AB1CC", "#71C1F4"]}, {"id": "col-yellow", "name": "Yellow", "colors": ["#38302B", "#E4DEDC", "#F7CC47", "#EA983E", "#C5904D", "#DD7733", "#D55433", "#956C6B"]}, {"id": "col-yelloworange", "name": "Yellow Orange", "colors": ["#4B3C32", "#F9EFCD", "#E5A649", "#9C6753", "#AF8D82", "#BD9A73", "#9F9678", "#B7793A"]}, {"id": "col-orange", "name": "Orange", "colors": ["#667055", "#CFDDE9", "#D78835", "#B15E38", "#7F5844", "#97845D", "#C1BC87", "#96A08A"]}, {"id": "col-orangered", "name": "Orange Red", "colors": ["#686464", "#E9E5DD", "#C3522B", "#8F3627", "#9F8F6F", "#8E6454", "#8F8585", "#7F5F5E"]}, {"id": "col-redorange", "name": "Red Orange", "colors": ["#505047", "#EEECE2", "#D75834", "#F5C05E", "#A95031", "#EF8B41", "#C49B33", "#A43418"]}, {"id": "col-red", "name": "Red", "colors": ["#323232", "#E0C45B", "#98391E", "#C6602D", "#D79B41", "#AE9D81", "#7A6054", "#AA7F52"]}, {"id": "col-redviolet", "name": "Red Violet", "colors": ["#454550", "#D8D9DC", "#D1408F", "#B83EC6", "#65A4D7", "#5274E0", "#8572DA", "#C55273"]}, {"id": "col-violet", "name": "Violet", "colors": ["#373544", "#DCD8DC", "#A786C2", "#8784C2", "#627397", "#7396AD", "#8CABB5", "#738183"]}, {"id": "col-violetii", "name": "Violet II", "colors": ["#5C3160", "#E9E5EB", "#87308B", "#925BCC", "#715ED2", "#655FB3", "#60A3E7", "#6281D5"]}, {"id": "col-median", "name": "Median", "colors": ["#736057", "#E9DEC6", "#9BB5CF", "#D18553", "#A6AB86", "#D2B469", "#84A69D", "#958D8C"]}, {"id": "col-paper", "name": "Paper", "colors": ["#464D2B", "#FEFACE", "#A8B595", "#E8A859", "#E0BE4B", "#C795A7", "#9886BC", "#869DBF"]}, {"id": "col-marquee", "name": "Marquee", "colors": ["#5E5E5E", "#DDDDDD", "#5489AF", "#A9B745", "#E89736", "#838383", "#F5C644", "#CF5D37"]}, {"id": "col-slipstream", "name": "Slipstream", "colors": ["#222743", "#BCDBF7", "#5367C2", "#7CCAEF", "#B6E86A", "#7CCCB1", "#EF873D", "#DF5035"]}, {"id": "col-aspect", "name": "Aspect", "colors": ["#323232", "#E2DED3", "#E18533", "#933339", "#2D5779", "#5B844A", "#5D4975", "#BB9A62"]}];
  MD.styleSets = [{"id": "default", "name": "Default", "hidden": true}, {"id": "lines", "name": "Distinctive"}, {"id": "smallcaps", "name": "Elegant"}, {"id": "banner", "name": "Fancy"}, {"id": "dashed", "name": "Formal"}, {"id": "italic", "name": "Manuscript"}, {"id": "bar", "name": "Modern"}, {"id": "large", "name": "Newsprint"}, {"id": "classic", "name": "Perspective"}, {"id": "simple", "name": "Simple"}, {"id": "thatch", "name": "Thatch"}, {"id": "traditional", "name": "Traditional"}, {"id": "word", "name": "Word"}];
})();
