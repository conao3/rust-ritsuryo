#![doc = include_str!("../README.md")]
#![deny(unsafe_code)]

#[allow(unsafe_code)]
mod generated;

use std::fmt;
use std::str::FromStr;

use generated::ritsuryo_rs_api as api;
use leanfran::{Int, Nat};
use serde_core::de::{self, Deserialize, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::Value;

/// The largest parameter JSON text, in bytes, that [`invoke`] and [`invoke_rendered`] accept.
pub const MAX_PARAMS_JSON_BYTES: usize = 256 * 1024;

/// The longest number or string, in bytes, in the parameters of [`invoke`] and
/// [`invoke_rendered`].
pub const MAX_PARAMS_SCALAR_BYTES: usize = 1000;

/// The format of the output of [`invoke_rendered`], as the CLI's `--output` takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Output {
    Json,
    Text,
    Table,
}

impl Output {
    /// Returns the CLI `--output` flag value (`"json"`, `"text"`, or `"table"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Output::Json => "json",
            Output::Text => "text",
            Output::Table => "table",
        }
    }
}

impl fmt::Display for Output {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Output {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "json" => Ok(Output::Json),
            "text" => Ok(Output::Text),
            "table" => Ok(Output::Table),
            _ => Err(Error::usage(format!(
                "--output には json | text | table を渡す（{s} は使えない）"
            ))),
        }
    }
}

/// A failed computation, with the exit code the `ritsuryo` CLI gives it ([`Error::CODE_USAGE`],
/// [`Error::CODE_OUT_OF_RANGE`] or [`Error::CODE_INTERNAL`]) and a message in Japanese.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Error {
    pub code: u32,
    pub message: String,
}

impl Error {
    /// A wrong command or parameter.
    pub const CODE_USAGE: u32 = 252;
    /// An input outside the range the computation handles, such as a date that does not exist or
    /// a year outside the holiday table.
    pub const CODE_OUT_OF_RANGE: u32 = 254;
    /// Any other failure.
    pub const CODE_INTERNAL: u32 = 255;

    fn usage(message: impl Into<String>) -> Self {
        Self {
            code: Self::CODE_USAGE,
            message: message.into(),
        }
    }
}

impl From<api::Failure> for Error {
    fn from(failure: api::Failure) -> Self {
        Self {
            code: failure.code,
            message: failure.message,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (exit code {})", self.message, self.code)
    }
}

impl std::error::Error for Error {}

/// Runs the subcommand `subcommand` of the command `command` of the `ritsuryo` CLI on `params`,
/// a JSON object with the CLI's parameter names in PascalCase, and returns the JSON the CLI
/// prints, preserving integers even when they exceed the range of a Rust `u64`.
///
/// Parameters that are not a JSON object, that nest deeper than 127 levels, or that exceed
/// [`MAX_PARAMS_JSON_BYTES`] or [`MAX_PARAMS_SCALAR_BYTES`] fail with [`Error::CODE_USAGE`].
///
/// ```
/// let out = ritsuryo::invoke(
///     "income-tax",
///     "compute-tax",
///     &serde_json::json!({"TaxYear": 2025, "TaxableIncome": 5_000_000}),
/// )
/// .unwrap();
/// assert_eq!(out["Result"]["IncomeTax"], 572_500);
/// ```
pub fn invoke(command: &str, subcommand: &str, params: &Value) -> Result<Value, Error> {
    if !params.is_object() {
        return Err(Error::usage("パラメータには JSON のオブジェクトを渡す"));
    }
    let out = invoke_rendered(command, subcommand, &params.to_string(), Output::Json)?;
    serde_json::from_str(&out).map_err(|error| Error {
        code: Error::CODE_INTERNAL,
        message: format!("CLI の JSON 出力を解析できない: {error}"),
    })
}

/// Like [`invoke`], with the parameters as JSON text and the result rendered as `output`. An
/// object that repeats a key fails with [`Error::CODE_USAGE`].
pub fn invoke_rendered(
    command: &str,
    subcommand: &str,
    params_json: &str,
    output: Output,
) -> Result<String, Error> {
    check_params(params_json)?;
    api::invoke(command, subcommand, params_json, output.as_str()).map_err(Error::from)
}

/// Checks the size, the syntax and the nesting of the parameter JSON without reserializing it.
/// Lean validates the values and keeps their original precision, order and integer-only syntax.
fn check_params(params_json: &str) -> Result<(), Error> {
    if params_json.len() > MAX_PARAMS_JSON_BYTES {
        return Err(Error::usage(format!(
            "パラメータの JSON は {MAX_PARAMS_JSON_BYTES} バイトまで"
        )));
    }
    serde_json::from_str::<ShortScalars>(params_json)
        .map(|_| ())
        .map_err(|error| Error::usage(format!("パラメータの JSON を解析できない: {error}")))
}

/// JSON whose numbers and strings all have at most [`MAX_PARAMS_SCALAR_BYTES`] bytes. Converting
/// digits to an integer takes quadratic time. This visits the values of repeated keys as well.
struct ShortScalars;

impl<'de> Deserialize<'de> for ShortScalars {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(ShortScalars)
    }
}

