# AGENTS.md

## Layout

- `lean/RitsuryoRs/Api.lean` defines the functions exported to Rust; its public definitions are
  the roots of the generated module. Helpers are `private` so that they are not exported.
- `crates/ritsuryo/src/generated/` is the output of `make generate` (`leanfran generate` configured
  by `leanfran.toml`). Do not edit it by hand; regenerate and commit it with the Lean change.
- `crates/ritsuryo` wraps the generated functions in a safe Rust API (`#![deny(unsafe_code)]`, with
  `unsafe` isolated to `mod generated`); `crates/ritsuryo-wasm` exposes them to JavaScript
  (`#![forbid(unsafe_code)]`); `web/` is the page, `web/worker.js` runs the WebAssembly module in a
  Web Worker, `web/form-logic.js` holds the DOM-independent form helpers, and `web/test.mjs` is the
  Node test.
- `scripts/check-versions.sh` enforces version synchronization across `Cargo.toml`, `flake.nix`,
  `README.md`, `crates/ritsuryo/README.md`, `crates/ritsuryo-wasm/Cargo.toml`, `leanfran`,
  `lean-toolchain`, `wasm-bindgen`, and `lean-ritsuryo` manifest revisions.

## Lean and Rust

Lean defines command dispatch, input validation, holiday lookup and statutory tax computation;
Rust handles API types, JSON conversion and WebAssembly integration. The dependency
`lean-ritsuryo` supplies the statutory specifications and proofs. The API theorems in
`lean/RitsuryoRs/Api.lean` state properties of the exported functions themselves:

- `invoke_invalid_output`: an output format other than `json`, `text` or `table` returns usage
  code 252.
- `invoke_unknown_command`: an unknown command rendered as JSON returns usage code 252.
- `invoke_unknown_subcommand`: an unknown subcommand of a known command rendered as JSON returns
  usage code 252.
- `invoke_params_not_object`: parameters that are JSON but not an object, `null` included, return
  usage code 252.
- `invoke_duplicate_key`: a parameter object that repeats a key returns usage code 252.
- `isHoliday_iff_mem_holidays`: a date is a holiday exactly when the exported list contains it.
- `holidayYearInRange_iff`: supported years are exactly 1955 through 2027, inclusive.
- `isHolidayChecked_ok_iff`: `isHolidayChecked` succeeds exactly for the dates that exist in 1955
  through 2027, with the value of `isHoliday`.
- `isHolidayChecked_error_code`: every failure of `isHolidayChecked` has code 254.
- `holidays_length`: conversion to API rows preserves the number of holiday entries.
- `holidays_entries`: conversion to API rows preserves each entry's month, day, name and typed
  `HolidayKind`.
- `incomeTax_bases`: each taxable base is a multiple of 1,000 yen at most the input and less
  than 1,000 yen below it.
- `incomeTax_ordinary_spec`: ordinary income tax agrees with the statutory progressive sum.
- `incomeTax_retirement_spec`: retirement income tax agrees with the statutory progressive sum.
- `incomeTax_timber_spec`: timber income tax agrees with the statutory five-part calculation.
- `incomeTax_surtax_and_totals`: `incomeTax` sums the ordinary, retirement and timber taxes;
  `reconstructionTax` and `defenseTax` match each year's statutory permille rates (0 and 0 through
  2012, 21 and 0 for 2013 through 2026, 11 and 10 for 2027 through 2047, 0 and 10 from 2048);
  `total` sums `incomeTax`, `reconstructionTax` and `defenseTax`; and `payable` rounds `total`
  down to 100 yen.
- `incomeTaxChecked_supported`: from the tax year 2015, `incomeTaxChecked` returns `incomeTax`.
- `incomeTaxChecked_unsupported`: before the tax year 2015, `incomeTaxChecked` returns code 254.

`invoke` limits each number of heirs to 1,000 with code 254, because the shares take one row per
heir. The private theorem `checkHeirCounts_spec` states that the check accepts exactly those counts.
`describe` publishes the limits of a parameter as `Minimum` and `Maximum` of its type; the test
`described_bounds_are_the_bounds_of_the_commands` checks them against `invoke`.

`audit/` is a separate Lake package requiring `../lean` and a pinned leanassay revision.
It audits `invoke`, `isHoliday`, `isHolidayChecked`, `holidayYearInRange`, `holidays`, `incomeTax`
and `incomeTaxChecked`, one module per function so that Lake runs them in parallel; `audit/Audit/Generators.lean` holds the shared
generators and instances. Its `packagesDir` is `lean/.lake/packages`, so both packages use one
build of `lean-ritsuryo`; build `lean/` first and don't run the two Lake builds concurrently.
The audit generates 32 mutants: 28 killed, 0 holes, 0 untested, 4 equivalent, 0 timed out
and 0 stillborn (failed elaboration or execution). Per function:

