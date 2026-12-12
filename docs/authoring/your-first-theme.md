# Your first theme in ten minutes

A theme changes how your CV looks. This tutorial builds one in ten minutes:
pick a layout family, set colors and fonts, and render it. No Rust, no
Typst knowledge required for the common case — and when you *do* want
more, the escape hatches are named.

Prerequisites: `cac` installed, and Node.js only if you want to run the
formatter checks at the end.

## 1. Start a theme project (2 minutes)

```sh
mkdir my-cv && cd my-cv
cac theme init
```

Answer the prompts (theme name, your name, email). In a script or CI job, pass
everything up front and add `--no-input` so the command never waits for an
answer: `cac theme init my-theme --author "Ada" --no-input`. You now have:

```
.cac/
  base.typ          the layout library (helpers the hooks call)
  style.typ         the style-sheet bridge (sheet → dictionaries)
  layout.typ        the built-in families (classic, table, compact, sidebar)
  main.typ          a root document rendering your CV
  themes/my-theme/  your theme: theme.toml + theme.typ
cv.md               the starter CV
.cac/settings.json  selects your theme
```

Because `.cac/` holds **real files**, editors with a Typst extension and
`typst watch .cac/main.typ` preview the theme outside `cac`.

`theme.toml` is the one file about your theme that you write by hand: its
name, description, author and license, its style values, and any components
it adds. Fill in `description` before `cac theme test`. The test writes
`theme.json` from it, with the file list and checksums a registry install
verifies; don't edit `theme.json` yourself.

## 2. Write your CV in FieldMark (3 minutes)

Edit `cv.md`. The starter shows the shapes: `## Section` headings, `###
Role, Organization` entries, labeled fields (`Period:`, `Location:`),
and `-` bullets for highlights. Full grammar:
[the FieldMark guide](fieldmark.md).

## 3. Make it yours with a style sheet (3 minutes)

The simplest styling is a few lines in `theme.toml`. Any key from the
[style-key reference](../reference/style-keys.md) works, and a CV's own
`.cac/settings.json` still wins over it:

```toml
[style.colors]
accent = "#1f4e79"

[style.header]
align = "center"
```

For layout changes, open `.cac/themes/my-theme/theme.typ`. It picks a
built-in family (classic, table, compact, sidebar, form):

```typst
#let theme = (layout: (family: "sidebar"))
```

and can override a hook, here a rule under the header:

```typst
#import "/.cac/base.typ" as base

#let theme = (layout: (
  family: "classic",
  header: ctx => {
    base.header(ctx)
    line(length: 100%, stroke: 0.5pt + ctx.tokens.colors.accent)
  },
))
```

Style values stay in `theme.toml`.

Render and look:

```sh
cac build --format pdf,html
```

The HTML reads the same style sheet as the PDF, so what you tuned in the
sheet — fonts, colors, spacing — shows up in both.

## 4. Check it (1 minute)

```sh
cac check
```

`cac check` validates content and (with `--pack fields.toml`) your
open fields against a declaration file. Warnings are advisory; errors
fail.

## 5. Add a component (optional)

A component is a section shape your theme draws its own way. Declare it in
`theme.toml` with the fields its entries carry and the Typst file that draws
it:

```toml
[components.metrics]
description = "Big numbers with a label"
fields = ["value", "label"]
render = "components/metrics.typ"
```

The file exports `render(ctx, section)`. Each entry's fields are in
`entry.fields`:

```typst
#let render(ctx, section) = {
  (ctx.components.section_heading)(ctx, section)
  grid(columns: 3, gutter: 1em, ..section.entries.map(entry => [
    #text(size: 18pt, weight: "bold", entry.fields.value) \
    #entry.fields.label
  ]))
}
```

A CV uses it as `## Results {.metrics .custom}`; other themes fall back to
`custom`. Field names are lowercase, and cac's own keys (`Period`,
`Location`, `Organization` and the like) keep their usual meaning, so pick
other names. Layout families that place sections themselves, such as
`sidebar`, draw theme components as plain sections.

## Where to go next

- **More layouts**: `layout: (family: "table")` for table rows, or
  `"compact"` for a tight one-page look.
- **Colors and fonts**: every style key is listed in the
  [generated style-key reference](../reference/style-keys.md) — the same
  table `theme.toml` and `settings.json` `[style]` accept.
- **Deeper changes**: override one of the four layout hooks (document,
  header, section, entry) — see the [shared theme contract](../development/shared-theme-contract.md).
- **Reference**: the [theme contract appendix](themes.md) covers
  obligations, the complete view, and theme-defined sections.
