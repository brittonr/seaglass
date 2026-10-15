//! Cross-component connector compatibility tests.

pub use seaglass_connector_duckdb::*;
pub use seaglass_connector_http_webhook::*;
pub use seaglass_connector_local_file::*;
pub use seaglass_connector_postgres::*;
pub use seaglass_connector_s3::*;
pub use seaglass_provider_extism::*;
pub use seaglass_transform_registry::*;

pub mod adapters {
    pub mod local_file {
        pub use seaglass_connector_local_file::*;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    include!("tests/support.rs");
    include!("tests/registry.rs");
    include!("tests/extismplan.rs");
    include!("tests/extismendpoint.rs");
    include!("tests/duckdbsupport.rs");
    include!("tests/duckdbpolicy.rs");
    include!("tests/duckdbread.rs");
    include!("tests/duckdbwrite.rs");
    include!("tests/localfilesupport.rs");
    include!("tests/localfileio.rs");
    include!("tests/localfilepolicy.rs");
    include!("tests/httpsupport.rs");
    include!("tests/httpbasic.rs");
    include!("tests/httppolicy.rs");
    include!("tests/httpfailure.rs");
    include!("tests/httpshape.rs");
    include!("tests/httpdenial.rs");
    include!("tests/httpbounds.rs");
}
