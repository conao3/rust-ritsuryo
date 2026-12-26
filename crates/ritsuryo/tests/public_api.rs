use std::collections::HashSet;
use std::str::FromStr;

use ritsuryo::{
    Error, MAX_PARAMS_JSON_BYTES, MAX_PARAMS_SCALAR_BYTES, Output, describe, holiday, income_tax,
    invoke, invoke_rendered,
};
use serde_json::{Value, json};

#[test]
fn describe_matches_snapshot_and_all_subcommands_handle_empty_object() {
    let raw = describe();
    assert_eq!(
        format!("{raw}\n"),
        include_str!("snapshots/describe.json"),
        "describe() output drifted from committed snapshot"
    );

    let commands: Vec<Value> = serde_json::from_str(&raw).unwrap();
    assert!(!commands.is_empty());
    for command in &commands {
        let cmd_name = command["Name"].as_str().unwrap();
        let subcommands = command["Subcommands"].as_array().unwrap();
        assert!(!subcommands.is_empty(), "{cmd_name} has no subcommands");
        for subcommand in subcommands {
            let sub_name = subcommand["Name"].as_str().unwrap();
            match invoke(cmd_name, sub_name, &json!({})) {
                Ok(out) => assert_eq!(out["SchemaVersion"], "1", "{cmd_name} {sub_name}"),
                Err(err) => assert_eq!(err.code, 252, "{cmd_name} {sub_name}: {err}"),
            }
        }
    }

    let unknown_cmd = invoke("no-such-command", "run", &json!({})).unwrap_err();
    assert_eq!(unknown_cmd.code, 252);
    let unknown_sub = invoke("holiday", "no-such-subcommand", &json!({})).unwrap_err();
    assert_eq!(unknown_sub.code, 252);
}

