#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

const EXPECTED_RID: &str = "rad:z347fpCB9McpQfpThvw5fjndcYbjq";
const EXPECTED_REVISION: &str = "8b60a86589081bfa28de137e9223922fd2715c19";
const EXPECTED_SOURCE_URL: &str = "https://seed.radicle.garden/z347fpCB9McpQfpThvw5fjndcYbjq.git";
const EXPECTED_PACKAGE: &str = "docking-layout";
const EXPECTED_LICENSE: &str = "MIT OR Apache-2.0";
const EXPECTED_ARCHIVE_BLAKE3: &str =
    "00bdc8a8a30ba8fd51a74a8f2f00f6b03b2f94a82bee914e1ea80616bcd29912";
const SOURCE_RECORD_PATH: &str = "docs/docking-layout-source.md";
const WORKSPACE_MANIFEST_PATH: &str = "Cargo.toml";
const CARGO_LOCK_PATH: &str = "Cargo.lock";
const NIX_FLAKE_PATH: &str = "flake.nix";
const NIX_LOCK_PATH: &str = "flake.lock";
const EXPECTED_REJECTION_COUNT: usize = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct SourceFacts<'a> {
    rid: &'a str,
    revision: &'a str,
    source_url: &'a str,
    package: &'a str,
    license: &'a str,
    uses_path: bool,
    uses_floating_reference: bool,
    has_fallback: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AdmissionError {
    WrongRid,
    WrongRevision,
    WrongSource,
    WrongPackage,
    WrongLicense,
    PathSource,
    FloatingReference,
    FallbackSource,
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test source admission compares string facts through non-const equality APIs"
    )
)]
fn admit_identity(facts: SourceFacts<'_>) -> Result<(), AdmissionError> {
    if facts.rid != EXPECTED_RID {
        return Err(AdmissionError::WrongRid);
    }
    if facts.revision != EXPECTED_REVISION {
        return Err(AdmissionError::WrongRevision);
    }
    if facts.source_url != EXPECTED_SOURCE_URL {
        return Err(AdmissionError::WrongSource);
    }
    if facts.package != EXPECTED_PACKAGE {
        return Err(AdmissionError::WrongPackage);
    }
    if facts.license != EXPECTED_LICENSE {
        return Err(AdmissionError::WrongLicense);
    }
    Ok(())
}

fn admit_authority(facts: SourceFacts<'_>) -> Result<(), AdmissionError> {
    if facts.uses_path {
        return Err(AdmissionError::PathSource);
    }
    if facts.uses_floating_reference {
        return Err(AdmissionError::FloatingReference);
    }
    if facts.has_fallback {
        return Err(AdmissionError::FallbackSource);
    }
    Ok(())
}

fn admit_source(facts: SourceFacts<'_>) -> Result<(), AdmissionError> {
    admit_identity(facts)?;
    admit_authority(facts)
}

fn accepted_facts() -> SourceFacts<'static> {
    SourceFacts {
        rid: EXPECTED_RID,
        revision: EXPECTED_REVISION,
        source_url: EXPECTED_SOURCE_URL,
        package: EXPECTED_PACKAGE,
        license: EXPECTED_LICENSE,
        uses_path: false,
        uses_floating_reference: false,
        has_fallback: false,
    }
}

struct SourceDocuments<'a> {
    source_record: &'a str,
    workspace_manifest: &'a str,
    cargo_lock: &'a str,
    nix_flake: &'a str,
    nix_lock: &'a str,
}

