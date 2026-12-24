//! The `ritsuryo` crate for JavaScript, through wasm-bindgen.
#![forbid(unsafe_code)]

use js_sys::{Array, BigInt, Error, Object, Reflect};
use ritsuryo::holiday::Kind;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const TYPES: &str = r#"
/** The error that every function of this module throws. `code` is the CLI's exit code: 252 for a
 * wrong command or parameter, 254 for an input outside the supported range, 255 otherwise. */
export interface RitsuryoError extends Error {
  name: "RitsuryoError";
  code: number;
}

export interface Holiday {
  month: number;
  day: number;
  name: string;
  kind: "national" | "treated-as-national" | "special-law" | "rest";
}

/** Amounts in yen. */
export interface IncomeTax {
  ordinaryBase: bigint;
  retirementBase: bigint;
  timberBase: bigint;
  ordinaryTax: bigint;
  retirementTax: bigint;
  timberTax: bigint;
  incomeTax: bigint;
  reconstructionTax: bigint;
  defenseTax: bigint;
  total: bigint;
  payable: bigint;
}
"#;

fn set(target: &JsValue, key: &str, value: impl Into<JsValue>) {
    Reflect::set(target, &key.into(), &value.into()).expect("a new object accepts properties");
}

fn throw(code: u32, message: &str) -> JsValue {
    let error = Error::new(message);
    error.set_name("RitsuryoError");
    set(&error, "code", code);
    error.into()
}

fn failure(error: ritsuryo::Error) -> JsValue {
    throw(error.code, &error.message)
}

/// Receives a JavaScript number without WebAssembly's implicit integer truncation and wrapping.
fn whole_in_range(value: f64, min: f64, max: f64) -> Option<f64> {
    ((min..=max).contains(&value) && value.fract() == 0.0).then_some(value)
}

fn year_of(value: f64) -> Option<i64> {
    whole_in_range(value, f64::from(i32::MIN), f64::from(i32::MAX)).map(|v| v as i64)
}

fn day_of(year: f64, month: f64, day: f64) -> Option<(i64, u32, u32)> {
    Some((
        year_of(year)?,
        whole_in_range(month, 1.0, 12.0)? as u32,
        whole_in_range(day, 1.0, 31.0)? as u32,
    ))
}

fn amount_of(name: &str, value: BigInt) -> Result<u64, JsValue> {
    // JavaScript callers can pass any value, and the conversion below assumes a BigInt.
    if !value.is_bigint() {
        return Err(throw(
            ritsuryo::Error::CODE_USAGE,
            &format!("{name} には BigInt を渡す"),
        ));
    }
    u64::try_from(value).map_err(|_| {
        throw(
            ritsuryo::Error::CODE_OUT_OF_RANGE,
            &format!("{name} は 0 から {} まで", u64::MAX),
        )
    })
}

/// Runs `ritsuryo <command> <subcommand>` on the parameters in `params_json` (a JSON object with
/// PascalCase keys) and returns the output rendered as `output` (`json`, `text` or `table`).
/// Throws a `RitsuryoError` on failure.
#[wasm_bindgen]
pub fn invoke(
    command: &str,
    subcommand: &str,
    params_json: &str,
    output: &str,
) -> Result<String, JsValue> {
    let output = output.parse::<ritsuryo::Output>().map_err(failure)?;
    ritsuryo::invoke_rendered(command, subcommand, params_json, output).map_err(failure)
}

/// The command table of the CLI as JSON text.
#[wasm_bindgen]
pub fn describe() -> String {
    ritsuryo::describe()
}

/// Whether the holiday table covers the year.
#[wasm_bindgen(js_name = yearInRange)]
pub fn year_in_range(year: f64) -> bool {
    year_of(year).is_some_and(ritsuryo::holiday::year_in_range)
}

/// Whether the day is a holiday under 国民の祝日に関する法律.
/// Invalid, fractional and out-of-range date components return false.
#[wasm_bindgen(js_name = isHoliday)]
pub fn is_holiday(year: f64, month: f64, day: f64) -> bool {
    day_of(year, month, day).is_some_and(|(y, m, d)| ritsuryo::holiday::is_holiday(y, m, d))
}

/// Like `isHoliday`, but throws a `RitsuryoError` with code 254 for a date that does not exist or
/// a year outside the holiday table.
#[wasm_bindgen(js_name = tryIsHoliday)]
pub fn try_is_holiday(year: f64, month: f64, day: f64) -> Result<bool, JsValue> {
    let (y, m, d) = day_of(year, month, day).ok_or_else(|| {
        throw(
            ritsuryo::Error::CODE_OUT_OF_RANGE,
            &format!("{year}-{month}-{day} は存在しない日付"),
        )
    })?;
    ritsuryo::holiday::try_is_holiday(y, m, d).map_err(failure)
}

/// The holidays of the year in date order (empty outside the holiday table).
#[wasm_bindgen(unchecked_return_type = "Holiday[]")]
pub fn holidays(year: f64) -> Array {
    year_of(year)
        .map(ritsuryo::holiday::holidays)
        .unwrap_or_default()
        .into_iter()
        .map(|holiday| {
            let row = Object::new();
            set(&row, "month", holiday.month);
            set(&row, "day", holiday.day);
            set(&row, "name", holiday.name);
            set(
                &row,
                "kind",
                match holiday.kind {
                    Kind::National => "national",
                    Kind::TreatedAsNational => "treated-as-national",
                    Kind::SpecialLaw => "special-law",
                    Kind::Rest => "rest",
                    kind => unreachable!("unknown holiday kind {kind:?}"),
                },
            );
            row
        })
        .collect()
}

/// The income tax of a tax year from 2015 on taxable incomes in yen, as `BigInt`s. Throws a
/// `RitsuryoError` for an unsupported year or an amount that does not fit in 64 bits.
#[wasm_bindgen(js_name = incomeTax, unchecked_return_type = "IncomeTax")]
pub fn income_tax(
    year: f64,
    ordinary: BigInt,
    retirement: BigInt,
    timber: BigInt,
) -> Result<Object, JsValue> {
    let year = whole_in_range(year, 0.0, f64::from(u32::MAX)).ok_or_else(|| {
        throw(
            ritsuryo::Error::CODE_OUT_OF_RANGE,
            &format!("{year} 年分は扱えない"),
        )
    })?;
    let tax = ritsuryo::income_tax::try_compute(
        year as u32,
        amount_of("ordinary", ordinary)?,
        amount_of("retirement", retirement)?,
        amount_of("timber", timber)?,
    )
    .map_err(failure)?;
    let result = Object::new();
    for (key, amount) in [
        ("ordinaryBase", tax.ordinary_base),
        ("retirementBase", tax.retirement_base),
        ("timberBase", tax.timber_base),
        ("ordinaryTax", tax.ordinary_tax),
        ("retirementTax", tax.retirement_tax),
        ("timberTax", tax.timber_tax),
        ("incomeTax", tax.income_tax),
        ("reconstructionTax", tax.reconstruction_tax),
        ("defenseTax", tax.defense_tax),
        ("total", tax.total),
        ("payable", tax.payable),
    ] {
        set(&result, key, amount);
    }
    Ok(result)
}
