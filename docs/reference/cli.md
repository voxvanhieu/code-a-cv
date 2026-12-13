# Command-line reference

Every `cac` command and option, as `cac COMMAND --help` prints it. Generated from the binary by `crates/cac/tests/cli_reference.rs`; do not edit by hand.

```sh
CAC_WRITE_CLI_REFERENCE=1 cargo test -p cac --test cli_reference
```

regenerates it.

Commands print results on standard output and notes, warnings and errors on standard error. A command that fails exits with status 1; a usage mistake exits with status 2.

## `cac`

```text
Code a CV helps you manage your CV(s) as Code: version-controlled, tailored per job requirement, and consistently formatted.

Usage: cac <COMMAND>

Commands:
  new       Start a CV project: a short starter CV and .cac/settings.json
  build     Validate and render a CV as PDF or HTML
  dev       Build the CV, then build it again whenever a project file changes
  check     Check CV content
  doctor    Check that the project, its CV, its variants and its theme are ready to build
  convert   Convert a CV to another source format
  fmt       Format a CV in its existing source format
  get       Print a project setting
  set       Change a project setting
  schema    Refresh the settings JSON Schema and validate .cac/settings.json
  split     Move sections of the CV into their own files
  theme     Find, install, and manage themes
  variants  List the CV's variants
  help      Print this message or the help of the given subcommand(s)

Options:
  -V, --version  Print version
  -h, --help     Print help

Homepage: https://github.com/voxvanhieu/code-a-cv
Report bugs: https://github.com/voxvanhieu/code-a-cv/issues
```

## `cac new`

```text
Start a CV project: a short starter CV and .cac/settings.json

Usage: cac new [OPTIONS] [DIR]

Arguments:
  [DIR]  Create the project in DIR, making it if needed [default: .]

Options:
      --from <FILE>            Import a JSON Resume file instead of the starter; use - for stdin
      --input-format <FORMAT>  Set the CV source format [default: markdown] [possible values: markdown, yaml, json, toml]
      --force                  Replace an existing CV and settings
  -h, --help                   Print help

Examples:
  cac new my-cv
  cac new
  cac new --input-format yaml
  cac new my-cv --from resume.json
```

## `cac build`

```text
Validate and render a CV as PDF or HTML

Usage: cac build [OPTIONS] [CV]

Arguments:
  [CV]  Build a variant folder (like backend or backend/senior) or a CV file; defaults to the project's CV (settings `root`, then cv.md); use - for stdin

Options:
      --all                    Build the CV and every variant in its folder
      --input-format <FORMAT>  Set the input format; stdin defaults to markdown [possible values: markdown, yaml, json, toml, jsonresume]
  -f, --format <FORMAT>        Build one or more output formats [default: pdf] [possible values: pdf, html]
  -o, --output <DIR>           Write artifacts to DIR (default: dist/ in the project), replacing existing artifacts; use - to write one format to stdout
      --settings <FILE>        Read rendering settings from FILE; defaults to the project's .cac/settings.json
      --naming <PATTERN>       Name the built files from PATTERN instead of the settings' `naming`, like '{name|slug}_{variant}'
      --tags <TAGS>            Keep shared content plus everything tagged with any of TAGS, drop the rest, and add the tags to the artifact name
      --only-tagged            With --tags: keep only content explicitly tagged for the variant, dropping shared sections and entries
  -h, --help                   Print help

File names come from the settings' `naming` pattern, or from --naming: text plus {token} or {token|filter}. Tokens: name, first, last, initials, file, variant, variant_leaf, tags, theme, locale, date, date:FORMAT (strftime, like %Y%m%d). Filters: lower, upper, title, ascii, kebab, snake, pascal, slug. The variant and --tags are appended when the pattern leaves them out. {date} reads `document_date` from the settings, else SOURCE_DATE_EPOCH, else the local clock.

Examples:
  cac build
  cac build backend
  cac build --all --format pdf,html
  cac build --all --naming '{name|slug}_{variant}_{date:%Y%m%d}'
  cac build cv.yaml
  cat cv.md | cac build -
```

## `cac dev`