fn workspace_source_is_aligned(documents: &SourceDocuments<'_>) -> bool {
    let cargo_source = format!(
        "docking-layout = {{ git = \"{EXPECTED_SOURCE_URL}\", rev = \"{EXPECTED_REVISION}\" }}"
    );
    let locked_source =
        format!("git+{EXPECTED_SOURCE_URL}?rev={EXPECTED_REVISION}#{EXPECTED_REVISION}");
    let nix_source = format!("git+{EXPECTED_SOURCE_URL}?rev={EXPECTED_REVISION}");

    documents.workspace_manifest.contains(&cargo_source)
        && documents.cargo_lock.contains(&locked_source)
        && documents.nix_flake.contains(&nix_source)
        && documents.nix_lock.contains(EXPECTED_SOURCE_URL)
        && documents.nix_lock.contains(EXPECTED_REVISION)
        && documents.source_record.contains(EXPECTED_RID)
        && documents.source_record.contains(EXPECTED_REVISION)
        && documents.source_record.contains(EXPECTED_ARCHIVE_BLAKE3)
        && documents.source_record.contains(EXPECTED_LICENSE)
}

fn read_workspace_file(relative_path: &str) -> std::io::Result<String> {
    let workspace_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    std::fs::read_to_string(workspace_root.join(relative_path))
}

#[test]
fn exact_radicle_source_is_admitted_across_cargo_and_nix() {
    let source_record = read_workspace_file(SOURCE_RECORD_PATH);
    let workspace_manifest = read_workspace_file(WORKSPACE_MANIFEST_PATH);
    let cargo_lock = read_workspace_file(CARGO_LOCK_PATH);
    let nix_flake = read_workspace_file(NIX_FLAKE_PATH);
    let nix_lock = read_workspace_file(NIX_LOCK_PATH);
    assert!(source_record.is_ok(), "source record should be readable");
    assert!(
        workspace_manifest.is_ok(),
        "workspace manifest should be readable"
    );
    assert!(cargo_lock.is_ok(), "Cargo lock should be readable");
    assert!(nix_flake.is_ok(), "Nix flake should be readable");
    assert!(nix_lock.is_ok(), "Nix lock should be readable");
    let (Ok(source_record), Ok(workspace_manifest), Ok(cargo_lock), Ok(nix_flake), Ok(nix_lock)) = (
        source_record,
        workspace_manifest,
        cargo_lock,
        nix_flake,
        nix_lock,
    ) else {
        return;
    };
    let documents = SourceDocuments {
        source_record: &source_record,
        workspace_manifest: &workspace_manifest,
        cargo_lock: &cargo_lock,
        nix_flake: &nix_flake,
        nix_lock: &nix_lock,
    };

    assert_eq!(admit_source(accepted_facts()), Ok(()));
    assert!(workspace_source_is_aligned(&documents));
    assert!(!std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../docking-layout")
        .exists());
}

#[test]
fn source_admission_rejects_authority_and_identity_drift() {
    let base = accepted_facts();
    let rejected = [
        (
            SourceFacts {
                rid: "rad:zWrongDockingLayout",
                ..base
            },
            AdmissionError::WrongRid,
        ),
        (
            SourceFacts {
                revision: "0000000000000000000000000000000000000000",
                ..base
            },
            AdmissionError::WrongRevision,
        ),
        (
            SourceFacts {
                source_url: "https://example.invalid/docking-layout.git",
                ..base
            },
            AdmissionError::WrongSource,
        ),
        (
            SourceFacts {
                uses_path: true,
                ..base
            },
            AdmissionError::PathSource,
        ),
        (
            SourceFacts {
                package: "docking-layout-shell",
                ..base
            },
            AdmissionError::WrongPackage,
        ),
        (
            SourceFacts {
                license: "AGPL-3.0-or-later",
                ..base
            },
            AdmissionError::WrongLicense,
        ),
        (
            SourceFacts {
                uses_floating_reference: true,
                ..base
            },
            AdmissionError::FloatingReference,
        ),
        (
            SourceFacts {
                has_fallback: true,
                ..base
            },
            AdmissionError::FallbackSource,
        ),
    ];

    assert_eq!(rejected.len(), EXPECTED_REJECTION_COUNT);
    for (facts, expected_error) in rejected {
        assert_eq!(admit_source(facts), Err(expected_error));
    }
}
