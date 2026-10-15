pub(super) fn timeline_index(index: usize) -> Result<u64, String> {
    let widened =
        u128::try_from(index).map_err(|_| format!("History index {index} does not fit in u128"))?;
    timeline_index_from_u128(widened)
}

fn timeline_index_from_u128(index: u128) -> Result<u64, String> {
    u64::try_from(index).map_err(|_| format!("History index {index} does not fit in u64"))
}

#[cfg(test)]
mod tests {
    const VALID_INDEX: usize = 7;
    const OVERSIZED_INDEX: u128 = u64::MAX as u128 + 1;

    #[test]
    fn timeline_index_accepts_valid_index() {
        assert_eq!(super::timeline_index(VALID_INDEX), Ok(VALID_INDEX as u64));
    }

    #[test]
    fn timeline_index_from_u128_rejects_oversized_index() {
        let error = super::timeline_index_from_u128(OVERSIZED_INDEX)
            .expect_err("oversized index must fail");

        assert!(error.contains("does not fit in u64"));
    }
}
