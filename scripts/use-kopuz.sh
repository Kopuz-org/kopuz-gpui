#!/usr/bin/env bash
# Usage: use-kopuz.sh <kopuz checkout>. Builds this repo against that kopuz checkout instead of the kopuz
# master its manifests name, by writing .cargo/config.toml (gitignored) with a [patch] for every kopuz-*
# crate there. The kopuz release runs it with its own checkout, so the app ships against the same daemon
# contract it is released with. `use-kopuz.sh --clear` goes back to kopuz master.
set -euo pipefail

repo=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
config="$repo/.cargo/config.toml"

if [[ "${1:-}" == --clear ]]; then
  rm -f "$config"
  exit 0
fi
kopuz=$(CDPATH='' cd -- "${1:?usage: use-kopuz.sh <kopuz checkout> | --clear}" && pwd)
[[ -d "$kopuz/shared/api" ]] || { echo "use-kopuz.sh: $kopuz is not a kopuz checkout" >&2; exit 1; }

mkdir -p "$repo/.cargo"
{
  echo "# Written by scripts/use-kopuz.sh: kopuz's crates from $kopuz."
  echo '[patch."https://github.com/Kopuz-org/kopuz"]'
  for manifest in "$kopuz"/shared/*/Cargo.toml "$kopuz"/daemon/*/Cargo.toml "$kopuz"/apps/common/*/Cargo.toml; do
    name=$(sed -n 's/^name = "\(kopuz-[^"]*\)"$/\1/p' "$manifest" | head -n 1)
    [[ -n "$name" ]] && echo "$name = { path = \"$(dirname -- "$manifest")\" }"
  done
} >"$config"
echo "use-kopuz.sh: building against $kopuz"
