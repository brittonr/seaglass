//! Iterative bounded LCS minimal line diff and unified-diff formatting for `.ncl` sources.

const MAX_LCS_CELLS: usize = 65_536;

struct MiddleSlicePair<'a> {
    prefix_len: usize,
    before_mid: &'a [&'a str],
    after_mid: &'a [&'a str],
}

struct PatchAccumulator<'a> {
    patches: Vec<super::NickelSyncPatch>,
    start_idx: Option<usize>,
    before_lines: Vec<&'a str>,
    after_lines: Vec<&'a str>,
}

impl PatchAccumulator<'_> {
    fn flush(&mut self) {
        if let Some(start_idx) = self.start_idx.take() {
            if !self.before_lines.is_empty() || !self.after_lines.is_empty() {
                self.patches.push(build_patch(
                    start_idx,
                    &self.before_lines,
                    &self.after_lines,
                ));
                self.before_lines.clear();
                self.after_lines.clear();
            }
        }
    }
}

/// Compute minimal deterministic line-level diff hunks between `before` and `after`.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        reason = "public API signature compute_minimal_line_diff(before, after) is fixed by spec"
    )
)]
pub fn compute_minimal_line_diff(before: &str, after: &str) -> Vec<super::NickelSyncPatch> {
    if before == after {
        return Vec::new();
    }
    let before_lines = super::split_source_lines(before);
    let after_lines = super::split_source_lines(after);
    let (prefix_len, suffix_len) = common_prefix_suffix(&before_lines, &after_lines);
    let a_end = before_lines.len().saturating_sub(suffix_len);
    let b_end = after_lines.len().saturating_sub(suffix_len);
    debug_assert!(prefix_len <= a_end);
    debug_assert!(prefix_len <= b_end);
    let pair = MiddleSlicePair {
        prefix_len,
        before_mid: &before_lines[prefix_len..a_end],
        after_mid: &after_lines[prefix_len..b_end],
    };
    if pair.before_mid.is_empty() && pair.after_mid.is_empty() {
        return Vec::new();
    }
    if pair.before_mid.len().saturating_mul(pair.after_mid.len()) > MAX_LCS_CELLS {
        return vec![build_patch(
            pair.prefix_len,
            pair.before_mid,
            pair.after_mid,
        )];
    }
    compute_lcs_patches(&pair)
}

/// Format minimal patches into a deterministic git-style unified diff preview string.
pub fn format_unified_diff(patches: &[super::NickelSyncPatch]) -> String {
    let mut out = String::with_capacity(patches.len().saturating_mul(64));
    for patch in patches {
        debug_assert_ne!(patch.digest_b3, "");
        let header = format!(
            "@@ -{},{} +{},{} @@\n",
            patch.line_start,
            patch.before_lines.len(),
            patch.line_start,
            patch.after_lines.len()
        );
        out.push_str(&header);
        for line in &patch.before_lines {
            out.push('-');
            out.push_str(line);
            out.push('\n');
        }
        for line in &patch.after_lines {
            out.push('+');
            out.push_str(line);
            out.push('\n');
        }
    }
    debug_assert!(patches.is_empty() || !out.is_empty());
    out
}

fn common_prefix_suffix(before: &[&str], after: &[&str]) -> (usize, usize) {
    let min_len = before.len().min(after.len());
    let mut prefix = 0;
    while prefix < min_len && before[prefix] == after[prefix] {
        prefix = prefix.saturating_add(1);
    }
    let remaining = min_len.saturating_sub(prefix);
    let mut suffix = 0;
    while suffix < remaining
        && before[before.len().saturating_sub(suffix.saturating_add(1))]
            == after[after.len().saturating_sub(suffix.saturating_add(1))]
    {
        suffix = suffix.saturating_add(1);
    }
    debug_assert!(prefix.saturating_add(suffix) <= min_len);
    (prefix, suffix)
}

fn compute_lcs_patches(pair: &MiddleSlicePair<'_>) -> Vec<super::NickelSyncPatch> {
    let rows = pair.before_mid.len();
    let cols_count = pair.after_mid.len();
    let stride = cols_count.saturating_add(1);
    let table_len = rows.saturating_add(1).saturating_mul(stride);
    let mut dp = vec![0_u32; table_len];
    debug_assert_eq!(dp.len(), table_len);
    debug_assert!(stride >= 1);
    for i in (0..rows).rev() {
        for j in (0..cols_count).rev() {
            let idx = i.saturating_mul(stride).saturating_add(j);
            if pair.before_mid[i] == pair.after_mid[j] {
                let diag = i
                    .saturating_add(1)
                    .saturating_mul(stride)
                    .saturating_add(j.saturating_add(1));
                dp[idx] = dp[diag].saturating_add(1);
            } else {
                let down = i.saturating_add(1).saturating_mul(stride).saturating_add(j);
                let right = i.saturating_mul(stride).saturating_add(j.saturating_add(1));
                dp[idx] = dp[down].max(dp[right]);
            }
        }
    }
    collect_patches_from_table(pair, &dp, stride)
}

fn collect_patches_from_table(
    pair: &MiddleSlicePair<'_>,
    dp: &[u32],
    stride: usize,
) -> Vec<super::NickelSyncPatch> {
    let rows = pair.before_mid.len();
    let cols_count = pair.after_mid.len();
    let mut i = 0;
    let mut j = 0;
    let mut acc = PatchAccumulator {
        patches: Vec::with_capacity(rows.max(cols_count).min(64)),
        start_idx: None,
        before_lines: Vec::with_capacity(rows),
        after_lines: Vec::with_capacity(cols_count),
    };
    debug_assert_eq!(dp.len(), rows.saturating_add(1).saturating_mul(stride));
    debug_assert!(stride > cols_count);

    while i < rows || j < cols_count {
        if i < rows && j < cols_count && pair.before_mid[i] == pair.after_mid[j] {
            acc.flush();
            i = i.saturating_add(1);
            j = j.saturating_add(1);
        } else {
            if acc.start_idx.is_none() {
                acc.start_idx = Some(pair.prefix_len.saturating_add(i));
            }
            let should_take_before = if i >= rows {
                false
            } else if j >= cols_count {
                true
            } else {
                let down = i.saturating_add(1).saturating_mul(stride).saturating_add(j);
                let right = i.saturating_mul(stride).saturating_add(j.saturating_add(1));
                dp[down] >= dp[right]
            };
            if should_take_before {
                acc.before_lines.push(pair.before_mid[i]);
                i = i.saturating_add(1);
            } else {
                acc.after_lines.push(pair.after_mid[j]);
                j = j.saturating_add(1);
            }
        }
    }
    acc.flush();
    acc.patches
}

fn build_patch(start_idx: usize, before: &[&str], after: &[&str]) -> super::NickelSyncPatch {
    let line_start = super::usize_to_u32(start_idx.saturating_add(1));
    let line_end = if before.is_empty() {
        super::usize_to_u32(start_idx)
    } else {
        super::usize_to_u32(start_idx.saturating_add(before.len()))
    };
    let before_lines: Vec<String> = before.iter().map(|s| (*s).to_string()).collect();
    let after_lines: Vec<String> = after.iter().map(|s| (*s).to_string()).collect();
    let span = super::PatchLineSpan {
        line_start,
        line_end,
    };
    let digest_b3 = super::compute_patch_digest(span, &before_lines, &after_lines);
    debug_assert_eq!(digest_b3.len(), 64);
    debug_assert!(line_start >= 1);
    super::NickelSyncPatch {
        line_start,
        line_end,
        before_lines,
        after_lines,
        digest_b3,
    }
}
