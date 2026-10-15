#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::underscore_in_module_filename,
        reason = "property-test harness keeps macro imports and bounded fixture conversions for Hegel discoverability"
    )
)]

use hegel::generators::*;
use hegel::TestCase;
use tiered_cache::forecast::{AccessPredictor, MAX_PREDICTOR_PATTERNS, MAX_TRANSITIONS_PER_KEY};

const FLOAT_ONE: f64 = 1.0;
const FLOAT_TOLERANCE: f64 = 1e-9;

fn key_gen() -> impl hegel::Generator<String> {
    text().min_size(1).max_size(10)
}

#[hegel::test]
fn predictions_bounded_zero_to_one(tc: TestCase) {
    let mut predictor = AccessPredictor::new();
    let from = tc.draw(key_gen());
    let n = tc.draw(integers::<u32>().min_value(1).max_value(20));

    for _ in 0..n {
        let to = tc.draw(key_gen());
        predictor.record_access(Some(&from), &to);
    }

    for (_, confidence) in predictor.predict_all(&from) {
        assert!(
            (0.0..=1.0).contains(&confidence),
            "confidence {confidence} out of [0, 1]"
        );
    }
}

#[hegel::test]
fn predictions_sum_to_at_most_one(tc: TestCase) {
    let mut predictor = AccessPredictor::new();
    let from = tc.draw(key_gen());
    let n = tc.draw(integers::<u32>().min_value(1).max_value(30));

    for _ in 0..n {
        let to = tc.draw(key_gen());
        predictor.record_access(Some(&from), &to);
    }

    let sum: f64 = predictor.predict_all(&from).iter().map(|(_, c)| c).sum();
    assert!(
        sum <= FLOAT_ONE + FLOAT_TOLERANCE,
        "prediction confidences sum to {sum}, should be <= {FLOAT_ONE}"
    );
}

#[hegel::test]
fn pattern_count_bounded(tc: TestCase) {
    let mut predictor = AccessPredictor::new();
    let n = tc.draw(integers::<u32>().min_value(1).max_value(2000));

    for i in 0..n {
        predictor.record_access(Some(&format!("from_{i}")), "to");
    }

    assert!(
        predictor.pattern_count() <= MAX_PREDICTOR_PATTERNS,
        "pattern count {} exceeds MAX {}",
        predictor.pattern_count(),
        MAX_PREDICTOR_PATTERNS
    );
}

#[hegel::test]
fn transitions_per_key_bounded(tc: TestCase) {
    let mut predictor = AccessPredictor::new();
    let from = tc.draw(key_gen());
    let n = tc.draw(integers::<u32>().min_value(1).max_value(200));

    for i in 0..n {
        predictor.record_access(Some(&from), &format!("to_{i}"));
    }

    let predictions = predictor.predict_all(&from);
    let max_transitions_result = usize::try_from(MAX_TRANSITIONS_PER_KEY);
    assert!(
        max_transitions_result.is_ok(),
        "max transitions should fit usize on supported targets: {max_transitions_result:?}"
    );
    let max_transitions = match max_transitions_result {
        Ok(value) => value,
        Err(_) => return,
    };
    assert!(
        predictions.len() <= max_transitions,
        "transitions {} exceeds MAX {}",
        predictions.len(),
        MAX_TRANSITIONS_PER_KEY
    );
}

#[hegel::test]
fn none_from_records_nothing(tc: TestCase) {
    let mut predictor = AccessPredictor::new();
    let n = tc.draw(integers::<u32>().min_value(1).max_value(50));

    for _ in 0..n {
        let to = tc.draw(key_gen());
        predictor.record_access(None, &to);
    }

    assert_eq!(
        predictor.pattern_count(),
        0,
        "None 'from' should record no transitions"
    );
}

#[hegel::test]
fn clear_resets_everything(tc: TestCase) {
    let mut predictor = AccessPredictor::new();
    let n = tc.draw(integers::<u32>().min_value(1).max_value(30));

    for i in 0..n {
        predictor.record_access(Some(&format!("f{i}")), &format!("t{i}"));
    }

    predictor.clear();
    assert_eq!(predictor.pattern_count(), 0, "clear should empty patterns");
}

#[hegel::test]
fn predict_next_subset_of_predict_all(tc: TestCase) {
    let threshold = tc.draw(
        floats::<f64>()
            .min_value(0.0)
            .max_value(1.0)
            .allow_nan(false),
    );
    let mut predictor = AccessPredictor::with_confidence_threshold(threshold);

    let from = tc.draw(key_gen());
    let n = tc.draw(integers::<u32>().min_value(1).max_value(20));

    for _ in 0..n {
        let to = tc.draw(key_gen());
        predictor.record_access(Some(&from), &to);
    }

    let filtered = predictor.predict_next(&from);
    let all = predictor.predict_all(&from);

    assert!(
        filtered.len() <= all.len(),
        "filtered predictions ({}) should be <= all predictions ({})",
        filtered.len(),
        all.len()
    );

    // Every filtered prediction must appear in all
    for (key, _) in &filtered {
        assert!(
            all.iter().any(|(k, _)| k == key),
            "filtered key '{key}' missing from predict_all"
        );
    }
}

#[hegel::test]
fn repeated_transitions_increase_confidence(tc: TestCase) {
    let mut predictor = AccessPredictor::with_confidence_threshold(0.0);
    let from = tc.draw(key_gen());
    let target = tc.draw(key_gen());
    tc.assume(!from.is_empty() && !target.is_empty());

    // Add one distractor transition
    let distractor = format!("{target}_other");
    predictor.record_access(Some(&from), &distractor);

    // Record target once, get baseline
    predictor.record_access(Some(&from), &target);
    let conf_after_one = predictor
        .predict_all(&from)
        .iter()
        .find(|(k, _)| k == &target)
        .map_or(0.0, |(_, confidence)| *confidence);

    // Record target 10 more times
    for _ in 0..10 {
        predictor.record_access(Some(&from), &target);
    }

    let conf_after_many = predictor
        .predict_all(&from)
        .iter()
        .find(|(k, _)| k == &target)
        .map_or(0.0, |(_, confidence)| *confidence);

    assert!(
        conf_after_many >= conf_after_one,
        "more repetitions should not decrease confidence: {conf_after_one} -> {conf_after_many}"
    );
}