| Function | Mutants | Killed | Equivalent | Stillborn |
|---|---:|---:|---:|---:|
| `invoke` | 1 | 1 | 0 | 0 |
| `isHoliday` | 3 | 3 | 0 | 0 |
| `isHolidayChecked` | 9 | 9 | 0 | 0 |
| `holidayYearInRange` | 7 | 3 | 4 | 0 |
| `holidays` | 2 | 2 | 0 | 0 |
| `incomeTax` | 1 | 1 | 0 | 0 |
| `incomeTaxChecked` | 9 | 9 | 0 | 0 |

The 4 equivalent mutants in `holidayYearInRange` come from `-1` / `+1` perturbations of the two
`1` literals in `Holiday.inRange { year := year, month := 1, day := 1 }` (`(0, 1)`, `(2, 1)`,
`(1, 0)` and `(1, 2)`). Because `Holiday.inRange` inspects only `d.year`
(`Data.firstYear <= d.year && d.year <= Data.lastYear`), those four mutants produce identical
results for every `year`.

The income tax audit constrains all 11 fields of `Tax.Income.Result`: it projects the three upper
bounds from `incomeTax_bases`, checks the ordinary, retirement and timber tax specifications, and
derives `incomeTax`, `reconstructionTax`, `defenseTax`, `total` and `payable` from the public
`RitsuryoRs.Api` theorems. The default result has zero bases, so the other six base clauses
(non-excess and divisibility) hold for it; the library proves all nine base clauses.

The year generator samples 1951 through 2031, covering every supported year and both boundaries;
the natural-number generator mixes 0 through 32, amounts up to 50 million yen, and rounding,
tax-rate and tax-year boundaries (`2012`, `2013`, `2014`, `2015`, `2026`, `2027`, `2047`, `2048`).
The theorems quantify over all inputs; these generators control only the mutation audit. The audit derives
`Inhabited` and `DecidableEq` for the dependency's `Tax.Income.Result`, enabling a constant-result
mutant and output comparison. Equivalent means equal outputs on the inputs tried.

`describe` stays outside the audit: it serializes the fixed command and parameter metadata,
with no separate computational policy to specify beyond reproducing that table and its JSON
layout. `#assay RitsuryoRs.Api.describe` reports `no theorem mentions` and stops before
producing mutants. `crates/ritsuryo/tests/public_api.rs` snapshots `describe()` against
`tests/snapshots/describe.json`, and `web/test.mjs` parses its JSON and exercises form collection
for every subcommand through the built WebAssembly module.

`make audit` runs `lake -d audit build --wfail` and checks `audit/Audit/` with the same
leankeel policy in CI and the dev shell. Missing theorems, mutants that expose holes,
vacuous hypotheses and audit warnings fail the check. A mutant that times out does not, so compare
the counts above with the log after changing the audit. Add a useful theorem and an audit
module with each computational API function.

## Web UI Feature Map

`web/index.html`, `web/app.js`, `web/form-logic.js` and `web/style.css` implement these user-facing
states and interactions:

- URL state: the query parameters `command`, `subcommand` and `output` select the form on load.
  Changing one of them pushes a history entry, and going back or forward restores it; when only
  `output` differs, the entered values stay. Unknown names fall back to the first choice. The URL
  never holds form values.
- Holiday table range (`#holiday-range`, in the header): shows the first and last year of the holiday table.
- Command selection (`#command`): populates `#subcommand` with each name and its help, and resets parameters and result state.
- Subcommand selection (`#subcommand`): updates `#help`, rebuilds `#params` for the subcommand's
  parameter schema (`date`, `nat`, `decimal`, `enum`, `flag`, `enum-list`, `struct-list`), and
  updates the CLI preview (`#cli`).
- Parameter bounds: a parameter whose type has a `Minimum` or `Maximum` shows them in its help and
  rejects values outside them before the calculation.
- Input change reset: editing any field or switching the output format (`table`, `json`, `text`)
  hides a previous result or validation message, disables `#copy-result` with its explanatory
  `title`, restores the ready status text, and refreshes `#cli`.
