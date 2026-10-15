const METRIC_COUNT: u64 = 3;
const NULL_COUNT: u64 = 1;
const UNIQUE_COUNT: u64 = 2;
const METRIC_MEAN: f64 = 2.0;

#[test]
fn statistical_metrics_preserve_validation_owned_facts() {
    let metrics = seaglass_validation_core::advanced::StatisticalMetrics {
        count: METRIC_COUNT,
        null_count: NULL_COUNT,
        unique_count: UNIQUE_COUNT,
        mean: Some(METRIC_MEAN),
        median: None,
        std_dev: None,
        min: None,
        max: None,
        percentiles: std::collections::HashMap::new(),
        outliers: Vec::new(),
        value_distribution: std::collections::HashMap::new(),
    };

    assert_eq!(metrics.count, METRIC_COUNT);
    assert_eq!(metrics.null_count, NULL_COUNT);
    assert_eq!(metrics.mean, Some(METRIC_MEAN));
}

#[test]
fn statistical_bounds_allow_no_outlier_method() {
    let bounds = seaglass_validation_core::advanced::StatisticalBounds {
        z_score_threshold: None,
        iqr_multiplier: None,
        percentile_bounds: None,
    };

    assert_eq!(bounds.z_score_threshold, None);
    assert_eq!(bounds.iqr_multiplier, None);
}
