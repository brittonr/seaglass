#[cfg(test)]
mod tests {
    use super::*;

    include!("tests/support.rs");
    include!("tests/fixtures.rs");
    include!("tests/rows.rs");
    include!("tests/adapter.rs");
    include!("tests/provider.rs");
    include!("tests/incremental.rs");
    include!("tests/write.rs");
    include!("tests/failure.rs");
    include!("tests/upsert.rs");
}