- Calculation execution (`#form` submit / `#run`): validates fields (including 4-digit year checks
  and clearing required `enum-list` custom validity once checked), runs WebAssembly `invoke`, and
  renders either the formatted output with elapsed milliseconds or an error state (`.result.error`)
  with the CLI exit code. The module runs in a Web Worker (`worker.js`); `#run` stays disabled
  meanwhile, and editing a field cancels the calculation by replacing the worker.
- CLI copy (`#copy-cli`): copies `#cli` to the clipboard and reports success or fallback
  instructions in `#status`.
- `struct-list` row management: labels each row as a numbered group for screen readers, adds rows, removes rows while restoring focus, locks the last row's
  delete button with an explanatory `title` when the parameter is required, and omits blank rows
  from `#cli`.
- Result copy (`#copy-result`): enabled only while a successful result is visible; copies
  `#result` to the clipboard and reports success or fallback instructions in `#status`.
- Load failure state: displays a failure message in `#status` and keeps controls disabled if the
  WebAssembly bundle fails to load.

## Verification

`make` runs independent targets in parallel (4 jobs; `make -j<n>` or `JOBS=<n>` changes it).

- `nix develop --command make check`: treefmt check, `make check-versions`, Lean proofs
  (`lake -d lean build --wfail`), leankeel on `lean/RitsuryoRs.lean` and `lean/RitsuryoRs/` with
  all six rules set to `deny` in `leankeel.toml`, clippy for the host and for
  `wasm32-unknown-unknown` (in `target/lint`), `cargo test`, and the wasm module under node
  (`web/test.mjs`). `wasm-bindgen` and `wasm-opt` run only when the compiled module changes.
- `nix develop --command make check-versions`: verifies that package, `leanfran`, Lean toolchain,
  `wasm-bindgen` and `lean-ritsuryo` manifest revisions agree.
- `nix develop --command make audit`: the leanassay mutation audit and leankeel check on
  `audit/Audit/`.
- `nix develop --command make check-generated`: the Lean build (proofs included) and the
  generated Rust match the committed files with no untracked files under
  `crates/ritsuryo/src/generated/`. It rewrites those files, so run it on its own.
- `make check-holiday-range`: fails when the holiday table does not cover the year after the current
  one (`CURRENT_YEAR` overrides it). `holiday-table.yml` runs it every week; when it fails, follow a
  `lean-ritsuryo` commit with the new table.
- `nix develop --command make test-cli-parity`: builds the pinned native `ritsuryo` CLI and checks
  output and error parity against the WebAssembly module.
- `nix build .#web` (builds the static web assets and runs `web/test.mjs` in `checkPhase`) and
  `nix build` (`.#default`, the `static-web-server` wrapper serving `.#web`). Dependency crates, the
  Rust module, the `wasm-bindgen` and `wasm-opt` output, and the page are separate derivations, so
  an edit under `web/` does not compile Rust and an edit under `crates/` does not compile the
  dependencies.
- Rust tests belong in `crates/ritsuryo/tests/`: both libraries set `test = false`, because a unit
  test harness would compile the generated module a second time.
- CI (`ci.yml`) runs two jobs. `check` runs every `make check` target except `test-wasm`, then
  `make audit` and `make check-generated`; the audit is small enough to run on every push and pull
  request. `web` runs `nix build`, which includes `web/test.mjs`.
  CI caches the Nix store and the Lake builds; the release and deploy workflows build without them.
- UI changes: serve `dist/` (`make web-dist`) or `nix run`, exercise every item in the Web UI
  Feature Map above in a real browser, verify there is no horizontal overflow at 390px and 1440px
  viewport widths, and confirm 0 console or CSP errors.

## Release and deploy

- `gh workflow run release.yml --ref master -f version_bump=patch` (or `minor`, `major`) releases:
  the workflow bumps the version, checks version sync, runs crate tests and `cargo publish --dry-run`,
  pushes the version commit and the `v<version>` tag, publishes `ritsuryo` to crates.io, and
  creates the GitHub Release. Don't push release tags by hand.
- `gh workflow run deploy-pages.yml --ref master` builds `nix build .#web` and deploys it to
  GitHub Pages (https://conao3.github.io/rust-ritsuryo/) in the `github-pages` environment,
  which only `master` can deploy to. The workflow also runs after every successful `Release` run.

## Conventions

- Commit messages, comments and docs in English; the web page's text in Japanese.
- The Lean toolchain and the `leanfran` CLI come from the dev shell (nixpkgs `lean4` and the
  lean-leanfran flake), so the `.olean` files and the CLI agree.
