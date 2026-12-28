#!/usr/bin/env bash
# Set the version of the crates and the nix packages: bump-version.sh <new version>
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "usage: $0 <major.minor.patch>" >&2
  exit 1
fi

new="$1"
if [[ ! "$new" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "error: invalid version '$new' (expected major.minor.patch)" >&2
  exit 1
fi

old=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
if [[ -z "$old" ]]; then
  echo "error: could not read current version from Cargo.toml" >&2
  exit 1
fi
if [[ "$new" == "$old" ]]; then
  echo "error: new version '$new' equals current version" >&2
  exit 1
fi

old_re="${old//./\\.}"
sed -i "/^\[workspace.package\]/,/^\[/s/^version = \"$old_re\"/version = \"$new\"/" Cargo.toml
sed -i "s/version = \"$old_re\";/version = \"$new\";/" flake.nix
sed -i "s/^ritsuryo = \"$old_re\"/ritsuryo = \"$new\"/" crates/ritsuryo/README.md
sed -i "s/^Add the Rust library from crates\.io (\`$old_re\`):/Add the Rust library from crates.io (\`$new\`):/" README.md

for entry in \
  "Cargo.toml:version = \"$new\"" \
  "flake.nix:version = \"$new\";" \
  "README.md:crates.io (\`$new\`)" \
  "crates/ritsuryo/README.md:ritsuryo = \"$new\""; do
  file="${entry%%:*}"
  needle="${entry#*:}"
  if ! grep -Fq "$needle" "$file"; then
    echo "error: failed to update $file to $new" >&2
    exit 1
  fi
done

cargo update --workspace --offline >/dev/null 2>&1 || cargo update --workspace >/dev/null
echo "$old -> $new"