impl<'de> Visitor<'de> for ShortScalars {
    type Value = Self;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON")
    }

    fn visit_unit<E>(self) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_u64<E>(self, _: u64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Self, E> {
        if text.len() > MAX_PARAMS_SCALAR_BYTES {
            return Err(E::custom(format_args!(
                "数と文字列は {MAX_PARAMS_SCALAR_BYTES} バイトまで"
            )));
        }
        Ok(self)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Self, A::Error> {
        while items.next_element::<Self>()?.is_some() {}
        Ok(self)
    }

    // `arbitrary_precision` also passes a number that is not a 64-bit integer here, as a map from a
    // private key to its text.
    fn visit_map<A: MapAccess<'de>>(self, mut fields: A) -> Result<Self, A::Error> {
        while fields.next_entry::<IgnoredAny, Self>()?.is_some() {}
        Ok(self)
    }
}

/// The command table of the CLI as JSON text: for each command its `Name`, `Help` and
/// `Subcommands`, and for each subcommand its `Params` (`Name`, `Key`, `Help`, `Required`,
/// `Type`). A `Type` of the kind `nat` carries the `Minimum` and `Maximum` it accepts, if any.
pub fn describe() -> String {
    api::describe()
}

fn to_u32(n: Nat) -> u32 {
    u32::try_from(n).expect("the value fits in u32")
}

/// The holidays of 国民の祝日に関する法律, from the table of the Cabinet Office.
pub mod holiday {
    use super::*;

    /// The kind of a row of the holiday table.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    #[non_exhaustive]
    pub enum Kind {
        /// 国民の祝日 of 第2条.
        National,
        /// A row named 休日（祝日扱い）.
        TreatedAsNational,
        /// A holiday by a special law (結婚の儀, 大喪の礼, 即位礼正殿の儀).
        SpecialLaw,
        /// 休日 of 第3条第2項 or 第3項 (振替休日, 国民の休日).
        Rest,
    }

    /// A row of the holiday table.
    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    #[non_exhaustive]
    pub struct Holiday {
        pub month: u32,
        pub day: u32,
        pub name: String,
        pub kind: Kind,
    }

    /// Whether the day is a holiday (a row of the holiday table). Outside the range of the table
    /// ([`year_in_range`]) no day is; use [`try_is_holiday`] to tell such a day from a day that
    /// is not a holiday.
    pub fn is_holiday(year: i64, month: u32, day: u32) -> bool {
        api::is_holiday(Int::from(year), Nat::from(month), Nat::from(day))
    }

    /// Like [`is_holiday`], returning [`Error::CODE_OUT_OF_RANGE`] for a date that does not exist
    /// or a year outside the range of the table.
    pub fn try_is_holiday(year: i64, month: u32, day: u32) -> Result<bool, Error> {
        api::is_holiday_checked(Int::from(year), Nat::from(month), Nat::from(day))
            .map_err(Error::from)
    }

