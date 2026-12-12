# Examples

Each directory is a self-contained Code a CV project. Change into a project
directory before running its commands so `cac` can find the project's
`.cac/settings.json` and write its output to that project's `dist/` directory.
Running `cac build` also creates or refreshes `.cac/settings.schema.json`, which
is referenced by each project's `.cac/settings.json`.

PDF results are committed in each example's `dist/` directory
so they can be inspected without building the project locally.

| Project | PDF result | Purpose | Commands |
|---|---|---|---|
| [`basic-markdown`](basic-markdown/) | [`Ada_Lovelace_BasicMarkdown.pdf`](basic-markdown/dist/Ada_Lovelace_BasicMarkdown.pdf) | The recommended starting point: author a CV in Markdown and render it with the embedded `classic` theme. | `cd basic-markdown`<br>`cac check`<br>`cac build` |
| [`structured-formats`](structured-formats/) | [`Ada_Lovelace_StructuredFormats.pdf`](structured-formats/dist/Ada_Lovelace_StructuredFormats.pdf) | Keep the same complete CV in YAML, JSON, and TOML. YAML is the configured root; the other sources can be selected explicitly. | `cd structured-formats`<br>`cac build`<br>`cac build cv.json`<br>`cac build cv.toml` |
| [`json-resume-import`](json-resume-import/) | [`Ada_Lovelace_JsonResumeImport.pdf`](json-resume-import/dist/Ada_Lovelace_JsonResumeImport.pdf) | Import an existing JSON Resume document into a regular Markdown-based `cac` project. | `cd json-resume-import`<br>`cac build`<br>`cac build resume.json --input-format jsonresume` |
| [`format-conversion`](format-conversion/) | [`Ada_Lovelace_FormatConversion.pdf`](format-conversion/dist/Ada_Lovelace_FormatConversion.pdf) | Convert a YAML CV to Markdown, then build the converted document. | `cd format-conversion`<br>`cac convert cv.yaml --format markdown -o Ada_Lovelace.md`<br>`cac build` |
| [`customized-layout`](customized-layout/) | [`Ada_Lovelace_CustomizedLayout.pdf`](customized-layout/dist/Ada_Lovelace_CustomizedLayout.pdf) | Render each section with a table suited to its content using a project-local theme. | `cd customized-layout`<br>`cac build` |
| [`local-theme`](local-theme/) | [`Ada_Lovelace_LocalTheme.pdf`](local-theme/dist/Ada_Lovelace_LocalTheme.pdf) | Find and download themes into a project's `.cac/themes` directory, then switch the project to one. | `cd local-theme`<br>`cac theme list`<br>`cac theme search`<br>`cac theme install THEME --local`<br>`cac theme use THEME` |
| [`content-checking`](content-checking/) | [`Ada_Lovelace_ContentChecking.pdf`](content-checking/dist/Ada_Lovelace_ContentChecking.pdf) | See content warnings with `cac check`, and fail on them with `--strict`. | `cd content-checking`<br>`cac check`<br>`cac check --strict` |
| [`job-specific-cv`](job-specific-cv/) | [`Ada_Lovelace_JobSpecific-backend.pdf`](job-specific-cv/dist/Ada_Lovelace_JobSpecific-backend.pdf) | Build job-specific variants from one tagged source with `--tags`; the artifact is named after the variant. | `cd job-specific-cv`<br>`cac build --tags backend`<br>`cac build --tags frontend`<br>`cac build --tags backend,leadership` |
| [`complete-cv`](complete-cv/) | [`Ada_Lovelace_CompleteCV.pdf`](complete-cv/dist/Ada_Lovelace_CompleteCV.pdf) | Exercise a long, complex Markdown CV with every supported section and entry shape. | `cd complete-cv`<br>`cac check`<br>`cac build --format pdf,html` |
| [`theme-defined-sections`](theme-defined-sections/) | [`cv.pdf`](theme-defined-sections/dist/cv.pdf) | Keep section categories such as `certifications` and `consulting` that a theme can lay out by kind or id. | `cd theme-defined-sections`<br>`cac build --format pdf,html` |

## Build every example

From the repository root, use the local development binary:

```sh
(cd docs/examples/basic-markdown && cargo run -p cac -- build)
(cd docs/examples/structured-formats && cargo run -p cac -- build)
(cd docs/examples/json-resume-import && cargo run -p cac -- build)
(cd docs/examples/format-conversion && cargo run -p cac -- build)
(cd docs/examples/customized-layout && cargo run -p cac -- build)
(cd docs/examples/local-theme && cargo run -p cac -- build)
(cd docs/examples/content-checking && cargo run -p cac -- build)
(cd docs/examples/job-specific-cv && cargo run -p cac -- build --tags backend)
(cd docs/examples/complete-cv && cargo run -p cac -- build --format pdf,html)
(cd docs/examples/theme-defined-sections && cargo run -p cac -- build --format pdf,html)
```

With an installed `cac` binary, replace `cargo run -p cac --` with `cac`.

The three files in `structured-formats` intentionally describe the same CV.
This lets codec tests verify that all native structured formats produce the
same document while keeping them together as one example use case.

The `json-resume-import/Ada_Lovelace.md` file is the imported result committed for easy
inspection. To repeat the import without overwriting the example, run this in
an empty directory:

```sh
cac new --from ../path/to/resume.json
```
