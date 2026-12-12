# Building and settings

[Usage guide](README.md)

## Render PDF or HTML

Run commands anywhere inside the CV project, the folder that holds `.cac/`:

```sh
cac build
cac build cv.md --format pdf,html
cac build cv.yaml --format pdf
cac build cv.md --output previews
```

`cac build` selects the `root` in `.cac/settings.json`, falling back to `cv.md`.
An explicit filename selects that source, and a variant name or folder
(`cac build backend`) builds that variant; `cac build --all` builds the CV and
every variant. See [CV folders and variants](cv-folders.md). Output defaults to the project's `dist/`;
existing artifacts with the same names are replaced. HTML uses the HTML renderer;
Typst theme layouts apply to PDF output; the `style` settings apply to both.

## Rebuild while you edit

`cac dev` builds once, then again whenever a file in the project changes:
the CV, its section files and variants, the settings, or a project theme. It
takes the same options as `cac build` (`cac dev backend --format pdf,html`).
Press Ctrl-C to stop.

## Project settings

Settings live in `.cac/settings.json`. `cac new` creates it. For example:

```json
{
  "$schema": "settings.schema.json",
  "root": "cv.md",
  "naming": "Ada_Lovelace_Engineering",
  "theme": "classic",
  "style": {
    "page": { "paper": "a4" },
    "text": { "size": "9.5pt" }
  }
}
```

`root` selects the input; `naming` selects the artifact basename. This example
produces `dist/Ada_Lovelace_Engineering.pdf`. Without `naming`, the source
filename supplies the basename.

`cac get` and `cac set` read and change one setting by key, with dots for
nested settings. `cac set` checks the result before writing it:

```sh
cac get theme
cac set style.page.paper us-letter
cac set style.text.size 10pt
cac set naming --unset
```

`cac new` and `cac build` refresh `.cac/settings.schema.json` for editor
completion and validation. Use that schema to explore supported settings. The [style-key reference](../reference/style-keys.md) lists every `style`
key.
Pass `--settings path/to/.cac/settings.json` to select a settings file explicitly.

A `settings.json` beside the CV is from before 0.4. cac stops with a message
instead of reading it; move it to `.cac/settings.json` and set its `"$schema"` to
`"settings.schema.json"`.
See [using themes](themes.md) for theme selection and the
[customized-layout example](../examples/customized-layout/README.md) for layout settings.
