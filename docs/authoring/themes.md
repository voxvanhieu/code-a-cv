# Using themes

[Usage guide](README.md)

The embedded `classic` theme works immediately. Discover and install another:

```sh
cac theme list
cac theme search blue
cac theme install classic-blue --local
```

A theme marked `needs cac 0.4.0` in the search results needs a newer cac than
the one you run; update cac before installing it.

`--local` installs into this project's `.cac/themes/`. Omit it to install for
all your projects. Then switch the project to it:

```sh
cac theme use classic-blue
```

`cac theme use` checks that the theme can be found (in the project, in your
user folder, or built in) and writes its name to `.cac/settings.json`,
keeping your other settings. Run `cac build` to render the PDF.

## Components

A section names the component it uses: `## Kinh nghiệm {.experience}`. The
native components (`experience`, `education`, `projects`, `publications`,
`skills`, `languages`, `references`, `custom`) work with every theme. A theme
can add its own, which a CV uses with a fallback for other themes:

```markdown
## Results {.metrics .custom}

### Latency
Value: 40%
Label: lower p99
```

Under a theme component, every `Key: value` line of an entry is a field the
theme reads. With a theme that has no `metrics` component, the section renders
as the first fallback the theme has, here `custom`. `cac check` says when that
happens, and when an entry has a field the component does not read.

To create a theme, follow the [theme contribution guide](../../themes/README.md).
Its implementation must follow the [shared theme contract](../development/shared-theme-contract.md).
