# ritsuryo

Japanese statutory periods and taxes, computed by the Lean 4 library
[lean-ritsuryo](https://github.com/conao3/lean-ritsuryo), whose functions are proved to compute
what the provisions say. [leanfran](https://github.com/conao3/lean-leanfran) compiles the Lean code to
Rust, so this crate builds with cargo alone: it needs neither Lean nor a C compiler.

You can also run the same WebAssembly-compiled calculations directly in the browser at
https://conao3.github.io/rust-ritsuryo/.

```toml
[dependencies]
ritsuryo = "0.1.2"
```

```rust
use serde_json::json;

let out = ritsuryo::invoke(
    "income-tax",
    "compute-tax",
    &json!({"TaxYear": 2025, "TaxableIncome": 5_000_000}),
)
.unwrap();
assert_eq!(out["Result"]["IncomeTax"], 572_500);

assert!(ritsuryo::holiday::year_in_range(2026));
assert!(ritsuryo::holiday::is_holiday(2026, 11, 23));
assert!(!ritsuryo::holiday::holidays(2026).is_empty());
assert_eq!(ritsuryo::income_tax::compute(2025, 5_000_000, 0, 0).payable, 584_500);
```

## Command API (`invoke`, `invoke_rendered`, `describe`)

`invoke` runs any subcommand of the `ritsuryo` CLI, with the parameters as a JSON object keyed by
the CLI's parameter names in PascalCase, and returns the JSON the CLI prints. `describe` gives the
command table as JSON text. `invoke` preserves the exact decimal representation of JSON integers,
even outside the range of `u64`. When `Value::as_u64()` returns `None` for an integer, read its
digits with `Value::to_string()`. Inputs of the natural-number type also accept strings of
decimal digits; decimal rate inputs accept strings with up to one fractional digit (such as
`"1.4"`).

`invoke_rendered` takes raw parameter JSON text and an `Output` format (`Output::Json`,
`Output::Text` or `Output::Table`) and returns the rendered CLI output without reparsing it.
`Output` implements `as_str`, `Display` and `FromStr` (`"json"`, `"text"`, `"table"`).

## Errors (`Error`)

Failed calls return `Error { code, message }`, where `code` matches the `ritsuryo` CLI exit codes:

- `252`: unknown command or subcommand, invalid JSON syntax, unknown or missing parameter, or
  malformed parameter value (including an unsupported `Output::from_str` format).
- `254`: input outside the domain handled by the computation (for example, a calendar date that
  does not exist, a year outside the holiday table, an unsupported CLI tax year, or a typed
  `income_tax::try_compute` result exceeding `u64::MAX`).
- `255`: unexpected output decoding or internal failure.

## Typed Modules (`holiday`, `income_tax`)

- `holiday::year_in_range(year)` reports whether the embedded Cabinet Office holiday table covers
  `year` (currently `1955` through `2027`, inclusive).
- `holiday::is_holiday(year, month, day)` checks whether a calendar date is a row in the holiday
  table (`false` outside the supported year range or for nonexistent dates).
- `holiday::holidays(year)` returns `Vec<Holiday>` in date order for `year` (empty outside the
  supported range), where each `Holiday` carries `month`, `day`, `name` and `Kind` (`National`,
  `TreatedAsNational`, `SpecialLaw` or `Rest`).
- `income_tax::compute(year, ordinary, retirement, timber)` computes national income tax together
  with reconstruction and defense surtaxes in yen (`IncomeTax`). Use `income_tax::try_compute`
  when input amounts are unbounded: it returns `Err(Error { code: 254, .. })` instead of panicking
  when a computed field exceeds `u64::MAX`. For arbitrary-precision amounts on a supported CLI tax
  year, call `invoke("income-tax", "compute-tax", ...)`.
