type Error = crate::cli::errors::Error;
type Outcome<T> = crate::cli::errors::Result<T>;
type SuccessReceipt = seaglass_runtime::executor_compat::ExecutionReceipt;
type FailureReceipt = seaglass_runtime::executor_compat::ExecutionFailureReceipt;

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum Artifact {
    Success(Box<SuccessReceipt>),
    Failure(Box<FailureReceipt>),
}

impl Artifact {
    #[allow(
        dead_code,
        reason = "the compatibility CLI compiles this shared shell without runner failure reports"
    )]
    pub fn validation_details_truncated(&self) -> bool {
        let nodes = match self {
            Self::Success(receipt) => receipt.nodes.as_slice(),
            Self::Failure(receipt) => receipt.nodes.as_slice(),
        };
        nodes.iter().any(|node| node.validation_details_truncated)
    }

    #[allow(
        dead_code,
        reason = "the compatibility CLI compiles this shared shell without runner failure reports"
    )]
    pub fn validation_counts(&self) -> (usize, usize) {
        let nodes = match self {
            Self::Success(receipt) => receipt.nodes.as_slice(),
            Self::Failure(receipt) => receipt.nodes.as_slice(),
        };
        nodes.iter().fold((0, 0), |(errors, warnings), node| {
            (
                errors.saturating_add(node.validation_error_count),
                warnings.saturating_add(node.validation_warning_count),
            )
        })
    }

    #[allow(
        dead_code,
        reason = "the compatibility CLI compiles this shared shell without runner failure reports"
    )]
    pub fn provider_sources(&self) -> &[seaglass_runtime::executor_compat::ProviderSourceReceipt] {
        match self {
            Self::Success(receipt) => receipt.provider_sources.as_slice(),
            Self::Failure(receipt) => receipt.provider_sources.as_slice(),
        }
    }

    #[allow(
        dead_code,
        reason = "the compatibility CLI compiles this shared shell without runner failure reports"
    )]
    pub fn provider_transforms(
        &self,
    ) -> &[seaglass_runtime::executor_compat::ProviderTransformReceipt] {
        match self {
            Self::Success(receipt) => receipt.provider_transforms.as_slice(),
            Self::Failure(receipt) => receipt.provider_transforms.as_slice(),
        }
    }

    #[allow(
        dead_code,
        reason = "the compatibility CLI compiles this shared shell without runner failure reports"
    )]
    pub fn provider_sinks(&self) -> &[seaglass_runtime::executor_compat::ProviderSinkReceipt] {
        match self {
            Self::Success(receipt) => receipt.provider_sinks.as_slice(),
            Self::Failure(receipt) => receipt.provider_sinks.as_slice(),
        }
    }
}

#[allow(dead_code)]
pub fn write_if_requested(
    path: Option<&str>,
    receipt: &Artifact,
) -> Option<std::result::Result<(), Error>> {
    path.map(|path| write(path, receipt))
}

pub fn write_serializable_if_requested<T>(path: Option<&str>, receipt: &T) -> Outcome<()>
where
    T: serde::Serialize,
{
    let Some(path) = path else {
        return Ok(());
    };
    let bytes = serde_json::to_vec_pretty(receipt)?;
    let output_path = std::path::Path::new(path);
    super::publication::publish(
        output_path,
        &bytes,
        seaglass_platform::output_publication::OutputPublicationClass::PrivateReceipt,
    )
    .map_err(|source| Error::AuditReceiptWrite {
        path: output_path.to_path_buf(),
        source: Box::new(source),
    })?;
    Ok(())
}

#[allow(dead_code)]
pub fn report_json(
    receipt: &Artifact,
    path: Option<&str>,
    write_result: Option<&Error>,
) -> serde_json::Value {
    let (kind, id, phase) = match receipt {
        Artifact::Success(receipt) => ("success", receipt.run_id.as_str(), Option::<&str>::None),
        Artifact::Failure(receipt) => (
            "failure",
            receipt.pipeline_digest.hex.as_str(),
            Some(receipt.failed_phase.as_str()),
        ),
    };
    debug_assert!(!kind.is_empty());
    debug_assert!(!id.is_empty());

    serde_json::json!({
        "available": true,
        "kind": kind,
        "id": id,
        "failed_phase": phase,
        "path": path,
        "write_error": write_result.map(ToString::to_string),
        "unavailable_reason": null
    })
}

#[allow(dead_code)]
pub fn unavailable_report_json(reason: &str) -> serde_json::Value {
    serde_json::json!({
        "available": false,
        "kind": null,
        "id": null,
        "failed_phase": null,
        "path": null,
        "write_error": null,
        "unavailable_reason": reason
    })
}

#[allow(dead_code)]
fn write(path: &str, receipt: &Artifact) -> std::result::Result<(), Error> {
    let json = match receipt {
        Artifact::Success(receipt) => serde_json::to_vec_pretty(receipt),
        Artifact::Failure(receipt) => serde_json::to_vec_pretty(receipt),
    }
    .map_err(Error::from)?;
    super::publication::publish(
        std::path::Path::new(path),
        &json,
        seaglass_platform::output_publication::OutputPublicationClass::PrivateReceipt,
    )
    .map_err(|source| Error::Io { source })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(any(target_os = "linux", target_os = "android"))]
    const UNIX_PERMISSION_MASK: u32 = 0o777;
    #[cfg(any(target_os = "linux", target_os = "android"))]
    const PRIVATE_RECEIPT_MODE: u32 = 0o600;

    #[derive(serde::Serialize)]
    struct Fixture<'a> {
        run_id: &'a str,
        rows: usize,
    }

    // r[verify durable-publication.cli-output-publication]
    #[cfg(any(target_os = "linux", target_os = "android"))]
    #[test]
    fn serializable_receipt_keeps_exact_pretty_json_bytes_and_private_mode() {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().expect("temporary directory should exist");
        let path = directory.path().join("receipt.json");
        let fixture = Fixture {
            run_id: "run-fixed",
            rows: 1,
        };
        let expected = serde_json::to_vec_pretty(&fixture).expect("fixture should serialize");

        write_serializable_if_requested(path.to_str(), &fixture)
            .expect("receipt publication should pass");

        assert_eq!(
            std::fs::read(&path).expect("receipt should be readable"),
            expected
        );
        assert_eq!(
            std::fs::metadata(&path)
                .expect("receipt metadata should be readable")
                .permissions()
                .mode()
                & UNIX_PERMISSION_MASK,
            PRIVATE_RECEIPT_MODE
        );
    }

    #[test]
    fn serializable_receipt_reports_not_committed_when_parent_is_missing() {
        let directory = tempfile::tempdir().expect("temporary directory should exist");
        let path = directory.path().join("missing").join("receipt.json");
        let fixture = Fixture {
            run_id: "run-fixed",
            rows: 1,
        };

        let error = write_serializable_if_requested(path.to_str(), &fixture)
            .expect_err("missing parent should fail");

        assert!(matches!(error, Error::AuditReceiptWrite { .. }));
        assert!(error.to_string().contains("NotCommitted"));
        assert!(!path.exists());
    }
}
