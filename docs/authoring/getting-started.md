# Starting a CV

[Usage guide](README.md)

Run `cac new my-cv` to create a project folder with a short Markdown starter and
`.cac/settings.json`, or `cac new` to start one in the current folder. Replace the
fictional Ada Lovelace content with your own facts.
See [FieldMark](fieldmark.md) for the writing rules.

## Structured sources

Choose one of these commands:

```sh
cac new my-cv --format json
cac new my-cv --format yaml
cac new my-cv --format toml
```

Each creates a starter in the selected format and configures it as the project
root. Use named fields in structured sources; rich-text values support the same
inline formatting as FieldMark.

## Import JSON Resume

```sh
cac new my-cv --from resume.json
```

This imports the supported JSON Resume subset into a new project. Supported
sections are basics, work, education, and skills. Unsupported fields produce an
error rather than disappearing. See [conversion](conversion.md) for limitations.

## Next steps

Run `cac check`, then `cac build`, anywhere inside the project.
Optional formatting uses `cac fmt` to write the project source or
`cac fmt --dry-run` to check it without writing. See
[checking and formatting](checking-and-formatting.md) and [building](building.md).