```text
Build the CV, then build it again whenever a project file changes

Usage: cac dev [OPTIONS] [CV]

Arguments:
  [CV]  Build a variant folder (like backend or backend/senior) or a CV file; defaults to the project's CV (settings `root`, then cv.md); use - for stdin

Options:
      --all                    Build the CV and every variant in its folder
      --input-format <FORMAT>  Set the input format; stdin defaults to markdown [possible values: markdown, yaml, json, toml, jsonresume]
  -f, --format <FORMAT>        Build one or more output formats [default: pdf] [possible values: pdf, html]
  -o, --output <DIR>           Write artifacts to DIR (default: dist/ in the project), replacing existing artifacts
      --settings <FILE>        Read rendering settings from FILE; defaults to the project's .cac/settings.json
      --naming <PATTERN>       Name the built files from PATTERN instead of the settings' `naming`, like '{name|slug}_{variant}'
      --tags <TAGS>            Keep shared content plus everything tagged with any of TAGS, drop the rest, and add the tags to the artifact name
      --only-tagged            With --tags: keep only content explicitly tagged for the variant, dropping shared sections and entries
  -h, --help                   Print help

Takes the same options as `cac build`. Watches the CV, its section files and variants, the settings and the project's themes. Press Ctrl-C to stop.

Examples:
  cac dev
  cac dev backend --format pdf,html
  cac dev --all
```

## `cac check`

```text
Check CV content

Usage: cac check [OPTIONS] [CV]

Arguments:
  [CV]  Check a variant folder (like backend) or a CV file; defaults to the project's CV; use - for stdin

Options:
      --input-format <FORMAT>  Set the input format; stdin defaults to markdown [possible values: markdown, yaml, json, toml, jsonresume]
      --strict                 Fail when any diagnostic is reported
      --explain                Show the parsed CV fields before content diagnostics
      --pack <PATH>            Validate open fields against a field pack (fields.toml); repeatable
  -h, --help                   Print help

Examples:
  cac check
  cac check backend
  cac check cv.json --strict
  cat cv.md | cac check -
```

## `cac doctor`

```text
Check that the project, its CV, its variants and its theme are ready to build

Usage: cac doctor

Options:
  -h, --help  Print help

Each line starts with ok, warn or fail, and says what to do about a problem.

Examples:
  cac doctor
```

## `cac convert`

```text
Convert a CV to another source format

Usage: cac convert [OPTIONS] --format <FORMAT> <CV>

Arguments:
  <CV>  Read a CV file with its section files, or a variant folder (like backend); use - for stdin

Options:
      --input-format <FORMAT>  Set the input format; stdin defaults to markdown [possible values: markdown, yaml, json, toml, jsonresume]
  -f, --format <FORMAT>        Set the output format [possible values: markdown, yaml, json, toml, jsonresume]
  -o, --output <FILE>          Write to FILE, replacing it if present; defaults to stdout
  -h, --help                   Print help

Examples:
  cac convert cv.md --format json
  cac convert backend -f json -o backend.json
  cac convert cv.yaml -f markdown -o cv.md
  cat cv.json | cac convert - --input-format json -f toml
```

## `cac fmt`

```text
Format a CV in its existing source format

Usage: cac fmt [OPTIONS] [INPUT]

Arguments:
  [INPUT]  Read a CV source; defaults to the project's CV (settings `root`, then cv.md); use - for stdin

Options:
      --input-format <FORMAT>  Set the input format; stdin defaults to markdown [possible values: markdown, yaml, json, toml, jsonresume]
      --dry-run                Report whether formatting is needed without writing; fail if changes are needed
      --style <STYLE>          Choose the Markdown spelling: preserve keeps what the source used, explicit spells every field, compact uses heading and date sugar [default: preserve] [possible values: explicit, compact, preserve]
  -h, --help                   Print help

Examples:
  cac fmt cv.md
  cac fmt cv.json
  cac fmt cv.md --dry-run
  cat cv.md | cac fmt -
```

## `cac get`

```text
Print a project setting

Usage: cac get [KEY]

Arguments:
  [KEY]  The setting, like theme or style.page.paper

Options:
  -h, --help  Print help

Keys use dots for nested settings. Without a key, prints every setting.

Examples:
  cac get theme
  cac get style.page.paper
  cac get
```

## `cac set`

```text
Change a project setting

Usage: cac set [OPTIONS] <KEY> [VALUE]

Arguments:
  <KEY>    The setting, like theme or style.page.paper
  [VALUE]  The new value

Options:
      --unset  Remove the setting so its default applies
  -h, --help   Print help

Keys use dots for nested settings. VALUE is read as JSON when it is a number, true, false, a quoted string, a list or an object, and as text otherwise. The settings are checked before they are written.

Examples:
  cac set style.page.paper us-letter
  cac set style.text.size 10pt
  cac set naming Ada_Lovelace
  cac set naming --unset
```

## `cac schema`

