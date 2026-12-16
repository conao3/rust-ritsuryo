use ritsuryo::{Output, describe, holiday, income_tax, invoke, invoke_rendered};
use serde_json::{Value, json};

#[test]
fn describe_exposes_input_types_used_by_invoke() {
    let commands: Vec<Value> = serde_json::from_str(&describe()).unwrap();
    let invoice = commands
        .iter()
        .find(|command| command["Name"] == "consumption-tax")
        .unwrap()["Subcommands"]
        .as_array()
        .unwrap()
        .iter()
        .find(|command| command["Name"] == "compute-invoice-tax")
        .unwrap();
    let items = invoice["Params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["Key"] == "Items")
        .unwrap();
    assert_eq!(items["Name"], "items");
    assert_eq!(items["Required"], true);
    assert_eq!(
        items["Type"],
        json!({
            "Kind": "struct-list",
            "Fields": [
                {"Name": "Price", "Type": {"Kind": "nat"}},
                {"Name": "Rate", "Type": {"Kind": "enum", "Values": ["standard", "reduced"]}},
            ]
        })
    );
}

#[test]
fn usage_errors_do_not_run_the_calculation() {
    for (params, message) in [
        (r#"{"TaxYear":2025,"TaxableIncome":01}"#, "JSON"),
        (r#"{"TaxYear":2025,"TaxableIncome":1e3}"#, "JSON"),
        ("[]", "JSON"),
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
