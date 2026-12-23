use std::collections::HashSet;
use std::str::FromStr;

use ritsuryo::{Error, Output, describe, holiday, income_tax, invoke, invoke_rendered};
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
fn income_tax_matches_expected_amounts_and_invoke_at_surtax_boundaries() {
    for (year, reconstruction_tax, defense_tax, total, payable) in [
        (2012, 0, 0, 1_287_500, 1_287_500),
        (2013, 27_037, 0, 1_314_537, 1_314_500),
        (2015, 27_037, 0, 1_314_537, 1_314_500),
        (2026, 27_037, 0, 1_314_537, 1_314_500),
        (2027, 14_162, 12_875, 1_314_537, 1_314_500),
        (2047, 14_162, 12_875, 1_314_537, 1_314_500),
        (2048, 0, 12_875, 1_300_375, 1_300_300),
    ] {
        let expected = income_tax::IncomeTax {
            ordinary_base: 5_000_000,
            retirement_base: 3_000_000,
            timber_base: 10_000_000,
            ordinary_tax: 572_500,
            retirement_tax: 202_500,
            timber_tax: 512_500,
            income_tax: 1_287_500,
            reconstruction_tax,
            defense_tax,
            total,
            payable,
        };
        assert_eq!(
            income_tax::compute(year, 5_000_999, 3_000_500, 10_000_999),
            expected,
            "year {year}"
        );

        // The command supports tax years from 2015.
        if year < 2015 {
            continue;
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

    assert!(holiday::holidays(2026).contains(&holiday::Holiday {
        month: 11,
        day: 23,
        name: "勤労感謝の日".to_string(),
        kind: holiday::Kind::National,
    }));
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
    }
}

#[test]
fn holiday_integer_boundaries_and_wrapper_traits() {
    for year in [i64::MIN, -1, 0, 1954, 2028, i64::MAX] {
        assert!(!holiday::year_in_range(year), "year {year}");
        assert!(holiday::holidays(year).is_empty(), "year {year}");
        assert!(!holiday::is_holiday(year, 1, 1), "year {year}");
    }
    for (month, day) in [
        (0, 1),
        (13, 1),
        (u32::MAX, 1),
        (1, 0),
        (1, 32),
        (1, u32::MAX),
    ] {
        assert!(!holiday::is_holiday(2026, month, day), "{month}-{day}");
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

    let err = Error {
        code: 254,
        message: "out of range".to_string(),
    };
    let mut err_set = HashSet::new();
    err_set.insert(err.clone());
    assert!(err_set.contains(&err));
    let dyn_err: &dyn std::error::Error = &err;
    assert_eq!(dyn_err.to_string(), "out of range (exit code 254)");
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
