use super::*;

const JSON_TEMPLATE: &str = r#"{
  "data": [
    {
      "totals": {
        "lines": { "percent": 80.0 },
        "functions": { "percent": 70.0 },
        "regions": { "percent": 60.0 }
      }
    }
  ]
}"#;

#[test]
fn accepts_summary_above_thresholds() {
    let observed = json::observed(JSON_TEMPLATE).expect("coverage JSON parses");
    let thresholds = Thresholds {
        lines_percent: 79.0,
        functions_percent: 69.0,
        regions_percent: 59.0,
    };

    validate::observed_against_thresholds(observed, thresholds)
        .expect("coverage is above thresholds");

    assert_eq!(observed.lines_percent, 80.0);
    assert_eq!(observed.functions_percent, 70.0);
    assert_eq!(observed.regions_percent, 60.0);
}

#[test]
fn rejects_summary_below_thresholds() {
    let observed = json::observed(JSON_TEMPLATE).expect("coverage JSON parses");
    let thresholds = Thresholds {
        lines_percent: 81.0,
        functions_percent: 69.0,
        regions_percent: 59.0,
    };

    let error = validate::observed_against_thresholds(observed, thresholds)
        .expect_err("line threshold should fail");

    assert!(error.to_string().contains("lines"));
    assert!(error.to_string().contains("80.00"));
    assert!(error.to_string().contains("81.00"));
}

#[test]
fn rejects_empty_summary_data() {
    let error = json::observed(r#"{ "data": [] }"#).expect_err("empty data should fail");

    assert!(matches!(error, Error::EmptySummary));
}

#[test]
fn parses_policy_thresholds() {
    let text = r#"
thresholds = {
  lines_percent = 10.5,
  functions_percent = 20.25,
  regions_percent = 30.75,
},
"#;

    let thresholds = policy::thresholds(text).expect("thresholds parse");

    assert_eq!(thresholds.lines_percent, 10.5);
    assert_eq!(thresholds.functions_percent, 20.25);
    assert_eq!(thresholds.regions_percent, 30.75);
}

#[test]
fn rejects_missing_policy_threshold() {
    let error = policy::thresholds("lines_percent = 10.0,").expect_err("missing fields fail");

    assert!(error.to_string().contains(FUNCTION_THRESHOLD_FIELD));
}
