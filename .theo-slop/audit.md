# Stage 1 audit

a28bd6e59099edffc5c1b35c35fbaac8644ee48e | 10 findings pending independent review

The full-file scan covers all tracked text, including all 155,659 lines of generated Rust and the complete 850-line JSON fixture. Generated code received programmatic checks for references, comments, sleep calls and legacy markers. The six generated entry points sit behind a private module. The fixture defines 10 commands and 17 subcommands. Handwritten Rust, Lean, mutation modules, scripts, build rules, web sources and tests received direct review.

All 13 Rust integration tests and both doctests pass in ten runs. No entire test is demonstrably incapable of failing. No fixed sleeps, victim sleeps, confirmed obsolete runtime paths or removable public wrappers surfaced. The Rust and Wasm describe functions provide public entry points. The generated code stays under generator control. No deletion is approved by this audit.

## S1  JSON null bypasses the object check

`lean/RitsuryoRs/Api.lean:56-60` (validation)

For inheritance-tax compute-statutory-shares, null and {} both yield 252 for missing heirs. [] yields 252 for the wrong JSON type. The API documents an object. The null case in public_api.rs checks only the code.

Check whether null is an intentional alias before changing diagnostics. See the Rust probe in 10wh.md.

## S2  No source reference to kindOf_injective

`lean/RitsuryoRs/Api.lean:135-136` (unused proof)

The private theorem proves injectivity by cases. Its declaration is the only token match. holidays_entries uses rfl.

Check Lean and mutation coverage before deciding whether to retain this independent guarantee.

## S3  Repeated scalar metadata encoding

`lean/RitsuryoRs/Api.lean:92-107` (duplicate logic)

The outer and nested matches each serialize nat, decimal, date and enum values.

Compare all nested fields against the snapshot. Preserve the nested string fallback.

## S4  Output formats and error text have two owners

`crates/ritsuryo/src/lib.rs:38-51` (duplicate logic)

The Rust parser repeats the accepted strings and Japanese diagnostic from lean/RitsuryoRs/Api.lean:42-46. Wasm parses in Rust first.

Compare all three formats and the full invalid-format message across boundaries. Keep the typed Rust interface.

## S5  Duplicate rate rows are specified twice

`crates/ritsuryo/tests/public_api.rs:88-118` (duplicate fixture)

The delinquency test uses duplicate_rates. The interest test repeats the 2025 rows with rates 1.4 and 1.8.

Share only the fixture if both distinct command checks still reject duplicate years.

## S6  Section labels repeat command literals

`crates/ritsuryo/tests/public_api.rs:167,184,192` (repetitive comments)

The age, holiday list-holidays and deadline labels name the immediately following calls.

Check whether grouping helps navigation in this long test. Keep comments explaining boundaries.

## S7  The suffix check covers both explicit year names

`web/test.mjs:134` (redundant condition)

Both Year and TaxYear end with Year. The preceding equality checks cannot alter the sample value.

Compare generated inputs for every natural-number parameter.

## S8  The prefix check ignores every argument

`web/test.mjs:149-152` (weak assertion)

formatCliCommand always prepends the same prefix. Any successfully formatted argv, even an empty one, matches. The full command assertion earlier covers that prefix.

Mutate a default option and check the precise rendered arguments. Retain the subsequent Wasm calls.

## S9  The default-value model runs only in tests

`web/form-logic.js:43-81` (duplicate logic)

web/test.mjs:148 is the sole caller. web/app.js constructs defaults independently in scalarInput and paramField. A UI default change can leave the model green.

Compare actual collected defaults to the fixture with a fixed date for all 17 subcommands.

## S10  The preview copies form rows twice

`web/app.js:231-240,254-264` (duplicate work)

collect creates string records. web/form-logic.js:108-130 rebuilds them and prepares params even when update consumes only argv.

Check blank, partial and complete rows separately. Preserve partial rows in submitted params. See 10wh.md.
