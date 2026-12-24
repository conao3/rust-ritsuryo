# ritsuryo

Japanese statutory periods and taxes, computed by the Lean 4 library
[lean-ritsuryo](https://github.com/conao3/lean-ritsuryo), whose functions are proved to compute
what the provisions say. [leanfran](https://github.com/conao3/lean-leanfran) compiles the Lean code to
Rust, so this crate builds with cargo alone: it needs neither Lean nor a C compiler.

You can also run the same WebAssembly-compiled calculations directly in the browser at
<https://conao3.github.io/rust-ritsuryo/>.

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

Both functions accept only a JSON object: `null` and other values fail with code 252, and so does
raw JSON text that repeats a key. To bound the work an untrusted input can cause, they also limit
the parameters:

- The JSON text is at most `MAX_PARAMS_JSON_BYTES` (256 KiB) and nests at most 127 levels deep,
  and each number or string in it is at most `MAX_PARAMS_SCALAR_BYTES` (1,000 bytes); otherwise
  they fail with code 252.
- Each number of heirs of `inheritance-tax` (`BiologicalChildren`, `AdoptedChildren`,
  `Ascendants`, `FullSiblings`, `HalfSiblings`) is at most 1,000; otherwise they fail with code 254.
  The native CLI does not have this limit.

In the command table, the `Type` of a parameter with a limited range has a `Minimum`, a `Maximum`
or both.

## Effect on `serde_json`

This crate depends on `serde_json` with the `arbitrary_precision` feature, which keeps integers
beyond `u64` exact. Cargo unifies features, so the feature applies to every crate in your build that
uses `serde_json` 1. With it, `serde_json::Number` stores the decimal text of a number:

- `Number` and `Value` keep digits that `f64` would round, and equality compares the text, so
  `1.0` and `1.00` differ.
- Deserializing a number through a buffering adapter, such as `#[serde(flatten)]` or an untagged or
  internally tagged enum, can fail or yield a map, because the number passes through as a map with
  a private key.
- Serializing a `Number` with a format other than `serde_json` writes that private map.

If another crate in your build depends on the default representation, run ritsuryo in a separate
process or build.

## Errors (`Error`)

Failed calls return an `Error` with a `code` and a `message` in Japanese. The `code` matches the
`ritsuryo` CLI exit codes:

- `Error::CODE_USAGE` (252): unknown command or subcommand, invalid JSON syntax, unknown, repeated
  or missing parameter, or malformed parameter value (including an unsupported `Output::from_str`
  format).
- `Error::CODE_OUT_OF_RANGE` (254): input outside the domain handled by the computation (for
  example, a calendar date that does not exist, a year outside the holiday table, a tax year before
  2015, more than 1,000 heirs of a kind, or an `income_tax::try_compute` result exceeding
  `u64::MAX`).
- `Error::CODE_INTERNAL` (255): unexpected output decoding or internal failure.

`Error`, `Output`, `holiday::Holiday`, `holiday::Kind` and `income_tax::IncomeTax` are
`#[non_exhaustive]`: match enums with a wildcard arm and structs with `..`.

## Typed Modules (`holiday`, `income_tax`)

- `holiday::year_in_range(year)` reports whether the embedded Cabinet Office holiday table covers
  `year` (currently `1955` through `2027`, inclusive).
- `holiday::is_holiday(year, month, day)` checks whether a calendar date is a row in the holiday
  table (`false` outside the supported year range or for nonexistent dates).
- `holiday::try_is_holiday(year, month, day)` does the same but returns `Err` with code 254 outside
  the supported year range or for nonexistent dates. Prefer it where a year may be past the table.
- `holiday::holidays(year)` returns `Vec<Holiday>` in date order for `year` (empty outside the
  supported range), where each `Holiday` carries `month`, `day`, `name` and `Kind` (`National`,
  `TreatedAsNational`, `SpecialLaw` or `Rest`).
- `income_tax::compute(year, ordinary, retirement, timber)` computes national income tax together
  with reconstruction and defense surtaxes in yen (`IncomeTax`) for tax years from
  `income_tax::MIN_SUPPORTED_YEAR` (2015), when the rate table it applies came into force. Use
  `income_tax::try_compute` for untrusted input: it returns `Err` with code 254 instead of panicking
  when the year is earlier or a computed field exceeds `u64::MAX`. For larger amounts, call
  `invoke("income-tax", "compute-tax", ...)`.
