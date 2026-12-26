# Independent disproof

Reviewed Stage 1 at e821908765b2af68a02c02eb8b24bc9c246338ca.

Survived 2 / Disproved 5 / Vetoed 3

Vetoes protect observable behavior, proof guarantees or exports. Disproved items lack a justified change. Only S7 and S8 qualify for follow-up. The additional performance leads are outside the ten finding counts.

## S1 (vetoed) Keep the null alias.

`lean/RitsuryoRs/Api.lean:56-60`

Api.lean:56-69 explicitly maps null to empty fields, dating to cc5e34a. Required checks still run. Of 17 schemas only compute-statutory-shares has no required key, and its empty case rejects missing heirs. public_api.rs:538 accepts 252 or 254. The array diagnostic at line 42 does not prescribe the null diagnostic. Changing the message would reach Rust Error and Wasm Message without a demonstrated invalid success.

## S2 (vetoed) Preserve the injectivity proof.

`lean/RitsuryoRs/Api.lean:135-136`

Api.lean:129-136 checks all constructor pairs at elaboration even with no textual caller. holidays_entries:210-220 spells out the mapping independently, but two synchronized edits could collapse kinds and still satisfy that equality. Audit/Holidays.lean targets holidays. Its assay does not replace a universal injectivity check. Rust exposes four Kind variants.

## S3 (disproved) The two metadata matches have distinct domains.

`lean/RitsuryoRs/Api.lean:92-107`

Api.lean:92-107 and the describe snapshot agree on all six nested fields. Items uses nat and enum (standard, reduced), both SpecialBaseRates use nat and decimal. No nested date occurs. Nested unsupported types become string while top-level flag and lists have dedicated encodings. Sharing cases adds a fallback decision with no observed schema defect. The snapshot test and app scalarInput consume this distinction.

## S4 (disproved) Output parsing serves separate interfaces.

`crates/ritsuryo/src/lib.rs:38-51`

lib.rs:15-51 and Api.lean:42-46 accept exactly json, text and table. Substituting xml for the interpolation gives identical full Japanese diagnostics and code 252. Wasm invoke parses first, Rust Display and invoke_json_text use as_str, and Lean invoke_invalid_output covers raw strings. public_api.rs:487-500 exercises parsing and web/test.mjs checks xml. Removing either parser would compromise a boundary.

## S5 (disproved) Leave the two small inputs local.

`crates/ritsuryo/tests/public_api.rs:88-118`

public_api.rs:88-118 repeats 2025 with 1.4 and 1.8 but uses different date keys. Generated computeInterestTax:14780 and computeDelinquencyTax:31882 both call ratesTable with duplicate rejection (20358). Each command has its own 252 assertion. Sharing two records changes neither coverage nor execution meaningfully.

## S6 (disproved) Section labels aid navigation.

`crates/ritsuryo/tests/public_api.rs:167,184,192`

In public_api.rs:167-220 age groups two invocations and deadline groups four. The holiday section compares command and typed results. Deleting headings in the multi-family test gives only cosmetic churn.

## S7 (survived) Remove the two redundant year equalities only.

`web/test.mjs:134`

web/test.mjs:134 receives string keys or field names. Year and TaxYear both satisfy endsWith("Year"). Evaluating sampleScalar with and without the equalities gave identical results for all 30 nat occurrences including nested fields. Preserve case, the Age branch, plural Years and the fallback.

## S8 (survived) Replace the prefix-only assertion with an argument-sensitive check.

`web/test.mjs:149-152`

web/form-logic.js:14-16 always prepends the tested prefix. In web/test.mjs:148-152 the first two checks also pass after dropping --date 2026-04-20 from the default holiday check-holiday argv. The resulting ritsuryo holiday check-holiday --output table loses a required option. Assert the complete expected default command including that date independently of the builder. Retain the two name checks, formatting exercise across all schemas and subsequent Wasm calls. The earlier exact formatter example bypasses buildSubmission.

## S9 (vetoed) Keep the exported defaultParamValues helper.

`web/form-logic.js:43-81`

web/test.mjs:148 is the sole in-tree caller. In jsdom with local date fixed to 2026-04-20, rendered each snapshot subcommand through app.js paramField and captured collect inputs at buildSubmission. All 17 matched the helper including the required invoice row with empty Price and standard Rate. No present drift. External imports remain possible and the fixture provides a DOM-independent model.

## S10 (disproved) The preview speedup falls below threshold with collection.

`web/app.js:231-240,254-264`

app.js:217-264 reads DOM strings before buildSubmission normalizes them. run at 296 uses params. Blank invoice rows disappeared from both outputs, partial rows stayed in params only, and complete rows appeared in both. The invoice prototype matched argv for these cases. Its isolated win did not carry through update. Keep the shared path and public normalization semantics.

## Verification and additional leads

Node v24.22.3 with the committed describe snapshot and temporary jsdom. The form probe used the app functions through renderParams with a fixed clock and observed the raw builder arguments. No Wasm initialization was needed.

Invoice timing used the 10wh.md prototype and 10,000 rows with every tenth price blank. Twelve paired five-preview batches on collected strings gave median 2.124x and third-smallest 1.984x. Including DOM reads and CLI text assignment in update, twelve alternating-order pairs after warmup (one update per side, equal preview text) gave median 1.015x and range 0.850x to 1.052x. At 200 rows the median was 1.080x for three updates per side. This synthetic DOM measurement excludes browser layout and paint.

Bulk holidays: isHoliday_iff_mem_holidays supports the dense-grid equivalence, but no production caller constructs that grid. lib.rs:163-174 and the Wasm wrapper serve individual dates or return full typed rows. The Stage 1 bulk ratio cannot justify caching or replacing a public lookup.

CI: ci.yml caches Nix and Lake. The baseline cold versus warm Cargo delta excludes transfer costs and parallel Lean overlap in make. No deterministic hosted saving established. Leave workflows unchanged.

No sleep calls found in tracked code. Preserve every timeout and cancellation victim sleep. Keep all public APIs and generated files intact. Cargo and Lake were unavailable, so Rust, Lean, mutation, native parity and Wasm suites were not rerun. Stage 1 timings and suite results are historical evidence only.

WORKFLOW_ACTIONS_LOCK_NEEDED: no
