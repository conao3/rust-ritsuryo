<p align="center">
  <img src="docs/assets/banner.png" alt="ritsuryo: Japanese statutory periods and taxes for Rust and the browser, compiled from proved Lean 4 code" width="880">
</p>

<p align="center"><strong>Proved Japanese statutory computation, in Rust and the browser</strong></p>

<p align="center">
  <a href="https://crates.io/crates/ritsuryo"><img src="https://img.shields.io/crates/v/ritsuryo" alt="crates.io"></a>
  <a href="https://github.com/conao3/rust-ritsuryo/actions/workflows/ci.yml"><img src="https://github.com/conao3/rust-ritsuryo/actions/workflows/ci.yml/badge.svg?branch=master" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/conao3/rust-ritsuryo" alt="License: Apache-2.0"></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Rust-edition%202024-orange" alt="Rust edition 2024"></a>
  <a href="lean/lean-toolchain"><img src="https://img.shields.io/badge/Lean-v4.35.0-blue" alt="Lean v4.35.0"></a>
  <a href="https://github.com/conao3/rust-ritsuryo/stargazers"><img src="https://img.shields.io/github/stars/conao3/rust-ritsuryo?style=flat" alt="GitHub stars"></a>
</p>

<p align="center">
  <a href="https://conao3.github.io/rust-ritsuryo/">Web page</a> |
  <a href="https://crates.io/crates/ritsuryo">crates.io</a> |
  <a href="#use">Use</a> |
  <a href="#layout">Layout</a> |
  <a href="#development">Development</a> |
  <a href="https://github.com/conao3/lean-ritsuryo">lean-ritsuryo</a>
</p>

# ritsuryo

rust-ritsuryo computes Japanese statutory periods and taxes in Rust and in the browser. The code
comes from the Lean 4 library [lean-ritsuryo](https://github.com/conao3/lean-ritsuryo), which
proves that its functions compute what the provisions say.
[leanfran](https://github.com/conao3/lean-leanfran) compiles that Lean code to Rust, and the Rust compiles
to WebAssembly. You run the same proved code as a Rust crate or in a web page, without Lean or a
server.

The name comes from *ritsuryo* (律令), Japan's first codified legal system (*ritsu* for penal
law, *ryo* for administrative and civil rules), carried over from `lean-ritsuryo`.

## Use

### In the browser

Open https://conao3.github.io/rust-ritsuryo/. The page builds a form for each subcommand and
computes in WebAssembly on your machine. The form accepts whole yen without rounding them to
JavaScript's number range and shows the supported range of each bounded parameter. Use the copy
buttons to copy the successful result in the selected format or the equivalent CLI command, which
includes the output format and explicit on/off flags. The URL keeps the selected command,
subcommand and output format, so you can bookmark or share a form; it never contains the values
you enter.

To serve the page yourself:

```
nix run github:conao3/rust-ritsuryo   # serves the web page on http://localhost:8080 (PORT to change)
```

The screenshots show the page in its light theme with made-up inputs.

Income tax on a taxable income, as a table:

![The web page computing income tax for 2025 on 5,000,000 yen, with the result as a table](images/income-tax.png)

Consumption tax of a qualified invoice with a standard-rate item and a reduced-rate item:

![The web page computing the consumption tax of an invoice with two items at different rates](images/invoice-tax.png)

The deadline for an appeal, rolled over past national holidays, as JSON:

![The web page computing an appeal deadline that moves past national holidays, with the result as JSON](images/appeal-deadline.png)

### From Rust

```toml
[dependencies]
ritsuryo = "0.1.2"
```

```rust
let out = ritsuryo::invoke(
    "income-tax",
    "compute-tax",
    &serde_json::json!({"TaxYear": 2025, "TaxableIncome": 5_000_000}),
)?;
assert_eq!(out["Result"]["Payable"], 584_500);
```

`invoke` takes the CLI's parameters, with names in PascalCase (`--taxable-income` is
`TaxableIncome`). A failure carries the CLI's exit code: 252 for a wrong command or parameter, 254
for an input outside the range the computation handles, 255 otherwise. Parameter JSON is limited to
256 KiB with numbers of at most 1,000 digits, and each number of heirs to 1,000. JSON results
preserve integers even above the range of a Rust `u64`; use the JSON number's string representation
when the value does not fit in a primitive type.

The crate enables the `arbitrary_precision` feature of `serde_json`, which Cargo then enables for
every crate in your build. The crate's [README](crates/ritsuryo/README.md) describes the effect,
and covers `Output`, `Error`, and the typed modules `holiday` and `income_tax`.

### From JavaScript

`nix build .#web` puts the WebAssembly module, its JavaScript binding and its TypeScript
declarations (`ritsuryo_wasm.d.ts`) in `result/pkg/`.

```js
import init, { holidays, incomeTax, invoke } from "./pkg/ritsuryo_wasm.js";

await init();
invoke("income-tax", "compute-tax", '{"TaxYear":2025,"TaxableIncome":5000000}', "json");
incomeTax(2025, 5000000n, 0n, 0n).payable; // 584500n
holidays(2026)[0]; // { month: 1, day: 1, name: "元日", kind: "national" }
```

