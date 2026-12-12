#!/usr/bin/env bash
# Run the CI checks locally before pushing.
#
# Usage: scripts/ci-local.sh [--base REF] [--quick]
#
#   --base REF  The branch the pull request goes into, for the theme
#               contribution check (default: origin/main).
#   --quick     Skip the release-resolution and formatter scripts.
#
# Mirrors .github/workflows/ci.yaml on this machine: the theme contribution
# check, rustfmt, the release-resolution script, the tests, clippy with
# -D warnings, and the formatter fixed point. Set CAC_CI_TARGETS to a
# space-separated list of extra targets, like `x86_64-pc-windows-msvc`, to
# run clippy for them too; that needs the target's standard library and a C
# toolchain for it. The Windows, macOS and release-packaging jobs still run
# only in CI, so code under cfg(windows) or paths with `\` are checked there.
set -euo pipefail

cd "$(dirname "$0")/.."

base=origin/main
quick=false
while [[ $# -gt 0 ]]; do
  case "$1" in
    --base)
      base="$2"
      shift 2
      ;;
    --quick)
      quick=true
      shift
      ;;
    -h | --help)
      sed -n '2,16p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "unknown option: $1 (see --help)" >&2
      exit 2
      ;;
  esac
done

failed=()
step() {
  local name="$1"
  shift
  echo
  echo "==> ${name}"
  if "$@"; then
    echo "ok    ${name}"
  else
    echo "fail  ${name}"
    failed+=("${name}")
  fi
}

if git rev-parse --verify --quiet "${base}" >/dev/null; then
  step "theme contribution check against ${base}" \
    bash scripts/check-theme-contribution.sh "$(git merge-base "${base}" HEAD)" HEAD
else
  echo "skip  theme contribution check: no ${base}; fetch it or pass --base"
fi
step "cargo fmt --check" cargo fmt --all --check
if [[ "${quick}" != "true" ]]; then
  step "release resolution" bash scripts/tests/test_release_resolution.sh
fi
step "cargo test" cargo test --workspace --all-features --locked
step "cargo clippy" cargo clippy --workspace --all-features --all-targets --locked -- -D warnings
for target in ${CAC_CI_TARGETS:-}; do
  step "cargo clippy --target ${target}" \
    cargo clippy --workspace --all-features --all-targets --locked --target "${target}" -- -D warnings
done
if [[ "${quick}" != "true" ]]; then
  if [[ -d node_modules ]]; then
    step "formatter fixed point" bash scripts/tests/test_formatter_fixed_point.sh
  else
    step "formatter fixed point (cac fmt only)" \
      env CAC_FMT_ONLY=1 bash scripts/tests/test_formatter_fixed_point.sh
    echo "note  Prettier and markdownlint skipped: run \`npm ci\` once to install their pinned versions"
  fi
fi

echo
if [[ ${#failed[@]} -eq 0 ]]; then
  echo "PASS"
else
  echo "FAIL: ${failed[*]}"
  exit 1
fi
