#!/usr/bin/env bash
# Verify that toolchain, code generator, manifest and package versions agree across files.
set -euo pipefail

fail() {
  echo "check-versions: $*" >&2
  exit 1
}

assert_eq() {
  local label="$1"
  local left_name="$2"
  local left_val="$3"
  local right_name="$4"
  local right_val="$5"
  if [[ -z "$left_val" ]]; then
    fail "$label: could not extract $left_name"
  fi
  if [[ -z "$right_val" ]]; then
    fail "$label: could not extract $right_name"
  fi
  if [[ "$left_val" != "$right_val" ]]; then
    fail "$label mismatch: $left_name=$left_val != $right_name=$right_val"
  fi
}

# 1. Workspace / Nix / README package version sync.
cargo_pkg_ver=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\([^"]*\)".*/\1/p' Cargo.toml)
flake_pkg_ver=$(sed -n 's/^[[:space:]]*version = "\([^"]*\)";.*/\1/p' flake.nix)
readme_pkg_ver=$(sed -n 's/^Add the Rust library from crates\.io (`\([^`]*\)`):$/\1/p' README.md)
crate_readme_ver=$(sed -n 's/^ritsuryo = "\([^"]*\)".*/\1/p' crates/ritsuryo/README.md)
assert_eq "package version" "Cargo.toml" "$cargo_pkg_ver" "flake.nix" "$flake_pkg_ver"
assert_eq "package version" "Cargo.toml" "$cargo_pkg_ver" "README.md" "$readme_pkg_ver"
assert_eq "package version" "Cargo.toml" "$cargo_pkg_ver" "crates/ritsuryo/README.md" "$crate_readme_ver"

# 2. leanfran runtime crate vs leanfran CLI generator version.
cargo_leanfran=$(sed -n 's/^leanfran = { version = "\([^"]*\)".*/\1/p' Cargo.toml)
cli_leanfran=$(leanfran --version | sed -n 's/^leanfran \([0-9][0-9.]*\).*/\1/p')
assert_eq "leanfran" "Cargo.toml" "$cargo_leanfran" "leanfran --version" "$cli_leanfran"

# 3. Lean toolchain files, active lean binary and README badge.
lean_tc=$(sed -n 's#^leanprover/lean4:v\([0-9][0-9.]*\)$#\1#p' lean/lean-toolchain)
audit_tc=$(sed -n 's#^leanprover/lean4:v\([0-9][0-9.]*\)$#\1#p' audit/lean-toolchain)
cli_lean=$(lean --version | head -n 1 | sed -n 's/.*version \([0-9][0-9.]*\).*/\1/p')
readme_lean=$(sed -n 's/.*badge\/Lean-v\([0-9][0-9.]*\)-.*/\1/p' README.md)
assert_eq "Lean toolchain" "lean/lean-toolchain" "$lean_tc" "audit/lean-toolchain" "$audit_tc"
assert_eq "Lean toolchain" "lean/lean-toolchain" "$lean_tc" "lean --version" "$cli_lean"
assert_eq "Lean toolchain" "lean/lean-toolchain" "$lean_tc" "README.md badge" "$readme_lean"

# 4. wasm-bindgen crate pin vs wasm-bindgen CLI version.
cargo_wbg=$(sed -n 's/^wasm-bindgen = "=\([0-9][0-9.]*\)".*/\1/p' crates/ritsuryo-wasm/Cargo.toml)
cli_wbg=$(wasm-bindgen --version | sed -n 's/^wasm-bindgen \([0-9][0-9.]*\).*/\1/p')
assert_eq "wasm-bindgen" "crates/ritsuryo-wasm/Cargo.toml" "$cargo_wbg" "wasm-bindgen --version" "$cli_wbg"

# 5. Pinned lean-ritsuryo revision across lakefile and both lake manifests.
lakefile_rev=$(sed -n '/name = "ritsuryo"/,/^$/s/^rev = "\([0-9a-f]*\)".*/\1/p' lean/lakefile.toml)
lean_manifest_rev=$(sed -n '/lean-ritsuryo/,/"name": "ritsuryo"/s/.*"rev": "\([0-9a-f]*\)".*/\1/p' lean/lake-manifest.json)
audit_manifest_rev=$(sed -n '/lean-ritsuryo/,/"name": "ritsuryo"/s/.*"rev": "\([0-9a-f]*\)".*/\1/p' audit/lake-manifest.json)
assert_eq "lean-ritsuryo rev" "lean/lakefile.toml" "$lakefile_rev" "lean/lake-manifest.json" "$lean_manifest_rev"
assert_eq "lean-ritsuryo rev" "lean/lake-manifest.json" "$lean_manifest_rev" "audit/lake-manifest.json" "$audit_manifest_rev"
