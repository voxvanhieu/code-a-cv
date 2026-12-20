# Changelog

All notable changes to Code a CV are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and releases use [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.0]

Released on 2026-12-20.

### CV projects

- Settings move to `.cac/settings.json`. Every command finds the project by walking up to the nearest folder with `.cac/settings.json`, so `cac build` works from any sub-folder. A `settings.json` beside the CV stops the command with a message saying where to move it; there is no migration command.
- `cac new [DIR]` replaces `cac init` and starts a project with a short starter CV that `cac check` passes with no warning in every format. It has no `-o/--output`: the CV is `cv.<format>` in the project folder.
- `cac build` writes to the project's `dist/` folder by default instead of `offering/`; `cac theme test` writes its PDFs there too.
- Sections name their component with `{.experience}` at the end of the heading, and `{#id}` names a section or entry. The section title is never read to decide what a section is: without a component, the section uses the native component its id names (`## Experience` still works), or `custom`. English titles such as `Work Experience`, `Employment` or `Technical Skills` no longer imply a kind; add `{.experience}` or `{.skills}`. Theme components take native fallbacks, like `{.metrics .custom}`.
- `theme.toml` is the file a theme author writes: `[theme]` (name, description, author, license), `[style]` values that sit between the defaults and the CV's settings, and `[components.NAME]` with the fields its entries read and a `render` Typst file. The renderer reads it from the theme's folder, and mistakes in it are reported with the file and line. `cac theme init` writes it, and `cac theme test` generates `theme.json` (the file list and checksums a registry install verifies) from it.
- `cac theme test --shared` checks section order within each region a theme declares in `theme.toml` under `[layout.regions]`, so a theme that draws a sidebar before its main column passes when the sidebar is declared. A section kind, id or `*` listed in two regions is a theme.toml error.
- Theme components: a section like `## Results {.metrics .custom}` renders through the theme's `metrics` component, where every `Key: value` line of an entry is a field. With a theme that lacks the component, the section uses its first fallback the theme has; the build prints a `NOTE`, and `cac check` warns about the fallback and about fields the component does not read.
- `cac theme use NAME` switches the project to a theme after checking it can be found, keeping the other settings. `theme install --local` now installs into the project root's `.cac/themes` from any sub-folder.
- CV folders: a section can live in its own file named for its id (`experience.md`), placed with a `{{experience}}` line in the main CV or appended after its sections. A sub-folder is a variant that replaces, adds, or (with `drop`, `order` and `tags` in its front matter) removes and reorders sections, and changes the header through its own `cv.md`, whose front matter keys replace the main CV's fields (an empty value removes one); variants nest. `cac build backend` builds one, `cac build --all` builds the CV and every variant (`dist/cv-backend.pdf`), `cac check backend` checks one, and `cac variants` lists them. A CV's or variant's `locale:` front matter sets how its dates read and its page language, overriding `style.locale` in the settings, so a `vi/` variant prints `Nay` while the main CV prints `Present`. Errors name the file and line they come from.
- `cac split [SECTION]...` moves sections written in the CV into their own files and leaves `{{id}}` lines in their place, checking the CV reads the same afterwards.
- `cac convert` reads a Markdown CV the way `build` and `check` do, joining its section files, and takes a variant folder (`cac convert backend -f json`). Before, a split CV converted to its `{{id}}` lines as summary text with no sections.
- `cac dev` builds, then rebuilds whenever a project file changes, with the same options as `cac build`.
- `--format` always names the output format and `--input-format` the CV's source format: `cac new --format` becomes `--input-format`, and `cac convert --to` becomes `-f/--format`. The old spellings are gone, and so is `-v` for the version (use `-V`). `cac dev --help` no longer offers `-o -`, which it refuses.
- `cac check` names the file and line each warning is about (`warning[CAC204] cv.md:17: add at least one concise highlight`), including the section or variant file the part came from, instead of a path like `sections[1].entries[0]`; JSON, YAML and TOML CVs name the file and that path. `cac theme test` reads `cv.md` when the settings name no `root`, and outside a theme project it says to run `cac theme init NAME`.
- `docs/reference/cli.md` lists every command and option as its `--help` prints it; a test keeps it in step with the binary.
- `cac doctor` checks the settings, the CV, every variant and the theme, printing `ok`, `warn` or `fail` for each with what to do.
- `cac get KEY` and `cac set KEY VALUE` (or `--unset`) read and change `.cac/settings.json` by dotted key, checking the settings before writing them.
- `naming` in the settings is now a file name pattern for built CVs, and `cac build --naming PATTERN` (also on `cac dev`) sets one for a single build. Text mixes with `{name}`, `{first}`, `{last}`, `{initials}`, `{file}`, `{variant}`, `{variant_leaf}`, `{tags}`, `{theme}`, `{locale}` and `{date:FORMAT}` (strftime), each with filters such as `{name|slug}`, `|ascii` (Vietnamese and other accented names to plain letters), `|upper` or `|pascal`. The variant and `--tags` are appended when the pattern leaves them out, characters Windows forbids become `-`, two CVs that would share a name stop the build before anything is written, and `{date}` reads `document_date`, then `SOURCE_DATE_EPOCH`, then the clock, once per build. A plain name such as `Ada_Lovelace` works as before, and without `naming` files keep the CV file's name. `cac check`, `cac doctor` and `cac set` report a bad pattern with the tokens or filters that would work, and settings errors now name `.cac/settings.json`. See [Name the built files](docs/authoring/building.md#name-the-built-files).

