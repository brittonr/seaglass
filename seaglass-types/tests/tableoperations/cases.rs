use super::*;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "Rust test harness entry points cannot be const functions"
    )
)]
#[test]
fn numeric_summary_of_ints() {
    let Some(dataframe) = dataframe_or_return(
        df! { "val" => &[10i32, 20, 30] },
        "build numeric summary dataframe",
    ) else {
        return;
    };
    let summaries = get_numeric_summary(&dataframe);
    assert_eq!(summaries.len(), 1);
    let (name, min, max, mean) = &summaries[0];
    assert_eq!(name, "val");
    assert!((min - 10.0).abs() < f64::EPSILON);
    assert!((max - 30.0).abs() < f64::EPSILON);
    assert!((mean - 20.0).abs() < f64::EPSILON);
}

#[test]
fn numeric_summary_skips_string_columns() {
    let Some(dataframe) = dataframe_or_return(
        df! {
            "name" => &["Alice", "Bob"],
            "age" => &[30i32, 25],
        },
        "build mixed summary dataframe",
    ) else {
        return;
    };
    let summaries = get_numeric_summary(&dataframe);
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].0, "age");
}

#[test]
fn filter_string_equality() {
    let Some(dataframe) = dataframe_or_return(
        df! {
            "name" => &["Alice", "Bob", "Alice"],
            "score" => &[90i32, 80, 70],
        },
        "build string filter dataframe",
    ) else {
        return;
    };
    let Some(filtered) = ok_or_return(
        filter_dataframe(
            &dataframe,
            FilterCondition {
                column_name: "name",
                operator: "==",
                value: "Alice",
            },
        ),
        "filter rows by string equality",
    ) else {
        return;
    };
    assert_eq!(filtered.height(), 2);
    let Some(first_name) = column_string_value_or_return(
        &filtered,
        CellRead {
            column_name: "name",
            row_index: 0,
            context: "read first filtered name",
        },
    ) else {
        return;
    };
    let Some(second_score) = column_i32_value_or_return(
        &filtered,
        CellRead {
            column_name: "score",
            row_index: 1,
            context: "read second filtered score",
        },
    ) else {
        return;
    };
    assert_eq!(first_name, "Alice");
    assert_eq!(second_score, 70);
}

#[test]
fn filter_numeric_greater_than() {
    let Some(dataframe) = dataframe_or_return(
        df! { "val" => &[10i32, 20, 30, 40] },
        "build numeric greater-than dataframe",
    ) else {
        return;
    };
    let Some(filtered) = ok_or_return(
        filter_dataframe(
            &dataframe,
            FilterCondition {
                column_name: "val",
                operator: ">",
                value: "25",
            },
        ),
        "filter numeric greater than",
    ) else {
        return;
    };
    assert_eq!(filtered.height(), 2);
    assert!(filtered.column("val").is_ok());
}

#[test]
fn filter_numeric_less_than() {
    let Some(dataframe) = dataframe_or_return(
        df! { "val" => &[10i32, 20, 30, 40] },
        "build numeric less-than dataframe",
    ) else {
        return;
    };
    let Some(filtered) = ok_or_return(
        filter_dataframe(
            &dataframe,
            FilterCondition {
                column_name: "val",
                operator: "<",
                value: "25",
            },
        ),
        "filter numeric less than",
    ) else {
        return;
    };
    assert_eq!(filtered.height(), 2);
    assert!(filtered.column("val").is_ok());
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "Rust test harness entry points cannot be const functions"
    )
)]
#[test]
fn filter_invalid_column_error() {
    let Some(dataframe) =
        dataframe_or_return(df! { "val" => &[1i32] }, "build invalid-column dataframe")
    else {
        return;
    };
    assert!(matches!(
        filter_dataframe(&dataframe, FilterCondition { column_name: "nonexistent", operator: "==", value: "x" }),
        Err(DataFrameError::InvalidColumn(column)) if column == "nonexistent"
    ));
}

#[test]
fn filter_unknown_operator_error() {
    let Some(dataframe) =
        dataframe_or_return(df! { "name" => &["a"] }, "build unknown-operator dataframe")
    else {
        return;
    };
    assert!(filter_dataframe(
        &dataframe,
        FilterCondition {
            column_name: "name",
            operator: "~=",
            value: "a"
        }
    )
    .is_err());
}

#[test]
fn sort_ascending() {
    let Some(dataframe) = dataframe_or_return(
        df! { "val" => &[3i32, 1, 2] },
        "build ascending sort dataframe",
    ) else {
        return;
    };
    let Some(sorted) = ok_or_return(sort_dataframe(&dataframe, "val", false), "sort ascending")
    else {
        return;
    };
    let Some(values) = column_i32_values_or_return(
        &sorted,
        ColumnValuesRead {
            column_name: "val",
            context: "collect ascending values",
        },
    ) else {
        return;
    };
    assert_eq!(values, vec![1, 2, 3]);
    assert_eq!(values.len(), SORTED_VALUE_COUNT);
}

#[test]
fn sort_descending() {
    let Some(dataframe) = dataframe_or_return(
        df! { "val" => &[3i32, 1, 2] },
        "build descending sort dataframe",
    ) else {
        return;
    };
    let Some(sorted) = ok_or_return(sort_dataframe(&dataframe, "val", true), "sort descending")
    else {
        return;
    };
    let Some(values) = column_i32_values_or_return(
        &sorted,
        ColumnValuesRead {
            column_name: "val",
            context: "collect descending values",
        },
    ) else {
        return;
    };
    assert_eq!(values, vec![3, 2, 1]);
    assert_eq!(values.len(), SORTED_VALUE_COUNT);
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "Rust test harness entry points cannot be const functions"
    )
)]
#[test]
fn sort_invalid_column_error() {
    let Some(dataframe) =
        dataframe_or_return(df! { "val" => &[1i32] }, "build invalid sort dataframe")
    else {
        return;
    };
    assert!(matches!(
        sort_dataframe(&dataframe, "missing", false),
        Err(DataFrameError::InvalidColumn(column)) if column == "missing"
    ));
}

#[test]
fn unique_values_deduplicates() {
    const EXPECTED_UNIQUE_COUNT: usize = 3;

    let Some(dataframe) = dataframe_or_return(
        df! { "color" => &["red", "blue", "red", "green", "blue"] },
        "build unique-values dataframe",
    ) else {
        return;
    };
    let Some(uniques) = ok_or_return(get_unique_values(&dataframe, "color"), "get unique values")
    else {
        return;
    };
    assert_eq!(uniques.len(), EXPECTED_UNIQUE_COUNT);
    assert_eq!(uniques, vec!["blue", "green", "red"]);
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "Rust test harness entry points cannot be const functions"
    )
)]
#[test]
fn unique_invalid_column_error() {
    let Some(dataframe) = dataframe_or_return(
        df! { "x" => &[1i32] },
        "build unique invalid-column dataframe",
    ) else {
        return;
    };
    assert!(matches!(
        get_unique_values(&dataframe, "missing"),
        Err(DataFrameError::InvalidColumn(column)) if column == "missing"
    ));
}
