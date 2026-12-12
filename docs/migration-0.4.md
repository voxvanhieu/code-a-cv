# Migrating from 0.3 to 0.4

Version 0.4 turns a CV into a project folder, names section components
explicitly, rebuilds the Markdown grammar, resolves styling in Rust, and
retires the legacy theme wiring. Almost everything keeps working unchanged —
legacy settings and 0.3 themes render through compatibility layers for one
release — and the sections below list what to check and what changed
behavior to expect.

## CV projects

These changes need a one-time edit; there is no migration command.

- **Move the settings.** `settings.json` beside the CV moves to
  `.cac/settings.json`, with `"$schema": "settings.schema.json"`
  (`mkdir -p .cac && mv settings.json .cac/`). cac stops with that
  message until it moves. Every command then finds the project from any
  sub-folder.
- **Output goes to `dist/`** instead of `offering/`.
- **`cac new DIR`** starts a project; `init` stays as an alias, and its
  `-o/--output` option is gone.
- **Two flags are renamed** so that `--format` always means the output
  format and `--input-format` the CV's source format. `cac new --format
  yaml` is now `cac new --input-format yaml`, and `cac convert --to json`
  is now `cac convert --format json` (or `-f json`). The old spellings
  still work in 0.4 and print a `NOTE`; update scripts before they go.
- **Section titles no longer decide a section's kind.** A section names
  its component at the end of its heading, like `## Work {.experience}`.
  Without one, the section's id decides, so `## Experience` and
  `## Skills` still work, but `## Work Experience`, `## Employment` or
  `## Technical Skills` become `custom` sections until they say
  `{.experience}` or `{.skills}`. `Kind:` lines still work.
- **Theme authors write `theme.toml`.** `cac theme test` generates
  `theme.json` from it for registry installs; don't edit `theme.json`
  yourself.

New and optional: section files and variant folders
([CV folders and variants](authoring/cv-folders.md)), `cac split`,
`cac dev`, `cac doctor`, `cac get`, `cac set`, `cac theme use` and
`cac variants`.

## Markdown documents

**Reformatting is now safe.** Field blocks (`Email:`, `Organization:`,
`Period:`, …) are recognized by content rather than by adjacency to a
heading. Blank lines around them carry no meaning, so Prettier- and
markdownlint-formatted files build the same CV. Two behavior changes to
review:

- Prose that starts with a number is no longer mistaken for a date
  (0.3 rejected such lines as invalid dates).
- Undeclared `Key:` values under a section or entry become **open
  fields** instead of errors. They ride through the model and render in
  the default layouts. Declare them in a field pack
  (`cac check --pack fields.toml`) to type and require them.
- `Summary:` and `Contact:` now work as profile fields; a bare
  `mailto:` line under the name is contact sugar, not an error.
- YAML front matter is accepted for `locale`, `packs`, and profile
  fields.

`cac fmt` gains `--style explicit|compact|preserve`. The default
`preserve` keeps the spelling your file used; `explicit` spells every
field; `compact` uses heading/date sugar. Both styles parse to the same
document, and formatted output is a Prettier/markdownlint no-op.

## Settings

Every 0.3 style key still works: `typography`, `spacing`, `pagination`,
`page`, and the legacy leaves of `style` (`accent_color`,
`body_alignment`, `header_alignment`, `link_underline`,
`highlight_bullet`). Each one in use prints a `NOTE` naming its
replacement in the style sheet — for example `typography.font_size`
becomes `text.size` and `pagination.allow_entry_page_break` becomes
`entry.keep_together` (the boolean flips). The new spelling is the
`[style]` table documented in
[`schema/style.schema.json`](../crates/cac-render/schema/style.schema.json);
the resolved sheet both renderers read is `.cac/style.json`.

New: `document_date` (YYYY-MM-DD) gives Typst's `today()` a fixed date
so builds that reference it stay reproducible.

## Themes

- `cac theme init` writes real files under `.cac/` (base.typ,
  style.typ, layout.typ, main.typ) so `typst watch .cac/main.typ` and
  editor extensions preview the theme outside `cac`.
- The `themeProject` marker in settings.json is no longer written or
  required; a theme project is identified by its directory under
  `.cac/themes` and `settings.theme`.
- A 0.3 theme exporting `components` (including
  `base.classic_components(...)`) keeps rendering through an adapter
  for one release, and prints a deprecation note. Migrate to layout
  hooks: export `layout` instead — see the
  [shared theme contract](development/shared-theme-contract.md).
- Built-in families (classic, table, compact, sidebar, form) are
  selectable with `layout: (family: "...")`. Form themes declare
  `requires` and `allowed` and reject unsupported sections by name; the
  registry lists them separately from universal themes.

## Registry and packs

- `file://` registry URLs work on Windows (drive letters and
  percent-encoded paths).
- Open fields can be typed and required through field packs:
  `cac check --pack fields.toml` — see the
  [theme contract appendix](authoring/themes.md) for the TOML shape.

## Rendering

- Builds referencing `today()` should set `document_date`; the world's
  clock otherwise returns nothing and such code fails.
- Pages whose content extends beyond the page edge print a `NOTE`
  naming the page — layout bugs surface instead of clipping silently.
- The `leaves` and `shapes` registry themes are decorative: their
  corner artwork is PDF-only; HTML keeps the sheet colors.
