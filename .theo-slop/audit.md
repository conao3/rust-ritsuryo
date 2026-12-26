# Stage 1 review

Base `a28bd6e59099edffc5c1b35c35fbaac8644ee48e`. Six findings await independent verification. All source and test files remain intact.

The review covers Lean exports and mutation tests, Rust and WASM wrappers, integration tests, doctests, the command snapshot, web assets and tests, scripts, Make and Nix. The full generated module received automated scanning and native compilation (155,659 lines, SHA-256 a3518a6fe080ed238ba7a28d78b4d4653089bc506fb18618a31b3fe974965a93). Generated helpers belong to leanfran.

Ten native runs pass all 15 checks each. No whole test appears incapable of failing. No redundant public wrappers, obsolete runtime paths or fixed sleeps identified. The typed conversions and WASM number guards enforce API contracts. The Rust syntax check preserves raw input for Lean validation.

## 1. bug in `web/form-logic.js:124`

Spreading complete rows into argv.push exceeds the engine argument limit. Node 24.22.3 throws RangeError (Maximum call stack size exceeded) with the snapshot invoice subcommand and Items = Array(150000).fill({Price:'10', Rate:'standard'}). Append each formatted row separately. This reproduces at the helper boundary only.

## 2. duplicate in `web/test.mjs:134`

Both Year and TaxYear satisfy endsWith('Year'). The two equality checks add no cases. Check Year, TaxYear and Age with the suffix condition alone.

## 3. duplicate in `web/form-logic.js:47-49,75-77`

The flag branch in defaultParamValues sets the same empty string as the default arm. Check that unset flags still emit no arguments. Keep the distinct flag handling in buildSubmission.

## 4. duplicate in `crates/ritsuryo/tests/public_api.rs:89-116`

The interest tax case repeats the duplicate_rates array from the delinquency tax case. Share that fixture and keep both invocations and code 252 checks.

## 5. comment in `crates/ritsuryo/tests/public_api.rs:167,184,192`

The age, holiday list-holidays and deadline labels repeat the adjacent command literals. The parameter and boundary comments elsewhere explain coverage.

## 6. unused proof in `lean/RitsuryoRs/Api.lean:135-136`

The private kindOf_injective theorem has no named use. holidays_entries proves the mapping by reflexivity. Check whether injectivity is an intentional independent guarantee before considering removal.