- Build and smoke-test the Apple Silicon CI jobs on macOS 15 because the macOS 14 hosted runners were retired.
- Drop macOS Intel support; releases and CI now target Apple Silicon (`aarch64-apple-darwin`) only. Existing Intel Mac installs keep working through already-published 0.3.0 artifacts.
- Check Cargo dependencies and the pinned Rust toolchain weekly with Dependabot, and use the repository toolchain in CI and local development.
- Run Homebrew tap formula validation on macOS 26 so Rust build dependencies have supported bottles.
- Use version-only GitHub release titles and verify the generated title in CI.

### Markdown

- Rebuild the Markdown parser on the CommonMark AST: meaning now depends only on block structure, so a file reformatted by Prettier or markdownlint builds to the same CV. Field blocks (`Email:`, `Organization:`, dates) are recognized by content rather than by adjacency to a heading, blank lines between them carry no meaning, unknown `Key:` values become open fields instead of errors, YAML front matter is accepted for `locale`, `packs`, and profile fields, heading sugar (`### Role, Organization`) fills the subtitle per field with no per-entry mode, and prose that merely starts with a number is never mistaken for a date. `Summary:` and `Contact:` join `Email`/`Phone`/`Location`/`Website` as profile fields. Checked Markdown conversion now carries open profile and entry fields.
- Add `cac fmt --style explicit|compact|preserve` for the two FieldMark spellings: `explicit` spells every field, `compact` uses heading and date sugar, both omit a section kind, slug id or entry kind the heading already implies, and `preserve` (the default) keeps whatever the source used. Formatted output is formatter-stable: a blank line after every heading, directives (`cac:summary`, `cac:entry`) emitted only when a plain paragraph would be misread, and the Markdown examples pass `prettier --check` after formatting.
- Add the FieldMark grammar spec (`docs/authoring/markdown.md`) and a 14-fixture baseline corpus recording what the 0.3.0 parser produced, so every grammar change is a visible diff.
- Add `cac fmt --style` support in the convert path and the writer payload spellings for the extension kinds (`Proficiency:`, `Role:`, `Email:`, `Phone:`, `Note:`, `Score:`).

### Style sheet and rendering

