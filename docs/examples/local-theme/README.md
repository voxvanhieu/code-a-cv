# Local themes

This project builds with the embedded `classic` theme until you install
another one:

```sh
cac build
```

List the embedded and already installed themes:

```sh
cac theme list
```

Search all downloadable themes, or filter them with a word such as `blue`:

```sh
cac theme search
cac theme search blue
```

Inspect a theme before downloading it:

```sh
cac theme info classic-blue
```

Download a theme into this project:

```sh
cac theme install classic-blue --local
```

The `--local` option installs it under `.cac/themes/`. Make it the project's
theme and build again:

```sh
cac theme use classic-blue
cac build
```

`cac theme use` checks that the theme can be found before it changes
`.cac/settings.json`.
