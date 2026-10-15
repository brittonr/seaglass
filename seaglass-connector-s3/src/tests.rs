#[cfg(all(test, feature = "object-store-s3-adapter"))]
mod tests {
    include!("tests/support.rs");
    include!("tests/requests.rs");
    include!("tests/manifest.rs");
    include!("tests/client.rs");
    include!("tests/io.rs");
    include!("tests/inventory.rs");
    include!("tests/incremental.rs");
    include!("tests/incrementaldenial.rs");
    include!("tests/inventorydenial.rs");
    include!("tests/policydenial.rs");
    include!("tests/sink.rs");
    include!("tests/sinkdenial.rs");
    include!("tests/failure.rs");
}