    /// Whether the holiday table covers the year.
    pub fn year_in_range(year: i64) -> bool {
        api::holiday_year_in_range(Int::from(year))
    }

    /// The holidays of the year, in date order (empty outside the range of the table).
    pub fn holidays(year: i64) -> Vec<Holiday> {
        api::holidays(Int::from(year))
            .into_iter()
            .map(|e| Holiday {
                month: to_u32(e.month),
                day: to_u32(e.day),
                name: e.name,
                kind: match e.kind {
                    api::HolidayKind::National => Kind::National,
                    api::HolidayKind::TreatedAsNational => Kind::TreatedAsNational,
                    api::HolidayKind::SpecialLaw => Kind::SpecialLaw,
                    api::HolidayKind::Rest => Kind::Rest,
                },
            })
            .collect()
    }
}

/// 所得税法 第89条, with 復興特別所得税 and 防衛特別所得税.
pub mod income_tax {
    use super::*;

    /// The first tax year [`compute`] and [`try_compute`] support. They apply the rate table of
    /// 第89条 in force for the tax years from 2015.
    pub const MIN_SUPPORTED_YEAR: u32 = 2015;

    /// The income tax on taxable incomes, in yen.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    #[non_exhaustive]
    pub struct IncomeTax {
        /// The taxable ordinary income, rounded down to 1,000 yen.
        pub ordinary_base: u64,
        /// The taxable retirement income, rounded down to 1,000 yen.
        pub retirement_base: u64,
        /// The taxable timber income, rounded down to 1,000 yen.
        pub timber_base: u64,
        pub ordinary_tax: u64,
        pub retirement_tax: u64,
        pub timber_tax: u64,
        /// 所得税 (第89条).
        pub income_tax: u64,
        /// 復興特別所得税.
        pub reconstruction_tax: u64,
        /// 防衛特別所得税.
        pub defense_tax: u64,
        /// The sum of the three taxes.
        pub total: u64,
        /// The total rounded down to 100 yen.
        pub payable: u64,
    }

    /// The income tax of the year `year` on the taxable ordinary, retirement and timber incomes.
    ///
    /// # Panics
    ///
    /// Panics if `year` is before [`MIN_SUPPORTED_YEAR`] or a calculated amount is greater than
    /// `u64::MAX`. Use [`try_compute`] with untrusted input.
    pub fn compute(year: u32, ordinary: u64, retirement: u64, timber: u64) -> IncomeTax {
        try_compute(year, ordinary, retirement, timber)
            .expect("the tax year is supported and the income tax amounts fit in u64")
    }

    /// Like [`compute`], returning [`Error::CODE_OUT_OF_RANGE`] if `year` is before
    /// [`MIN_SUPPORTED_YEAR`] or a calculated amount cannot be represented in `u64`. To obtain an
    /// exact result for a larger amount, use [`invoke`] with the `income-tax compute-tax` command.
    pub fn try_compute(
        year: u32,
        ordinary: u64,
        retirement: u64,
        timber: u64,
    ) -> Result<IncomeTax, Error> {
        let r = api::income_tax_checked(
            Nat::from(year),
            Nat::from(ordinary),
            Nat::from(retirement),
            Nat::from(timber),
        )?;
        let amount = |n: Nat| {
            u64::try_from(n).map_err(|_| Error {
                code: Error::CODE_OUT_OF_RANGE,
                message: "計算した所得税の額が u64::MAX を超える".into(),
            })
        };
        Ok(IncomeTax {
            ordinary_base: amount(r.ordinary_base)?,
            retirement_base: amount(r.retirement_base)?,
            timber_base: amount(r.timber_base)?,
            ordinary_tax: amount(r.ordinary_tax)?,
            retirement_tax: amount(r.retirement_tax)?,
            timber_tax: amount(r.timber_tax)?,
            income_tax: amount(r.income_tax)?,
            reconstruction_tax: amount(r.reconstruction_tax)?,
            defense_tax: amount(r.defense_tax)?,
            total: amount(r.total)?,
            payable: amount(r.payable)?,
        })
    }
}
