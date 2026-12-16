# ritsuryo

Japanese statutory periods and taxes, computed by the Lean 4 library
[lean-ritsuryo](https://github.com/conao3/lean-ritsuryo), whose functions are proved to compute
what the provisions say. [leanfran](https://github.com/conao3/lean-leanfran) compiles the Lean code to
Rust, so this crate builds with cargo alone: it needs neither Lean nor a C compiler.

```toml
[dependencies]
ritsuryo = "0.1.1"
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

assert!(ritsuryo::holiday::is_holiday(2026, 11, 23));
assert_eq!(ritsuryo::income_tax::compute(2025, 5_000_000, 0, 0).payable, 584_500);
```

`invoke` runs any subcommand of the `ritsuryo` CLI, with the parameters as a JSON object keyed by
the CLI's parameter names in PascalCase, and returns the JSON the CLI prints. `describe` gives the
command table. `invoke` preserves the exact decimal representation of JSON integers, even
outside the range of `u64`. When `Value::as_u64()` returns `None` for an integer, read its
digits with `Value::to_string()`. Inputs of the natural-number type also accept strings of
decimal digits. `invoke_rendered` returns the CLI's output as JSON, text or a table without
parsing the output.

The modules `holiday` and `income_tax` call the library functions with Rust types.

Use `income_tax::try_compute` when the income amounts are not bounded by your application.
It returns an error with code 254 when the computed amounts do not fit in the typed result,
rather than panicking as `income_tax::compute` does in that case. To obtain the exact larger
amounts for a supported CLI tax year, use `invoke("income-tax", "compute-tax", ...)`.
