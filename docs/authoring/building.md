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

`root` selects the input; `naming` names the built files (see
[Name the built files](#name-the-built-files)). This example produces
`dist/Ada_Lovelace_Engineering.pdf`. Without `naming`, the source filename
supplies the name, so `cv.md` builds `dist/cv.pdf`.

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

## Name the built files

`naming` in the settings is a pattern for the file name; cac adds `.pdf` or
`.html`. Text is copied as written, and `{token}` puts in a value:

```json
{
  "naming": "{name|slug}_{variant}_{date:%Y%m%d}"
}
```

With `# Nguyễn Văn Hiếu` at the top of the CV, `cac build --all` on 13
December 2026 writes `nguyen-van-hieu_20261213.pdf` for the main CV and
`nguyen-van-hieu_vi-backend_20261213.pdf` for the `vi/backend` variant.

| Token | Value |
| --- | --- |
| `{name}` | The full name from the CV's header. |
| `{first}`, `{last}` | The first and the last word of the name. For `Nguyễn Văn Hiếu`, `{first}` is `Nguyễn` and `{last}` is `Hiếu`. |
| `{initials}` | The first letter of each word, in capitals: `NVH`. |
| `{file}` | The CV file's name without its extension: `cv`. |
| `{variant}` | The variant folder, with `-` for `/`: `vi-backend`. Empty for the main CV. |
| `{variant_leaf}` | The variant's own folder: `backend`. Empty for the main CV. |
| `{tags}` | The `--tags` of the build, joined with `_`. |
| `{theme}` | The theme name. |
| `{locale}` | The locale the CV renders in, like `en` or `vi`. |
| `{date}` | The build date as `2026-12-13`; `{date:FORMAT}` takes a [strftime](https://docs.rs/chrono/latest/chrono/format/strftime/index.html) format such as `%Y%m%d` or `%d.%m.%Y_%H%M`. |

Filters after `|` change a value, left to right: `{name|ascii|upper}`.

| Filter | `Nguyễn Văn Hiếu` becomes |
| --- | --- |
| `lower` | `nguyễn văn hiếu` |
| `upper` | `NGUYỄN VĂN HIẾU` |
| `title` | `Nguyễn Văn Hiếu` (each word capitalized) |
| `ascii` | `Nguyen Van Hieu` (accents removed, `đ` becomes `d`; letters with no ASCII spelling, such as CJK, are dropped) |
| `kebab` | `nguyễn-văn-hiếu` |
| `snake` | `nguyễn_văn_hiếu` |
| `pascal` | `NguyễnVănHiếu` |
| `slug` | `nguyen-van-hieu` (`ascii`, then `kebab`) |

A few rules keep the names safe and distinct:

- When the pattern has no `{variant}` or `{variant_leaf}`, the variant is added
  at the end (`Ada_Lovelace-backend`), and the same goes for `--tags` without
  `{tags}`, so variants never overwrite each other.
- A token with no value takes the separator before it along: the main CV's
  `{name}_{variant}` is `Ada Lovelace`, not `Ada Lovelace_`.
- Characters that Windows forbids in file names (`< > : " / \ | ? *`) become
  `-` when a value holds them, and are an error in the pattern's own text.
  Device names such as `CON` get a `_`, and a name longer than 200 bytes is an
  error.
- When two CVs in one build would get the same name, ignoring upper and lower
  case, the build stops before it writes anything and names both.
- `{date}` reads the settings' `document_date` when it is set, then the
  `SOURCE_DATE_EPOCH` environment variable (in UTC), then the computer's clock.
  One build uses one time for every file, and `cac dev` keeps the time it
  started with, so rebuilding does not add a new file each time.

`cac build --naming PATTERN` (and `cac dev --naming PATTERN`) uses another
pattern for one build. A shell treats `|` as a pipe, so quote a pattern with
filters: `cac build --naming '{last|slug}_{first|slug}'`. Patterns without `|`,
spaces or commas need no quotes:

```sh
cac build --all --naming CV_{first}_{last}_{variant}_{date:%Y%m%d}
cac set naming CV_{initials}_{date:%Y-%m}
```

`cac check`, `cac doctor` and `cac set` report a mistake in the pattern, such
as an unknown token, with the tokens or filters that would work. Writing to
standard output (`-o -`) uses no file name, so the pattern is not read there.
