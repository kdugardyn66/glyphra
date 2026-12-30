# Slide types

A slide type is a layout for one slide of a presentation: the class of the slide, the attributes
it sets, and the Markdown that **New slide** inserts. They are in **Slides › New slide** (all of them,
grouped, with a search box) and **Slides › Layout** (changes the slide you are on; its text stays).

## The built-in types

42 layouts in 11 groups (cover, section divider, single focus, two columns, comparison, big numbers,
quote, timeline and process, grid and bento, full-bleed media, blank) plus a closing slide. They are
defined in `crates/gl-editor/web/assets/slide-types.js`, styled in `slides.css` (em units and the
theme colours `--s-*`, so every theme styles every layout). The older layouts (`title`, `section`,
`two-col`, `agenda`, `quote`, `stat`, `image`, `end`, `blank`) keep their styles, so existing decks look the same.

## Slide attributes

On the marker: `<!-- slide class="sl-cover hero" bg="images/cover.jpg" bg-side="right" bg-size="42%" paginate="false" footer="" -->`

| Attribute | Meaning |
|---|---|
| `class` | the layout (`sl-…`, see `slides.css`) |
| `bg` | a background picture (a path next to the document, or a URL) |
| `bg-side` | `full` (default), `left` or `right` |
| `bg-size` | width of a side picture, `1%`–`90%` (default `40%`) |
| `bg-fit` | `cover` (default) or `contain` |
| `bg-brightness` | `0`–`2` (`0.75` darkens a hero picture) |
| `paginate="false"` | no slide number |
| `footer` | the footer of this slide; `footer: …` in the front matter is the footer of all slides, `footer=""` switches it off |

## Your own slide types

* **Slides › New slide › Save this slide as a slide type…** saves the slide you are on.
* Or put a file in the `slide-types` folder (next to the templates; the menu shows the path):

```json
{
  "name": "Product shot",
  "cat": "mine",
  "cls": "my-product",
  "attrs": { "bg": "images/product.jpg", "bg-side": "left", "bg-size": "45%" },
  "body": "## Product name\n\n- Feature one\n- Feature two"
}
```

The file name is the id (`product-shot.json`). A type with the id of a built-in one replaces it.
Right-click a type in the menu to remove it. A style for `cls` goes in the theme or in the document's own CSS.

## Adding a built-in type (developers)

Add an object to `BUILTIN` in `slide-types.js` (`id`, `name`, `cat`, a unique `cls`, optional `attrs`,
`body`, and `th`, the wireframe), the rules to `slides.css`, and run `node scripts/check-slide-types.js`.
`MD.slideTypes.register({ … })` adds one at run time.