- Resolve the style sheet once in Rust: defaults, then theme.toml `[style]`, then settings.json `[style]` merge into one resolved style sheet with concrete lengths and hex colors that both renderers read. The 0.3 settings keys (`page`, `typography`, `spacing`, `pagination`) are gone: settings put style values under `style` (see `docs/reference/style-keys.md`), and the resolved sheet is served to themes as `.cac/style.json`.
- Render Typst from the resolved style sheet: base.typ reads `.cac/style.json` (numeric lengths, hex colors, no string evaluation) and the Typst-side settings translation (`apply-settings` with its `eval`) is deleted. Determinism doubles as parity: classic builds render byte-identical PDFs against the previous pipeline.
- Render the HTML document from the resolved style sheet: CSS custom properties carry fonts, colors, text layout, heading styles, spacing, link underlines, and page geometry. Dates print through the shared locale-aware formatter (en, de, fr, vi, ja) — replacing the raw ISO strings HTML previously leaked.
- Add the `document_date` setting (YYYY-MM-DD) for deterministic builds: Typst code referencing `today()` sees the fixed date instead of the wall clock.
- Add open fields to the rendered view and the default layouts: entry-level `Key: value` lines appear after the typed metadata, and profile-level open fields appear under the header contacts — in both PDF and HTML.
- Emit the C3 named slots in the rendered view: photo, headline, structured address, open fields, structured periods, scalar dates, location, URL, and tags beside the legacy keys.
- Show the same profile and entry details in PDF and HTML. The HTML page now prints a language's level and a reference's role, email, phone and note, which every PDF family already printed. The headline prints under the name and an education entry's score under its heading, in both PDF and HTML; neither printed them before. `cac build` embeds the profile photo in the HTML page as a data URI, read through the same project jail as the PDF (PNG, JPEG, GIF or WebP only, so an SVG never reaches the page). A parity test renders one CV through the classic, table, compact and sidebar families and fails when the PDF prints something the HTML page does not.

