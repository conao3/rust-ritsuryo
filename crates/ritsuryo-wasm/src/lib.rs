//! The `ritsuryo` crate for JavaScript, through wasm-bindgen.

use wasm_bindgen::prelude::*;

fn failure(code: u32, message: &str) -> JsValue {
    JsValue::from_str(&serde_json::json!({"Code": code, "Message": message}).to_string())
}

/// Runs `ritsuryo <command> <subcommand>` on the parameters in `params_json` (a JSON object with
/// PascalCase keys) and returns the output rendered as `output` (`json`, `text` or `table`).
/// On failure it throws a string with the JSON `{"Code": <exit code>, "Message": <message>}`.
#[wasm_bindgen]
pub fn invoke(
    command: &str,
    subcommand: &str,
    params_json: &str,
    output: &str,
) -> Result<String, JsValue> {
    let output = match output {
        "json" => ritsuryo::Output::Json,
        "text" => ritsuryo::Output::Text,
        "table" => ritsuryo::Output::Table,
        _ => return Err(failure(252, "output には json | text | table を渡す")),
    };
    ritsuryo::invoke_rendered(command, subcommand, params_json, output)
        .map_err(|e| failure(e.code, &e.message))
}

/// The command table of the CLI as JSON text.
#[wasm_bindgen]
pub fn describe() -> String {
    ritsuryo::describe()
}

/// Whether the day is a holiday under 国民の祝日に関する法律.
/// Invalid, fractional and out-of-range date components return false.
#[wasm_bindgen(js_name = isHoliday)]
pub fn is_holiday(year: f64, month: f64, day: f64) -> bool {
    // Receive JavaScript numbers without WebAssembly's implicit integer truncation/wrapping.
    fn is_whole_in_range(value: f64, min: f64, max: f64) -> bool {
        (min..=max).contains(&value) && value.fract() == 0.0
    }
    is_whole_in_range(year, f64::from(i32::MIN), f64::from(i32::MAX))
        && is_whole_in_range(month, 1.0, 12.0)
        && is_whole_in_range(day, 1.0, 31.0)
        && ritsuryo::holiday::is_holiday(year as i64, month as u32, day as u32)
}
