#!/usr/bin/env bash
# The theme contribution rule, shared by CI and scripts/ci-local.sh.
#
# Usage: scripts/check-theme-contribution.sh BASE HEAD
#
# A change that touches themes/ must touch nothing else. Prints `code=true`
# when the change holds files that need the Rust jobs, `code=false`
# otherwise, and exits 1 when themes/ is mixed with other files.
set -euo pipefail

if [[ $# -ne 2 ]]; then
  echo "usage: $0 BASE HEAD" >&2
  exit 2
fi

mapfile -d '' changed_paths < <(
  git diff --name-only --no-renames -z "$1" "$2"
)

code=false
themes_changed=false
themes_only=true
theme_paths=()

for path in "${changed_paths[@]}"; do
  if [[ "${path}" = themes/* ]]; then
    themes_changed=true
    theme_paths+=("${path}")
  else
    themes_only=false
  fi

  case "${path}" in
    Cargo.lock | Cargo.toml | dist-workspace.toml | CHANGELOG.md | \
      crates/* | themes/* | docs/examples/customized-layout/* | scripts/* | .cargo/* | .github/workflows/* | rust-toolchain* | \
      docs/examples/** | package.json | package-lock.json | .markdownlint.jsonc)
      code=true
      ;;
  esac
done

if [[ "${themes_changed}" = "true" && "${themes_only}" != "true" ]]; then
  echo "Theme changes must not include files outside themes/." >&2
  printf '  changed under themes/: %s\n' "${theme_paths[@]}" >&2
  echo "Move the themes/ changes to their own pull request." >&2
  exit 1
fi
if [[ "${themes_changed}" = "true" ]]; then
  echo "Theme-only contribution accepted. Theme validation runs in workspace tests." >&2
else
  echo "No theme contribution in this change." >&2
fi

echo "code=${code}"