- Print every profile and entry detail once in each PDF family. Profile open fields (`Nationality: British`) now show under the header in the classic, table, compact, sidebar and form families, as they already did in HTML; a reference's organization prints once instead of twice; the sidebar family prints the profile summary and each sidebar entry's subtitle (a referee's organization); and the form family prints an entry's organization or institution. Field labels end with a colon in HTML as in PDF, and a yes/no field reads `yes` or `no` in both.

### Themes and layout

- Accept short (`#abc`) and alpha (`#1f4e79cc`) hex colors anywhere a color is allowed; a malformed hex value is reported as an invalid color instead of an unknown token.
- Add layout hooks for Typst themes: a theme may export `layout` (document, header, section, entry) instead of the twelve late-bound components, with the classic family shipped as the default and the section→entry hop as the only dynamic dispatch. A theme.typ must export `layout`: the 0.3 component dictionary, `base.extend` and `base.classic_components` are gone, and style values go in theme.toml.
- Ship built-in layout families: `classic`, `table`, `compact`, `sidebar` (two-column regions, numbered headings, language listings), and `form` (fixed grid with requirements and rejection of unsupported sections by name). A project theme selects one with `layout: (family: "...")`.
- Add the photo slot: `Photo:` in a CV renders in the sidebar family as a circular-cropped image. Project-relative files resolve through a jailed lookup in the render world that refuses anything escaping the project root.
- Retire the `themeProject` marker: `cac theme init` writes real files under `.cac/` — the style sheet bridge, the base library, the layout families, and a root `main.typ` — so `typst watch .cac/main.typ` and editor extensions preview the theme outside cac. A theme project is identified by its theme directory.
- Add three reference themes to the registry: `shapes` (sidebar with geometric shapes), `leaves` (full-bleed decorative), and `rirekisho` (JIS-style form with 和暦 dates and a bundled CJK font). The registry lists form themes separately from universal themes.

### Model and conversion

- Add the core model extension fields from the C1 contract: `photo`, `headline`, and structured `address` on the profile, `score` on education entries, `language` and `reference` entry kinds with typed payloads, and an ordered open `fields` map on every entry and the profile. Documents carrying these keys now parse instead of failing with unknown-field errors.
- Add `language` and `reference` entry kinds with Markdown spellings (`Proficiency: C1`, reference contact lines), education `Score:` support, and JSON Resume import/export for photo, headline, languages, references, and education scores — a JSON Resume sample with all seven extensions round-trips losslessly.
- JSON Resume `basics.profiles` import as header contacts (`Contact: [GitHub](https://github.com/ada)`), labeled with the network; a profile with no URL keeps its username in the label. Contacts export back as profiles, so a CV with `Contact:` lines exports to JSON Resume. Before, `cac new --from` refused nearly every real JSON Resume with "unknown field `profiles`".
- Add field packs: a `fields.toml` declares open-field keys with labels, value kinds, and requiredness; `cac check --pack` validates open-field values — mistyped values and missing required fields are errors, undeclared keys are advisories. Native formats keep unknown fields end to end.
- Add the Q2 property sweep: a seeded generator composes 250 documents across all eight entry kinds and verifies JSON/YAML/TOML round trips and both Markdown spellings parse to one model — 1,000+ conversions per run.
- Add the Gate 1/2 verification suites: parse→checked-write→parse identity over every fixture and the shared corpus in all four native formats, and the full corpus rendered through every built-in family.

### Platform and checks

- Add `cac build --tags` for job-specific variants: sections and entries carry `Tags:` field lines (or `<!-- tags: ... -->` comments when a tag contains a comma), a build keeps the shared content plus everything tagged with any of the requested tags — profile data always stays — and names the artifact after the variant (`Ada_Lovelace_JobSpecific-backend_leadership.pdf` for `--tags backend,leadership`); `--only-tagged` keeps only explicitly tagged content, and a tag set that matches nothing fails with a diagnostic instead of writing a coincidental artifact.
- Fix `file://` theme registry URLs on Windows: drive-letter paths and percent-escaped directory names now resolve, and the full workspace test suite runs in CI on Windows.
- Add overflow detection from frame inspection: pages whose content extends beyond the page edge print a warning naming the page.
- Enforce the formatter fixed point in CI: a job formats the Markdown examples with `cac fmt`, then asserts Prettier and markdownlint are no-ops over them.
- Every folder in `docs/examples/` is a project that a test checks and builds: `content-checking` shows `cac check` warnings and `--strict`, and `local-theme` builds before a theme is installed.
- Document every public type, function and constant in the library crates, and give each `unwrap` outside tests a message that names what makes it safe. The style and theme schemas now describe their enum values.
- Add the ten-minute first-theme tutorial (`docs/authoring/your-first-theme.md`) and the ordered improvement roadmap (`docs/development/improvement-roadmap.md`).
- Test that every `cac` command in `README.md` and `docs/authoring/` runs as shown, against a sample project with the repository's themes. This found that the getting-started page still used the removed `cac new --format`; it now shows `--input-format`.

### Command line

- Print the version with `-V` (and `--version`), the usual short flag.
- `cac build -o -` writes a single format to standard output (`--format html` or `--format pdf`) with status lines on stderr, instead of creating a folder named `-`.
- `cac check` prints diagnostics on stderr as `warning[CAC301] file:line: message`, leaving only `PASS` or `FAIL` on stdout, and no longer adds a second `error: CV checks failed` line.
- `cac check` warns when an open field looks like a field the entry or profile supports, with the line and a suggestion: `Company:`, `Organisation:` or `Organzation:` on a job gets a `CAC205` warning ending "did you mean `Organization:`?", and `Websit:` or `Tel:` in the header get `CAC102`. `--strict` fails on them. Open fields that look like nothing cac knows, and sections with a theme's own component, stay quiet.
- A section that uses `custom` because its heading names no component, like `## Work Experience`, is named when its entries carry a field `custom` lacks: the parse error says "which section `Work Experience` uses; name the component its entries need on the heading, like `## Work Experience {.experience}`", and a lone `Organization:` line that became text gets a `CAC105` warning from `cac check` saying the same. The component is chosen from the field, not the title.
- `cac theme init --no-input` never prompts and names the missing arguments instead, for scripts and CI.
- A missing theme names the folders that were searched and suggests `cac theme list` or `cac theme install <name>`; `theme remove` names the folder it checked.
- `cac theme search` marks a theme that needs a newer cac (`leaves (needs cac 0.4.0): …`) and notes on stderr that it won't install; `cac theme info` prints `REQUIRES cac 0.4.0 or newer`, and `theme install` of such a theme says to update cac or pick an unmarked theme.

## [0.3.0]

Released on 2026-09-12.

- Test WinGet installation, command discovery, PDF generation, and uninstall on Windows; use an explicit output directory when testing older releases.

- Add opt-in WinGet update PR automation for `voxvanhieu.code-a-cv`, with Windows release smoke tests and initial submission instructions.
- Rewrite the contribution guide as a first-PR quick start and document branch naming prefixes and issue/PR label usage.

- Automatically start npm publication and Homebrew formula PR creation after stable releases; support the first npm publish in CI with a temporary token.

- Add npm packaging for `npx @voxvanhieu/code-a-cv`, native macOS release archives
  for Apple Silicon and Intel, and a cross-platform tested npm publication workflow.

- Restore the PR check requiring contributions under `themes/` to exclude files outside that directory.

- Rename `cac fmt --check` to `--dry-run`; formatting now writes files by default, removing the need for `--write`. Stdin continues to produce stdout.

- Make `cac fmt` preserve the source type and Markdown style, support JSON/YAML/TOML, and resolve the project root from settings. YAML/TOML formatting may remove comments.

### Section metadata and theme extensibility

- Accept `Kind:` and `Id:` below Markdown section headings; Markdown conversion
  emits these readable fields while continuing to accept legacy annotations.
- Preserve theme-defined section kinds in Markdown, JSON, YAML, TOML, and the
  shared theme view. Unrecognized categories use custom entries and generic
  layouts; themes can specialize by kind or ID without rebuilding the CLI.
- Rust API: `SectionKind` now includes `Named(String)` and no longer implements
  `Copy`. Unknown valid section identifiers are accepted rather than rejected.

### Added

* Add explicit Markdown profile/entry fields, mixed entry kinds, repeated section titles, multiline prose, nested and ordered lists, labeled contacts, single event dates, and unknown date endpoints
* Add `cac fmt` with content-preserving output, default in-place writing and `--dry-run`, plus `cac check --explain`
* Document Markdown authoring and provide editor snippets and a richer shared-theme fixture

* Enriched the default CV used by `cac init` and `cac theme init` with full contacts, a summary, multiple roles, and detailed project, publication, skill, and advisory examples

* Added a shared theme contract with complete CV fields, structured linked contacts, reusable flow/table/label helpers, and shared classic composition at `/.cac/base.typ`
* Added `cac theme test --shared` with content, order, and link checks across a bundled reusable-theme corpus
* Added optional Markdown section annotations for explicit IDs and semantic kinds, including semantic export and line diagnostics

* Added `cac theme init`, `cac theme test`, and `cac theme pack` for scaffolding, validating, previewing, hashing, and reproducibly packaging project-local themes
* Added the `themeProject` project marker, settings validation, and protections for the active development theme

* Added configurable build artifact naming through the `naming` setting
* Restored `cac schema` to synchronize the project-local settings schema and validate `settings.json`
* Made `cac init` and `cac build` keep `.cac/settings.schema.json` synchronized with the running binary

### Fixed

* Preserve summaries, punctuation, entry metadata, tags, and kinds in Markdown conversion; reject unsupported content and lossy conversions before writing
* Render locations, project/publication URLs, and publication dates in HTML as well as PDF
* Reject silently discarded skill dates and publication ranges, and malformed or unsupported JSON Resume input fields

* Limit classic theme date columns to entry titles so descriptions and highlights use the full width below

* Preserve locations and standalone project/publication URLs in PDFs, and use complete fallback for mixed table sections
* Allow oversized shared entries to continue across pages

* Reject unsafe theme paths, symlinked development directories, and manifests that hash themselves
* Escape theme README metadata as literal text and verify the complete packaged file inventory
* Validate theme initialization arguments before prompting and protect dangling targets from writes
* Stage generated theme artifacts without rewriting sources and clean up temporary ZIPs on failure
* Require a selected theme in the settings schema when `themeProject` is present

### Changed

* Make missing contact details advisory; allow optional organizations and institutions to be omitted in all native formats
* Infer Markdown section kinds only from documented conventional titles; use an explicit section annotation for other titles previously matched by English substrings
* Preserve omitted JSON Resume period endpoints as unknown instead of inferring Present; reject JSON Resume exports that cannot preserve the complete CV
* Extend shared rich nodes with paragraphs, breaks, and lists, add prose entries, and project ordered entry content into description metadata; shared themes must pass the expanded corpus

* Remove theme version declarations and checks; themes use the shared CV data and styling contract, with defaults for omitted override dictionaries

* Renamed the `cac themes` command to `cac theme`
* Made generated settings reference `.cac/settings.schema.json` for editor validation and completion
* Grouped rendering settings under `page`, `typography`, `style`, `spacing`, and `pagination` while keeping `root` and `theme` at the top level
* Generate the project-local settings schema from the internal Rust model instead of tracking a standalone schema file
* Rename the default generated-document directory from `dist/` to `offering/`
* Move the runnable example projects under `docs/examples/`

## [0.2.0]

### Added

* Added standard input support to `build`, `check`, and `convert`
* Added explicit standard output support with `convert -o -`
* Added `cac init --format` with Markdown, YAML, JSON, and TOML output
* Added complete command help, examples, and input format selection
* Added layered Typst themes with an embedded `classic` design, validated `settings.json` overrides, and project and user theme directories
* Added a checksummed downloadable theme registry with `list`, `search`, `info`, `install`, and `remove` commands
* Added the downloadable `classic-blue` and `classic-left` themes

### Changed

* Made `check` print a final `PASS` or `FAIL`
* Made `cac init` create `settings.json` with the root CV and embedded `classic` theme selected
* Made `cac build` resolve an omitted input from the `root` settings property
* Split theme definitions into design tokens, semantic styles, and page configuration
* Reserved the system theme names `classic`, `base`, and `main` from installation
* Documented output replacement rules and exit statuses

### Removed

* Removed the `cac schema` command and JSON Schema generation
* Removed JSON from `cac build --format`; use `cac convert --to json` instead

## [0.1.1]

### Changed

* Made `cac` the package, binary, and command name
* Added source-building Homebrew tap publication before Homebrew Core eligibility

## [0.1.0]

### Added

* Five-crate `cac` workspace with a filesystem-free core model
* Markdown, YAML, JSON, TOML, and JSON Resume input
* Embedded Typst PDF/A-2b rendering and self-contained HTML rendering
* `init`, `build`, `check`, `convert`, `schema`, and `theme` commands
* Generated JSON Schema and deterministic PDF identifiers and timestamps
* Content checks for the seven planned source rules
* Cross-platform CI and `cargo-dist` release packaging for Linux, macOS, and Windows
* Homebrew Core source formula preparation workflow
* Equivalent example CVs for every supported input format and JSON Resume import
* MIT License

### Changed

* Replaced the initial release-action scaffold with the first usable `cac` milestone
* Expanded the quick start with installation, initialization, and build output details