#[test]
fn usage_errors_do_not_run_the_calculation() {
    for (params, message) in [
        (r#"{"TaxYear":2025,"TaxableIncome":01}"#, "JSON"),
        (r#"{"TaxYear":2025,"TaxableIncome":1e3}"#, "JSON"),
        ("[]", "パラメータには JSON のオブジェクトを渡す"),
        (r#"{"TaxYear":2025,"TaxableIncome":-1}"#, "TaxableIncome"),
        (r#"{"TaxYear":2025,"TaxableIncome":"1.0"}"#, "TaxableIncome"),
        (r#"{"tax-year":2025}"#, "tax-year"),
        ("{}", "TaxYear"),
        ("null", "パラメータには JSON のオブジェクトを渡す"),
        (
            r#"{"TaxYear":2025,"TaxableIncome":1,"TaxableIncome":2}"#,
            "TaxableIncome が重複している",
        ),
    ] {
        let error = invoke_rendered("income-tax", "compute-tax", params, Output::Json).unwrap_err();
        assert_eq!(error.code, 252, "{params}: {error}");
        assert!(error.message.contains(message), "{params}: {error}");
    }

    for (item, message) in [
        (json!({"Price": -1, "Rate": "standard"}), "Price"),
        (json!({"Price": "10", "Rate": "unknown"}), "Rate"),
        (json!({"Price": "10"}), "Rate"),
        (
            json!({"Price": "10", "Rate": "standard", "Extra": 0}),
            "Extra",
        ),
    ] {
        let error = invoke(
            "consumption-tax",
            "compute-invoice-tax",
            &json!({"Items": [item]}),
        )
        .unwrap_err();
        assert_eq!(error.code, 252);
        assert!(error.message.contains(message), "{error}");
    }
}

#[test]
fn invoke_rejects_parameters_that_are_not_objects() {
    for params in [json!(null), json!([]), json!(1), json!("{}"), json!(true)] {
        let error = invoke("income-tax", "compute-tax", &params).unwrap_err();
        assert_eq!(error.code, Error::CODE_USAGE, "{params}: {error}");
    }
}

#[test]
fn parameter_size_scalars_and_nesting_are_limited() {
    let padded = |length: usize| {
        let params = r#"{"TaxYear":2025}"#;
        format!("{params}{}", " ".repeat(length - params.len()))
    };
    let run = |params: &str| invoke_rendered("income-tax", "compute-tax", params, Output::Json);
    assert!(run(&padded(MAX_PARAMS_JSON_BYTES)).is_ok());
    let error = run(&padded(MAX_PARAMS_JSON_BYTES + 1)).unwrap_err();
    assert_eq!(error.code, Error::CODE_USAGE);
    let error = invoke(
        "income-tax",
        "compute-tax",
        &json!({"k": vec![0; MAX_PARAMS_JSON_BYTES]}),
    )
    .unwrap_err();
    assert!(error.message.contains("262144"), "{error}");

    let digits = "9".repeat(MAX_PARAMS_SCALAR_BYTES);
    assert!(run(&format!(r#"{{"TaxYear":2025,"TaxableIncome":{digits}}}"#)).is_ok());
    assert!(run(&format!(r#"{{"TaxYear":2025,"TaxableIncome":"{digits}"}}"#)).is_ok());
    for params in [
        format!(r#"{{"TaxYear":2025,"TaxableIncome":{digits}9}}"#),
        format!(r#"{{"TaxYear":2025,"TaxableIncome":"{digits}9"}}"#),
        format!(r#"{{"TaxYear":2025,"TaxableIncome":"{digits}\u0039"}}"#),
        format!(r#"{{"TaxYear":2025,"TaxYear":[{digits}9],"TaxYear":2025}}"#),
    ] {
        let error = run(&params).unwrap_err();
        assert_eq!(error.code, Error::CODE_USAGE);
        assert!(error.message.contains("数と文字列"), "{error}");
    }

    let nested = |depth: usize| (0..depth).fold(json!(1), |inner, _| json!([inner]));
    for (depth, message) in [
        (126, "TaxYear"),
        (127, "recursion limit"),
        (1_000, "recursion limit"),
    ] {
        let params = json!({"TaxYear": nested(depth)});
        let error = invoke("income-tax", "compute-tax", &params).unwrap_err();
        assert_eq!(error.code, Error::CODE_USAGE, "{depth}: {error}");
        assert!(error.message.contains(message), "{depth}: {error}");
        let error = run(&params.to_string()).unwrap_err();
        assert_eq!(error.code, Error::CODE_USAGE, "{depth}: {error}");
    }
}

#[test]
fn parameters_at_the_size_limit_do_not_exhaust_the_stack() {
    let item = r#"{"Price":1,"Rate":"standard"}"#;
    let count = (MAX_PARAMS_JSON_BYTES - 100) / (item.len() + 1);
    let params = format!(r#"{{"Items":[{}]}}"#, vec![item; count].join(","));
    let out = invoke_rendered(
        "consumption-tax",
        "compute-invoice-tax",
        &params,
        Output::Json,
    )
    .unwrap();
    let out: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(out["Steps"]["ItemCount"], count);

    let keys: Vec<_> = (0..20_000).map(|i| format!(r#""k{i}":0"#)).collect();
    let error = invoke_rendered(
        "income-tax",
        "compute-tax",
        &format!("{{{}}}", keys.join(",")),
        Output::Json,
    )
    .unwrap_err();
    assert_eq!(error.code, Error::CODE_USAGE);
}

#[test]
fn heir_counts_are_limited_to_1000_of_each_kind() {
    for key in [
        "BiologicalChildren",
        "AdoptedChildren",
        "Ascendants",
        "FullSiblings",
        "HalfSiblings",
    ] {
        for (subcommand, mut params) in [
            ("compute-statutory-shares", json!({})),
            (
                "compute-total-tax",
                json!({"TaxableValueTotal": 100_000_000}),
            ),
        ] {
            params[key] = json!(1000);
            invoke("inheritance-tax", subcommand, &params).unwrap();
            for count in [json!(1001), json!("9".repeat(100))] {
                params[key] = count;
                let error = invoke("inheritance-tax", subcommand, &params).unwrap_err();
                assert_eq!(error.code, Error::CODE_OUT_OF_RANGE, "{key}: {error}");
                assert!(error.message.contains(key), "{key}: {error}");
            }
        }
    }
}

#[test]
fn described_bounds_are_the_bounds_of_the_commands() {
    let commands: Vec<Value> = serde_json::from_str(&describe()).unwrap();
    let mut bounded = 0;
    for command in &commands {
        for subcommand in command["Subcommands"].as_array().unwrap() {
            for param in subcommand["Params"].as_array().unwrap() {
                let kind = &param["Type"];
                let bounds = [("Minimum", -1, "1954-12-31"), ("Maximum", 1, "2028-01-01")];
                for (name, step, date_outside) in bounds {
                    let bound = &kind[name];
                    if bound.is_null() {
                        continue;
                    }
                    bounded += 1;
                    let outside = match bound.as_i64() {
                        Some(n) => json!(n + step),
                        None => json!(date_outside),
                    };
                    let run = |value: &Value| {
                        let mut params = json!({param["Key"].as_str().unwrap(): value});
                        if subcommand["Name"] == "compute-total-tax" {
                            params["TaxableValueTotal"] = json!(1);
                        }
                        invoke(
                            command["Name"].as_str().unwrap(),
                            subcommand["Name"].as_str().unwrap(),
                            &params,
                        )
                    };
                    assert!(run(bound).is_ok(), "{param}");
                    assert_eq!(
                        run(&outside).unwrap_err().code,
                        Error::CODE_OUT_OF_RANGE,
                        "{param}"
                    );
                }
            }
        }
    }
    assert_eq!(bounded, 15);
}

#[test]
fn upstream_boundary_regressions_return_usage_code_252() {
    // Reversed date interval in interest-tax (ToDate < FromDate).
    let reversed = invoke(
        "interest-tax",
        "compute-tax",
        &json!({
            "Tax": 1_000_000,
            "FromDate": "2025-05-31",
            "ToDate": "2025-03-17",
        }),
    )
    .unwrap_err();
    assert_eq!(reversed.code, 252, "{reversed}");

    // Duplicate Year entries in SpecialBaseRates for delinquency-tax and interest-tax.
    let duplicate_rates = json!([
        {"Year": 2025, "Rate": "1.4"},
        {"Year": 2025, "Rate": "1.8"},
    ]);
    let delinq_dup = invoke(
        "delinquency-tax",
        "compute-tax",
        &json!({
            "Tax": 1_000_000,
            "LegalDueDate": "2025-03-17",
            "PaymentDate": "2025-06-17",
            "SpecialBaseRates": duplicate_rates,
        }),
    )
    .unwrap_err();
    assert_eq!(delinq_dup.code, 252, "{delinq_dup}");

    let interest_dup = invoke(
        "interest-tax",
        "compute-tax",
        &json!({
            "Tax": 1_000_000,
            "FromDate": "2025-03-17",
            "ToDate": "2025-05-31",
            "SpecialBaseRates": [
                {"Year": 2025, "Rate": "1.4"},
                {"Year": 2025, "Rate": "1.8"},
            ],
        }),
    )
    .unwrap_err();
    assert_eq!(interest_dup.code, 252, "{interest_dup}");

    // Duplicate key inside a struct-list element in raw JSON text.
    let duplicate_field = invoke_rendered(
        "consumption-tax",
        "compute-invoice-tax",
        r#"{"Items":[{"Price":1000,"Price":2000,"Rate":"standard"}]}"#,
        Output::Json,
    )
    .unwrap_err();
    assert_eq!(duplicate_field.code, 252, "{duplicate_field}");
    assert!(
        duplicate_field.message.contains("Price"),
        "{duplicate_field}"
    );
}

#[test]
fn all_command_families_and_parameter_kinds_succeed() {
    // period: enum-list (HolidayClasses) and flags (StartAtMidnight, AssumeNoTradeCustom).
    let expiry = invoke(
        "period",
        "compute-expiry",
        &json!({
            "EventDate": "2026-01-15",
            "Months": 1,
            "Rule": "civil",
            "StartAtMidnight": false,
            "RolloverRule": "civil-142",
            "HolidayClasses": ["sunday", "saturday", "national-holiday"],
            "AssumeNoTradeCustom": true,
        }),
    )
    .unwrap();
    assert_eq!(expiry["Result"]["ExpiryDate"], "2026-02-16");

    let rollover = invoke(
        "period",
        "compute-rollover",
        &json!({
            "Date": "2026-05-03",
            "RolloverRule": "civil-procedure-95",
        }),
    )
    .unwrap();
    assert_eq!(rollover["Result"]["Date"], "2026-05-07");

    // age
    let attainment = invoke(
        "age",
        "get-attainment-date",
        &json!({"BirthDate": "2006-04-01", "Age": 20}),
    )
    .unwrap();
    assert_eq!(attainment["Result"]["AttainmentDate"], "2026-03-31");

    let computed_age = invoke(
        "age",
        "compute-age",
        &json!({"BirthDate": "2006-04-01", "AsOf": "2026-03-31"}),
    )
    .unwrap();
    assert_eq!(computed_age["Result"]["Age"], 20);

    // holiday list-holidays
    let list = invoke("holiday", "list-holidays", &json!({"Year": 2026})).unwrap();
    assert_eq!(list["Result"]["Year"], 2026);
    assert_eq!(
        list["Result"]["Holidays"].as_array().unwrap().len(),
        holiday::holidays(2026).len()
    );

    // deadline
    let appeal = invoke(
        "deadline",
        "compute-appeal-deadline",
        &json!({"ServedDate": "2026-04-20"}),
    )
    .unwrap();
    assert_eq!(appeal["Result"]["Deadline"], "2026-05-07");

    let final_appeal = invoke(
        "deadline",
        "compute-final-appeal-deadline",
        &json!({"ServedDate": "2026-04-20"}),
    )
    .unwrap();
    assert_eq!(final_appeal["Result"]["Deadline"], "2026-05-07");

    let immediate = invoke(
        "deadline",
        "compute-immediate-appeal-deadline",
        &json!({"NotifiedDate": "2026-04-20"}),
    )
    .unwrap();
    assert_eq!(immediate["Result"]["Deadline"], "2026-04-27");

    let tax_return = invoke(
        "deadline",
        "get-income-tax-return-deadline",
        &json!({"TaxYear": 2025, "NewYearGeneralHoliday": true}),
    )
    .unwrap();
    assert_eq!(tax_return["Result"]["Deadline"], "2026-03-16");

    // inheritance-tax: flag (Spouse) and nat heir counts.
    let inh_total = invoke(
        "inheritance-tax",
        "compute-total-tax",
        &json!({
            "TaxableValueTotal": 100_000_000,
            "Spouse": true,
            "BiologicalChildren": 2,
        }),
    )
    .unwrap();
    assert_eq!(inh_total["Result"]["TotalTax"], 6_300_000);

    let inh_shares = invoke(
        "inheritance-tax",
        "compute-statutory-shares",
        &json!({"Spouse": true, "BiologicalChildren": 2}),
    )
    .unwrap();
    assert_eq!(inh_shares["Result"]["Denominator"], 4);

    // delinquency-tax & interest-tax: struct-list with decimal string ("1.4"); float literal rejected.
    let delinquency = invoke(
        "delinquency-tax",
        "compute-tax",
        &json!({
            "Tax": 1_000_000,
            "LegalDueDate": "2025-03-17",
            "PaymentDate": "2025-06-17",
            "SpecialBaseRates": [{"Year": 2025, "Rate": "1.4"}],
        }),
    )
    .unwrap();
    assert_eq!(delinquency["Result"]["DelinquencyTax"], 11_300);

    let interest = invoke(
        "interest-tax",
        "compute-tax",
        &json!({
            "Tax": 1_000_000,
            "FromDate": "2025-03-17",
            "ToDate": "2025-05-31",
            "SpecialBaseRates": [{"Year": 2025, "Rate": "1.4"}],
        }),
    )
    .unwrap();
    assert_eq!(interest["Result"]["InterestTax"], 1_800);

    let float_rate = invoke(
        "interest-tax",
        "compute-tax",
        &json!({
            "Tax": 1_000_000,
            "FromDate": "2025-03-17",
            "ToDate": "2025-05-31",
            "SpecialBaseRates": [{"Year": 2025, "Rate": 1.4}],
        }),
    )
    .unwrap_err();
    assert_eq!(float_rate.code, 252);

    // penalty-tax: enum and boolean flags.
    let penalty = invoke(
        "penalty-tax",
        "compute-tax",
        &json!({
            "Kind": "underpayment",
            "Timing": "after-prediction",
            "Tax": 1_000_000,
            "TimelyTax": 500_000,
            "Fraud": false,
            "Repeated": false,
        }),
    )
    .unwrap();
    assert_eq!(penalty["Result"]["PenaltyTax"], 125_000);
}

#[test]
fn json_round_trips_amounts_larger_than_u64() {
    let amount = u128::from(u64::MAX) + 1;
    let params = json!({"Items": [
        {"Price": u64::MAX, "Rate": "standard"},
        {"Price": amount, "Rate": "standard"}
    ]});
    let out = invoke("consumption-tax", "compute-invoice-tax", &params).unwrap();
    assert_eq!(
        out["Result"]["Taxes"][0]["PriceTotal"].to_string(),
        "36893488147419103231"
    );
    assert_eq!(
        out["Result"]["TotalTax"].as_u64(),
        Some(3_689_348_814_741_910_323)
    );
}

#[test]
fn income_tax_has_an_overflow_checked_entry_point() {
    let ordinary = income_tax::compute(2025, 5_000_000, 0, 0);
    assert_eq!(
        income_tax::try_compute(2025, 5_000_000, 0, 0).unwrap(),
        ordinary
    );
    assert!(income_tax::try_compute(2025, u64::MAX, 0, 0).is_ok());
    let error = income_tax::try_compute(2025, u64::MAX, u64::MAX, u64::MAX).unwrap_err();
    assert_eq!(error.code, 254);
    assert!(error.message.contains("u64::MAX"));
}

#[test]
fn income_tax_rejects_years_before_the_rate_table() {
    let first = income_tax::MIN_SUPPORTED_YEAR;
    assert!(income_tax::try_compute(first, 5_000_000, 0, 0).is_ok());
    for year in [0, 2012, first - 1] {
        let error = income_tax::try_compute(year, 5_000_000, 0, 0).unwrap_err();
        let from_invoke =
            invoke("income-tax", "compute-tax", &json!({"TaxYear": year})).unwrap_err();
        assert_eq!(error.code, Error::CODE_OUT_OF_RANGE, "{year}");
        assert_eq!(from_invoke.code, error.code, "{year}");
    }
    assert!(std::panic::catch_unwind(|| income_tax::compute(first - 1, 0, 0, 0)).is_err());
}

#[test]
fn income_tax_matches_expected_amounts_and_invoke_at_surtax_boundaries() {
    for (year, reconstruction_tax, defense_tax, total, payable) in [
        (2015, 27_037, 0, 1_314_537, 1_314_500),
        (2026, 27_037, 0, 1_314_537, 1_314_500),
        (2027, 14_162, 12_875, 1_314_537, 1_314_500),
        (2047, 14_162, 12_875, 1_314_537, 1_314_500),
        (2048, 0, 12_875, 1_300_375, 1_300_300),
    ] {
        let tax = income_tax::compute(year, 5_000_999, 3_000_500, 10_000_999);
        for (field, actual, expected) in [
            ("ordinary_base", tax.ordinary_base, 5_000_000),
            ("retirement_base", tax.retirement_base, 3_000_000),
            ("timber_base", tax.timber_base, 10_000_000),
            ("ordinary_tax", tax.ordinary_tax, 572_500),
            ("retirement_tax", tax.retirement_tax, 202_500),
            ("timber_tax", tax.timber_tax, 512_500),
            ("income_tax", tax.income_tax, 1_287_500),
            (
                "reconstruction_tax",
                tax.reconstruction_tax,
                reconstruction_tax,
            ),
            ("defense_tax", tax.defense_tax, defense_tax),
            ("total", tax.total, total),
            ("payable", tax.payable, payable),
        ] {
            assert_eq!(actual, expected, "{year} {field}");
        }

        let out = invoke(
            "income-tax",
            "compute-tax",
            &json!({
                "TaxYear": year,
                "TaxableIncome": 5_000_999,
                "TaxableRetirementIncome": 3_000_500,
                "TaxableTimberIncome": 10_000_999,
            }),
        )
        .unwrap();
        for (step, base, tax) in [
            ("TaxableIncome", 5_000_000, 572_500),
            ("TaxableRetirementIncome", 3_000_000, 202_500),
            ("TaxableTimberIncome", 10_000_000, 512_500),
        ] {
            assert_eq!(out["Steps"][step]["Base"], base, "{year} {step}");
            assert_eq!(out["Steps"][step]["Tax"], tax, "{year} {step}");
        }
        for (key, amount) in [
            ("IncomeTax", 1_287_500),
            ("ReconstructionTax", reconstruction_tax),
            ("DefenseTax", defense_tax),
            ("Total", total),
            ("Payable", payable),
        ] {
            assert_eq!(out["Result"][key], amount, "{year} {key}");
        }
    }
}

#[test]
fn invoke_rendered_renders_text_and_table() {
    let params = r#"{"TaxYear":2025,"TaxableIncome":5000000}"#;

    let text = invoke_rendered("income-tax", "compute-tax", params, Output::Text).unwrap();
    assert!(text.contains("RESULT\t572500\t"), "{text}");

    let table = invoke_rendered("income-tax", "compute-tax", params, Output::Table).unwrap();
    assert!(table.contains("IncomeTax"), "{table}");
    assert!(table.contains("572500"), "{table}");
    assert!(table.contains('|'), "{table}");
}

#[test]
fn holidays_decode_every_row_and_kind_in_the_table_range() {
    let mut kinds = HashSet::new();
    for year in 1955..=2027 {
        assert!(holiday::year_in_range(year), "year {year}");
        let rows = holiday::holidays(year);
        assert!(!rows.is_empty(), "year {year}");
        kinds.extend(rows.into_iter().map(|row| row.kind));
    }
    assert_eq!(
        kinds,
        HashSet::from([
            holiday::Kind::National,
            holiday::Kind::TreatedAsNational,
            holiday::Kind::SpecialLaw,
            holiday::Kind::Rest,
        ])
    );

    let rows = holiday::holidays(2026);
    let labor_day = rows.iter().find(|row| (row.month, row.day) == (11, 23));
    let labor_day = labor_day.unwrap();
    assert_eq!(labor_day.name, "勤労感謝の日");
    assert_eq!(labor_day.kind, holiday::Kind::National);
}

#[test]
fn leap_days_and_the_reiwa_transition_use_the_same_calendar() {
    for (date, code) in [
        ("2023-02-29", 254),
        ("2024-2-29", 252),
        ("令和元年5月1日", 252),
        ("2028-01-01", 254),
    ] {
        let error = invoke("holiday", "check-holiday", &json!({"Date": date})).unwrap_err();
        assert_eq!(error.code, code, "{date}: {error}");
    }
    for (date, year, month, day, is_holiday) in [
        ("2024-02-29", 2024, 2, 29, false),
        ("2019-04-30", 2019, 4, 30, true),
        ("2019-05-01", 2019, 5, 1, true),
        ("1955-01-01", 1955, 1, 1, true),
        ("2027-01-01", 2027, 1, 1, true),
    ] {
        let out = invoke("holiday", "check-holiday", &json!({"Date": date})).unwrap();
        assert_eq!(
            !out["Result"]["NationalHoliday"].is_null(),
            is_holiday,
            "{date}"
        );
        assert_eq!(holiday::is_holiday(year, month, day), is_holiday, "{date}");
        assert_eq!(
            holiday::try_is_holiday(year, month, day),
            Ok(is_holiday),
            "{date}"
        );
    }
}

#[test]
fn holiday_integer_boundaries_and_wrapper_traits() {
    for year in [i64::MIN, -1, 0, 1954, 2028, i64::MAX] {
        assert!(!holiday::year_in_range(year), "year {year}");
        assert!(holiday::holidays(year).is_empty(), "year {year}");
        assert!(!holiday::is_holiday(year, 1, 1), "year {year}");
        let error = holiday::try_is_holiday(year, 1, 1).unwrap_err();
        assert_eq!(error.code, Error::CODE_OUT_OF_RANGE, "year {year}");
    }
    for (month, day) in [
        (0, 1),
        (13, 1),
        (u32::MAX, 1),
        (1, 0),
        (1, 32),
        (1, u32::MAX),
        (2, 29),
    ] {
        assert!(!holiday::is_holiday(2026, month, day), "{month}-{day}");
        let error = holiday::try_is_holiday(2026, month, day).unwrap_err();
        assert_eq!(error.code, Error::CODE_OUT_OF_RANGE, "{month}-{day}");
    }

    let mut set = HashSet::new();
    for (s, expected) in [
        ("json", Output::Json),
        ("text", Output::Text),
        ("table", Output::Table),
    ] {
        let parsed = Output::from_str(s).unwrap();
        assert_eq!(parsed, expected);
        assert_eq!(parsed.as_str(), s);
        assert_eq!(parsed.to_string(), s);
        set.insert(parsed);
    }
    assert_eq!(set.len(), 3);

    let bad_output = Output::from_str("xml").unwrap_err();
    assert_eq!(bad_output.code, 252);
    assert!(bad_output.message.contains("xml"));
    assert_eq!(
        bad_output.to_string(),
        format!("{} (exit code 252)", bad_output.message)
    );

    let err = holiday::try_is_holiday(2028, 1, 1).unwrap_err();
    let mut err_set = HashSet::new();
    err_set.insert(err.clone());
    assert!(err_set.contains(&err));
    let dyn_err: &dyn std::error::Error = &err;
    assert_eq!(
        dyn_err.to_string(),
        format!("{} (exit code 254)", err.message)
    );
}

/// Fails when the holiday table stops before the year after `CURRENT_YEAR`; run by
/// `make check-holiday-range`.
#[test]
#[ignore = "depends on the current year"]
fn holiday_table_covers_next_year() {
    let current: i64 = std::env::var("CURRENT_YEAR")
        .expect("CURRENT_YEAR is set")
        .parse()
        .expect("CURRENT_YEAR is a year");
    assert!(
        holiday::year_in_range(current + 1),
        "the holiday table does not cover {}; update lean-ritsuryo",
        current + 1
    );
}

#[test]
fn malformed_json_and_extreme_numbers_do_not_panic() {
    let huge_digits = "9".repeat(300);
    let huge_payload = format!(r#"{{"TaxYear":2026,"TaxableIncome":"{huge_digits}"}}"#);
    let out = invoke_rendered("income-tax", "compute-tax", &huge_payload, Output::Json).unwrap();
    assert!(out.contains("\"IncomeTax\""));

    let huge_year = invoke_rendered(
        "income-tax",
        "compute-tax",
        r#"{"TaxYear":"99999999999999999999999999999999999999","TaxableIncome":5000000}"#,
        Output::Json,
    )
    .unwrap();
    assert!(huge_year.contains("\"DefenseTax\""));

    for bad in [
        "",
        "{",
        "{\"TaxYear\":2026,}",
        "null",
        "true",
        "123",
        "\"text\"",
        "{\"TaxYear\":\"-1\"}",
        "{\"TaxYear\":2014}",
        "{\"TaxYear\":\"2026\\u0000\"}",
    ] {
        let err = invoke_rendered("income-tax", "compute-tax", bad, Output::Json)
            .expect_err("expected error");
        assert!(matches!(err.code, 252 | 254), "{bad:?}: {err}");
    }
}

#[test]
fn concurrent_calls_are_thread_safe() {
    std::thread::scope(|s| {
        let handles: Vec<_> = (0..4)
            .map(|tid| {
                s.spawn(move || {
                    for iter in 0..8 {
                        let year = 2020 + ((tid + iter) % 8);
                        assert!(holiday::year_in_range(i64::from(year)));
                        let hs = holiday::holidays(i64::from(year));
                        assert!(!hs.is_empty());
                        assert!(holiday::is_holiday(i64::from(year), 1, 1));

                        let tax = income_tax::compute(year, 5_000_000, 1_000_000, 2_000_000);
                        let cli = invoke(
                            "income-tax",
                            "compute-tax",
                            &json!({
                                "TaxYear": year,
                                "TaxableIncome": 5_000_000,
                                "TaxableRetirementIncome": 1_000_000,
                                "TaxableTimberIncome": 2_000_000,
                            }),
                        )
                        .unwrap();
                        assert_eq!(cli["Result"]["Payable"], tax.payable);

                        let desc = describe();
                        assert!(desc.starts_with('['));
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
    });
}
