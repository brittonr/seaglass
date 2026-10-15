pub(super) struct Texts {
    pub(super) policy: String,
    pub(super) harness: String,
    pub(super) harness_doc: String,
    pub(super) script: String,
    pub(super) bin: String,
}

pub(super) fn read_texts(repo_root: &std::path::Path) -> super::Result<Texts> {
    debug_assert!(!repo_root.as_os_str().is_empty());

    Ok(Texts {
        policy: super::read_repo_file(repo_root, super::POLICY_PATH)?,
        harness: super::read_repo_file(repo_root, super::FULL_HARNESS_PATH)?,
        harness_doc: super::read_repo_file(repo_root, super::FULL_HARNESS_DOC_PATH)?,
        script: super::read_repo_file(repo_root, super::CHECK_SCRIPT_PATH)?,
        bin: super::read_repo_file(repo_root, super::CHECK_BIN_PATH)?,
    })
}

pub(super) fn thresholds(policy: &str) -> super::Result<super::Thresholds> {
    debug_assert!(!policy.is_empty());

    Ok(super::Thresholds {
        lines_percent: threshold(
            policy,
            ThresholdField {
                name: super::LINE_THRESHOLD_FIELD,
            },
        )?,
        functions_percent: threshold(
            policy,
            ThresholdField {
                name: super::FUNCTION_THRESHOLD_FIELD,
            },
        )?,
        regions_percent: threshold(
            policy,
            ThresholdField {
                name: super::REGION_THRESHOLD_FIELD,
            },
        )?,
    })
}

#[derive(Clone, Copy)]
struct ThresholdField {
    name: &'static str,
}

fn threshold(policy_text: &str, threshold_field: ThresholdField) -> super::Result<f64> {
    debug_assert!(!policy_text.is_empty());
    debug_assert!(!threshold_field.name.is_empty());

    let marker = format!("{} = ", threshold_field.name);
    let marker_start = policy_text
        .find(&marker)
        .ok_or(super::Error::MissingThreshold {
            field: threshold_field.name,
        })?;
    let value_start =
        marker_start
            .checked_add(marker.len())
            .ok_or(super::Error::ThresholdOffsetOverflow {
                field: threshold_field.name,
            })?;
    let value = policy_text[value_start..]
        .lines()
        .next()
        .unwrap_or_default()
        .trim()
        .trim_end_matches(',')
        .to_string();
    value
        .parse::<f64>()
        .map_err(|_| super::Error::InvalidThreshold {
            field: threshold_field.name,
            value,
        })
}
