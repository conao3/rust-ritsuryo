#![doc = include_str!("../README.md")]
#![deny(unsafe_code)]

#[allow(unsafe_code)]
mod generated;

use std::fmt;
use std::str::FromStr;

use generated::ritsuryo_rs_api as api;
use leanfran::{Int, Nat};

/// The format of the output of [`invoke_rendered`], as the CLI's `--output` takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
            _ => Err(Error {
                code: 252,
                message: format!("--output には json | text | table を渡す（{s} は使えない）"),
            }),
        }
    }
}

/// A failed computation, with the exit code the `ritsuryo` CLI gives it: 252 for a wrong
/// command or parameter, 254 for an input outside the range the computation handles (a date that
/// does not exist, a year outside the holiday table), 255 for other failures.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Error {
    pub code: u32,
    pub message: String,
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
/// ```
/// let out = ritsuryo::invoke(
///     "income-tax",
///     "compute-tax",
///     &serde_json::json!({"TaxYear": 2025, "TaxableIncome": 5_000_000}),
/// )
/// .unwrap();
/// assert_eq!(out["Result"]["IncomeTax"], 572_500);
/// ```
pub fn invoke(
    command: &str,
    subcommand: &str,
    params: &serde_json::Value,
) -> Result<serde_json::Value, Error> {
    let out = invoke_json_text(command, subcommand, &params.to_string(), Output::Json)?;
    serde_json::from_str(&out).map_err(|error| Error {
        code: 255,
        message: format!("Could not decode the CLI's JSON output: {error}"),
    })
}

/// Like [`invoke`], with the parameters as JSON text and the result rendered as `output`.
pub fn invoke_rendered(
    command: &str,
    subcommand: &str,
    params_json: &str,
    output: Output,
) -> Result<String, Error> {
    // Check JSON syntax without reserializing. Lean validates the values and keeps their
    // original precision, order and integer-only syntax.
    serde_json::from_str::<serde_json::Value>(params_json).map_err(|error| Error {
        code: 252,
        message: format!("パラメータの JSON を解析できない: {error}"),
    })?;
    invoke_json_text(command, subcommand, params_json, output)
}

fn invoke_json_text(
    command: &str,
    subcommand: &str,
    params_json: &str,
    output: Output,
) -> Result<String, Error> {
    api::invoke(command, subcommand, params_json, output.as_str()).map_err(|f| Error {
        code: f.code,
        message: f.message,
    })
}

/// The command table of the CLI as JSON text: for each command its `Name`, `Help` and
/// `Subcommands`, and for each subcommand its `Params` (`Name`, `Key`, `Help`, `Required`,
/// `Type`).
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
    pub struct Holiday {
        pub month: u32,
        pub day: u32,
        pub name: String,
        pub kind: Kind,
    }

    /// Whether the day is a holiday (a row of the holiday table). Outside the range of the table
    /// ([`year_in_range`]) no day is.
    pub fn is_holiday(year: i64, month: u32, day: u32) -> bool {
        api::is_holiday(Int::from(year), Nat::from(month), Nat::from(day))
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

    /// The income tax on taxable incomes, in yen.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
    /// Panics if a calculated amount is greater than `u64::MAX`. Use [`try_compute`]
    /// with untrusted amounts.
    pub fn compute(year: u32, ordinary: u64, retirement: u64, timber: u64) -> IncomeTax {
        try_compute(year, ordinary, retirement, timber).expect("income tax amounts fit in u64")
    }

    /// Like [`compute`], returning code 254 if a calculated amount cannot be represented in
    /// `u64`. To obtain an exact result even then, use [`invoke`] with the
    /// `income-tax compute-tax` command and a supported tax year.
    pub fn try_compute(
        year: u32,
        ordinary: u64,
        retirement: u64,
        timber: u64,
    ) -> Result<IncomeTax, Error> {
        let r = api::income_tax(
            Nat::from(year),
            Nat::from(ordinary),
            Nat::from(retirement),
            Nat::from(timber),
        );
        let amount = |n: Nat| {
            u64::try_from(n).map_err(|_| Error {
                code: 254,
                message: "A calculated income tax amount exceeds u64::MAX".into(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holidays_2026_contains_national_and_rest() {
        let hs = holiday::holidays(2026);
        assert!(!hs.is_empty());
        assert!(hs.contains(&holiday::Holiday {
            month: 11,
            day: 23,
            name: "勤労感謝の日".to_string(),
            kind: holiday::Kind::National,
        }));
        assert!(hs.iter().any(|h| h.kind == holiday::Kind::Rest));
    }

    #[test]
    fn holidays_out_of_range_is_empty() {
        assert!(holiday::holidays(1954).is_empty());
        assert!(holiday::holidays(2028).is_empty());
    }

    #[test]
    fn holidays_all_in_range_years_decode_all_kinds() {
        let mut saw_national = false;
        let mut saw_treated = false;
        let mut saw_special = false;
        let mut saw_rest = false;
        for year in 1955..=2027 {
            let hs = holiday::holidays(year);
            assert!(!hs.is_empty(), "expected holidays in {year}");
            for h in hs {
                match h.kind {
                    holiday::Kind::National => saw_national = true,
                    holiday::Kind::TreatedAsNational => saw_treated = true,
                    holiday::Kind::SpecialLaw => saw_special = true,
                    holiday::Kind::Rest => saw_rest = true,
                }
            }
        }
        assert!(saw_national);
        assert!(saw_treated);
        assert!(saw_special);
        assert!(saw_rest);
    }

    #[test]
    fn holiday_year_in_range_boundaries() {
        assert!(holiday::year_in_range(1955));
        assert!(holiday::year_in_range(2027));
        assert!(!holiday::year_in_range(1954));
        assert!(!holiday::year_in_range(2028));
    }

    #[test]
    fn invoke_rendered_text_and_table() {
        let params = r#"{"TaxYear":2025,"TaxableIncome":5000000}"#;

        let text = invoke_rendered("income-tax", "compute-tax", params, Output::Text).unwrap();
        assert!(text.contains("RESULT\t572500\t"));

        let table = invoke_rendered("income-tax", "compute-tax", params, Output::Table).unwrap();
        assert!(table.contains("IncomeTax"));
        assert!(table.contains("572500"));
        assert!(table.contains('|'));
    }
}
