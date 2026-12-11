# CV folders and variants

[Usage guide](README.md)

A CV can live in one file or be split into one file per section. A folder
beside the CV is a variant: a version of the CV for a job, a language or a
length, holding only the files it changes.

```text
my-cv/
├── cv.md                 the main CV: header, summary, and {{placeholders}}
├── experience.md         ## Experience {.experience}
├── skills.md             ## Skills {.skills}
├── backend/              variant `backend`
│   ├── skills.md         replaces skills.md
│   ├── talks.md          adds a section
│   └── senior/           variant `backend/senior`, on top of backend
│       └── cv.md         changes front matter, drops or orders sections
└── vi/                   variant `vi`
    ├── cv.md             a Vietnamese header and summary
    └── experience.md
```

## Section files

A Markdown file beside the CV whose name is a section id (lowercase letters,
digits and hyphens) holds that section. It starts with the section's `##`
heading, and the file name is the section's id:

```markdown
## Experience {.experience}

### Engineer, Analytical Engines
Period: 2020-01–Present
```

A line that is only `{{experience}}` in the main CV places the file there.
Files no line places go after the CV's own sections, in file name order,
and `cac check` notes each one. The
main CV can keep some sections inline and others in files; one section in
both places is an error.

Files that are not sections stay out: a name starting with `_` (`_notes.md`),
a name that is not an id (`README.md`), or a file whose first heading is a
`#` name, which is another whole CV.

`cac split` moves the sections written in the CV into their own files and
leaves a `{{id}}` line in each one's place; `cac split experience` moves one.
It checks that the CV reads the same afterwards and changes nothing if it
would not. `cac split --dry-run` lists what it would write.

## Variants

A sub-folder of the CV folder is a variant, named for the folder. Nested
folders are variants of their parent: `backend/senior` applies `backend`,
then its own files. In a variant folder:

- A section file replaces the section with the same id, whether the main CV
  has it in a file or inline, in the same place. A new id adds a section.
- A file with the main CV's name (`cv.md`) changes the header key by key:
  `email: backend@example.com` in its front matter replaces the main CV's
  email, whether the main CV sets it in front matter or as an `Email:` line
  under the name, and `email:` with no value removes it. If the file has a
  body, that body replaces the main CV's whole body, from its `# Name`
  heading on, with its own `{{placeholders}}`.
- Front matter can also shape the result:

  ```yaml
  ---
  headline: Backend engineer
  drop: [education]          # remove sections by id
  order: [skills, projects]  # these first; the rest follow, and cac check notes them
  tags: [backend]            # keep shared content and content tagged backend
  ---
  ```

  `drop` adds up through nested variants, and a deeper variant's file for a
  dropped section brings it back; a file beside the `drop` that names it is
  an error. `order` and `tags` come from the deepest variant that sets them,
  and `order` skips sections that `drop` or `tags` removed. A `tags` list
  that nothing in the CV carries is an error, as with `cac build --tags`.
- `locale: vi` sets how dates read (`Tháng Một 2023 – Nay`) and the page
  language, for this variant and the variants inside it. It overrides
  `style.locale` in `.cac/settings.json`, which sets it for every CV
  that declares none.

Folders named `dist` or `assets`, folders starting with `_` or `.`, and
folders with no Markdown files are not variants.

## Build variants

```sh
cac variants                 # list the variants and the files each holds
cac build backend            # dist/cv-backend.pdf
cac build backend/senior     # dist/cv-backend-senior.pdf
cac build --all              # the main CV and every variant
cac check backend/senior
```

The variant can also be given as a path, so `cac build senior` works inside
`backend/`. Errors in any file name that file and line. `--tags` still works
on top of a variant and adds the tags to the artifact name.