| Function | Result |
| --- | --- |
| `invoke(command, subcommand, paramsJson, output)` | The output of the subcommand as `json`, `text` or `table`. |
| `describe()` | The command table as JSON text. |
| `yearInRange(year)` | Whether the holiday table covers the year. |
| `isHoliday(year, month, day)` | Whether the day is a holiday; `false` for invalid dates and unsupported years. |
| `tryIsHoliday(year, month, day)` | Like `isHoliday`, but throws for invalid dates and unsupported years. |
| `holidays(year)` | The holidays of the year; empty for unsupported years. |
| `incomeTax(year, ordinary, retirement, timber)` | The income tax for a tax year from 2015, with amounts as `BigInt`. |

A failed call throws an `Error` with the name `RitsuryoError` and the CLI's exit code in `code`.

## Layout

| Path | Contents |
| --- | --- |
| `crates/ritsuryo` | The crate `ritsuryo`. `invoke` and `invoke_rendered` run any subcommand of the `ritsuryo` CLI on JSON parameters; `holiday` and `income_tax` call the library functions with Rust types. |
| `crates/ritsuryo-wasm` | The crate for JavaScript (wasm-bindgen), with TypeScript declarations: `invoke`, `describe`, `yearInRange`, `isHoliday`, `tryIsHoliday`, `holidays`, `incomeTax`. |
| `web/` | A page that builds a form for every subcommand from the command table and computes in WebAssembly in a Web Worker (`worker.js`; `form-logic.js` holds pure form helpers, tested by `test.mjs`). |
| `lean/` | The Lean package that requires lean-ritsuryo (pinned to a commit) and defines the exported functions and API theorems (`RitsuryoRs/Api.lean`). |
| `audit/` | A separate Lake package that runs `leanassay` mutation audits against the public Lean API theorems (`audit/Audit/`). |
| `scripts/` | Version management and synchronization checks (`bump-version.sh`, `check-versions.sh`). |
| `docs/` | Documentation assets (`docs/assets/banner.png`). |
| `images/` | Screenshots of the web page used in this README. |

`make generate` writes `crates/ritsuryo/src/generated/` from the Lean package, and the repository
commits that output, so you build the crates with cargo alone.

## Development

```
nix develop
make check            # format, version sync, Lean proofs, leankeel, clippy, tests, wasm under node
make check-versions   # verify package, leanfran, Lean toolchain, wasm-bindgen and manifest versions
make audit            # leanassay mutation audit and leankeel check on audit/Audit/
make generate         # build the Lean package (proofs included) and regenerate the Rust
make check-generated  # generate, then fail if tracked or untracked generated files differ
make test-cli-parity  # build the pinned native Lean CLI and compare outputs with WebAssembly
make check-holiday-range  # fail if the holiday table does not cover next year
make web-dist         # the web page in dist/ (nix build .#web builds and checks the same)
```

`make` runs independent targets in parallel; set the number of jobs with `make -j<n>`.

`make check` runs `make check-versions` and `make prove` in CI and the dev shell. `make prove`
builds the Lean API with `--wfail` and runs [leankeel](https://github.com/conao3/rust-leankeel) on
`lean/RitsuryoRs.lean` and `lean/RitsuryoRs/`. The six rules in `leankeel.toml`
forbid proof holes, custom or nonstandard axioms, unsafe declarations, external
declarations and `implemented_by` overrides.

`make audit` runs [leanassay](https://github.com/conao3/lean-leanassay) on the public Lean APIs
to check that their theorems reject broken implementations. The audit is small enough that CI runs
it on every push to `master` and every pull request, with `--wfail`, and checks the audit modules
under `audit/Audit/` with the same leankeel policy.
The audited properties and the serialization-only exception are listed in [AGENTS.md](AGENTS.md).

`make test-cli-parity` builds the native `ritsuryo` executable from the pinned dependency under
`lean/.lake/packages/ritsuryo` and runs `web/test.mjs` with `REQUIRE_CLI=1` to verify that
WebAssembly and native CLI outputs and exit codes match across commands.

The `Holiday table` workflow runs `make check-holiday-range` every week. It fails when the embedded
holiday table does not cover the next year, that is, when it is time to follow a `lean-ritsuryo`
commit with the Cabinet Office's new table.

To follow a new `lean-ritsuryo` commit, update `rev` in `lean/lakefile.toml`, run
`lake -d lean update` and `lake -d audit update` so both manifests stay synchronized, regenerate
the Rust code with `make generate` (updating `crates/ritsuryo/tests/snapshots/describe.json` if
the command table changed), and verify with `make audit` and `make check`.

## Release

```
gh workflow run release.yml --ref master -f version_bump=patch
```

The `Release` workflow bumps the version with `scripts/bump-version.sh`, verifies version sync, crate tests and `cargo publish --dry-run`, pushes the version commit and the `v<version>` tag, publishes `ritsuryo` to crates.io with trusted publishing, and creates the GitHub Release. Choose `minor` or `major` for a larger bump.

To publish the web page, manually run the `Deploy Pages` workflow from the default branch.

## License

Apache-2.0. See [LICENSE](LICENSE).
