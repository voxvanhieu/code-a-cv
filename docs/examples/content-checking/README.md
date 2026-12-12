# Content checking

This CV parses and builds, but some of its highlights are weak on purpose.
`cac check` reports them as warnings and still passes:

```console
$ cac check
warning[CAC201] Ada_Lovelace.md:10: add a number, percentage, or duration when the result is measurable
warning[CAC202] Ada_Lovelace.md:10: open with a specific action verb
warning[CAC201] Ada_Lovelace.md:17: add a number, percentage, or duration when the result is measurable
PASS
```

Each warning names the file and the line of the entry it is about. With
`--strict`, any warning fails the check (exit status 1), which suits a CI job
or a pre-commit hook:

```console
$ cac check --strict
...
FAIL
```

A parse error, such as a date `cac` cannot read, stops `cac check` and
`cac build` with the file and line instead.

Rewrite the flagged highlights, for example "Owned the release process for 6
services, shipping 40 releases a year", and `cac check --strict` passes.
