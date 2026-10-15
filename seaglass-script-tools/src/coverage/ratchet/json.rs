#[derive(Debug, serde::Deserialize)]
struct Summary {
    data: Vec<Data>,
}

#[derive(Debug, serde::Deserialize)]
struct Data {
    totals: Totals,
}

#[derive(Debug, serde::Deserialize)]
struct Totals {
    lines: Percent,
    functions: Percent,
    regions: Percent,
}

#[derive(Debug, serde::Deserialize)]
struct Percent {
    percent: f64,
}

pub(super) fn observed(text: &str) -> super::Result<super::Observed> {
    debug_assert!(!text.is_empty());

    let summary: Summary =
        serde_json::from_str(text).map_err(|source| super::Error::InvalidSummaryJson { source })?;
    let data = summary.data.first().ok_or(super::Error::EmptySummary)?;
    Ok(super::Observed {
        lines_percent: data.totals.lines.percent,
        functions_percent: data.totals.functions.percent,
        regions_percent: data.totals.regions.percent,
    })
}