```text
Refresh the settings JSON Schema and validate .cac/settings.json

Usage: cac schema

Options:
  -h, --help  Print help

The schema is written to .cac/settings.schema.json, then the project's .cac/settings.json is validated.

Examples:
  cac schema
```

## `cac split`

```text
Move sections of the CV into their own files

Usage: cac split [OPTIONS] [SECTION]...

Arguments:
  [SECTION]...  Move only these sections, by id; defaults to every section written in the CV

Options:
      --dry-run  List the files that would be written without writing them
  -h, --help     Print help

Each section moves to a file named for its id, like experience.md, and the CV keeps a {{experience}} line in its place. The CV builds the same before and after.

Examples:
  cac split
  cac split experience projects
  cac split --dry-run
```

## `cac theme`

```text
Find, install, and manage themes

Usage: cac theme <COMMAND>

Commands:
  use      Make a theme the project's theme in .cac/settings.json
  init     Create a theme-development project
  test     Validate and generate the current theme project
  pack     Test and package the current theme project
  list     List embedded and installed themes
  search   Search downloadable themes
  info     Show a downloadable theme's metadata
  install  Install a downloadable theme
  remove   Remove an installed theme
  help     Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help

Examples:
  cac theme use classic-blue
  cac theme list
  cac theme install classic-blue --local
  cac theme init my-theme --author 'Ada Lovelace'
  cac theme test
  cac theme pack
```

## `cac theme use`

```text
Make a theme the project's theme in .cac/settings.json

Usage: cac theme use <THEME>

Arguments:
  <THEME>  The theme's name, as `cac theme list` shows it

Options:
  -h, --help  Print help

The theme can be embedded, installed for the user, or in the project's .cac/themes.

Examples:
  cac theme use classic-blue
  cac theme use my-theme
```

## `cac theme init`

```text
Create a theme-development project

Usage: cac theme init [OPTIONS] [THEME_NAME]

Arguments:
  [THEME_NAME]  Name the theme with lowercase letters, numbers, hyphens, or underscores

Options:
      --author <AUTHOR>   Set the theme author
      --author-url <URL>  Set the optional HTTP or HTTPS author URL
      --no-input          Never prompt; fail when the theme name or author is missing
  -h, --help              Print help

Examples:
  cac theme init my-theme --author 'Ada Lovelace'
  cac theme init my-theme --author 'Ada Lovelace' --author-url https://example.com --no-input
```

## `cac theme test`

```text
Validate and generate the current theme project

Usage: cac theme test [OPTIONS]

Options:
      --shared  Check the bundled shared-theme content corpus
  -h, --help    Print help

Examples:
  cac theme test
  cac theme test --shared
```

## `cac theme pack`

```text
Test and package the current theme project

Usage: cac theme pack

Options:
  -h, --help  Print help

Examples:
  cac theme pack
```

## `cac theme list`

```text
List embedded and installed themes

Usage: cac theme list

Options:
  -h, --help  Print help

Examples:
  cac theme list
```

## `cac theme search`

```text
Search downloadable themes

Usage: cac theme search [QUERY]

Arguments:
  [QUERY]  Filter by theme name or description

Options:
  -h, --help  Print help

Examples:
  cac theme search
  cac theme search blue
```

## `cac theme info`

```text
Show a downloadable theme's metadata

Usage: cac theme info <THEME>

Arguments:
  <THEME>  A downloadable theme's name, as `cac theme search` shows it

Options:
  -h, --help  Print help

Examples:
  cac theme info classic-blue
```

## `cac theme install`

```text
Install a downloadable theme

Usage: cac theme install [OPTIONS] <THEME>

Arguments:
  <THEME>  The theme's name

Options:
      --local  Use the current project's .cac/themes directory
      --force  Replace an installed theme
  -h, --help   Print help

Examples:
  cac theme install classic-blue
  cac theme install classic-blue --local
  cac theme install classic-blue --force
```

## `cac theme remove`

```text
Remove an installed theme

Usage: cac theme remove [OPTIONS] <THEME>

Arguments:
  <THEME>  The theme's name

Options:
      --local  Use the current project's .cac/themes directory
  -h, --help   Print help

Examples:
  cac theme remove classic-blue
  cac theme remove classic-blue --local
```

## `cac variants`

```text
List the CV's variants

Usage: cac variants

Options:
  -h, --help  Print help

A variant is a folder beside the CV that changes some of its files.
Build one with `cac build <variant>`, or all of them with `cac build --all`.

Examples:
  cac variants
```
