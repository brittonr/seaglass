// Compatibility tests retain product authority around the delegated Kamacite codec.
// r[verify seaglass.kamacite_preserves.authority.scenario.overreach]
// r[verify seaglass.kamacite_preserves.compatibility.scenario.invalid-accepted]
// r[verify seaglass.kamacite_preserves.compatibility.scenario.packed-drift]
// r[verify seaglass.kamacite_preserves.delegation.scenario.duplicate]
// r[verify seaglass.kamacite_preserves.evidence]
// r[verify seaglass.kamacite_preserves.evidence.scenario.overclaim]
// r[verify seaglass.kamacite_preserves.source]
// r[verify seaglass.kamacite_preserves.source.scenario.drift]

mod negative;
mod positive;

type PreservesError = crate::PreservesError;
type PreservesLimits = crate::PreservesLimits;
type PreservesProfile<'a> = crate::PreservesProfile<'a>;
type PreservesSyntax = crate::PreservesSyntax;

fn encode_preserves<T: serde::Serialize>(
    payload: &T,
    profile: PreservesProfile<'_>,
    limits: PreservesLimits,
) -> Result<crate::CanonicalPreservesArtifact, PreservesError> {
    crate::encode_preserves(payload, profile, limits)
}

fn decode_preserves<T: serde::de::DeserializeOwned>(
    input: &[u8],
    syntax: PreservesSyntax,
    profile: PreservesProfile<'_>,
    limits: PreservesLimits,
) -> Result<T, PreservesError> {
    crate::decode_preserves(input, syntax, profile, limits)
}

fn canonicalize_preserves<T: serde::de::DeserializeOwned>(
    input: &[u8],
    syntax: PreservesSyntax,
    profile: PreservesProfile<'_>,
    limits: PreservesLimits,
) -> Result<crate::CanonicalPreservesArtifact, PreservesError> {
    crate::canonicalize_preserves::<T>(input, syntax, profile, limits)
}

const TEST_SCHEMA_VERSION: &str = "seaglass.test.v1";
const TEST_KIND: &str = "test-record";
const OTHER_SCHEMA_VERSION: &str = "seaglass.test.v2";
const OTHER_KIND: &str = "other-record";
const SHALLOW_DEPTH_LIMIT: usize = 2;
const SMALL_COLLECTION_LIMIT: usize = 1;
const SMALL_INPUT_LIMIT: usize = 8;
const HEX_CHARS_PER_BYTE: usize = 2;
const ERROR_ACTUAL_COUNT: usize = 2;
const ERROR_LIMIT_COUNT: usize = 1;
const LEGACY_PACKED_HEX: &str = "b4b31e736561676c6173732d7072657365727665732d656e76656c6f70652d7631b110736561676c6173732e746573742e7631b10b746573742d7265636f7264b4b30a546573745265636f7264b105616c706861b5b00101b00102848484";
const LEGACY_TEXT: &str = "<seaglass-preserves-envelope-v1 \"seaglass.test.v1\" \"test-record\" <TestRecord \"alpha\" [1, 2]>>";
const CANONICAL_ONE: &[u8] = &[0xb0, 0x01, 0x01];
const NONCANONICAL_ONE: &[u8] = &[0xb0, 0x02, 0x00, 0x01];

#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
struct TestRecord {
    name: String,
    values: Vec<u64>,
}

fn profile() -> PreservesProfile<'static> {
    PreservesProfile {
        schema_version: TEST_SCHEMA_VERSION,
        kind: TEST_KIND,
    }
}

fn expected() -> TestRecord {
    TestRecord {
        name: "alpha".to_string(),
        values: vec![1, 2],
    }
}

fn packed_hex(bytes: &[u8]) -> String {
    let hex_output_chars = bytes.len().saturating_mul(HEX_CHARS_PER_BYTE);
    let mut output = String::with_capacity(hex_output_chars);
    for byte in bytes {
        std::fmt::Write::write_fmt(&mut output, format_args!("{byte:02x}"))
            .expect("writing to a string should succeed");
    }
    output
}

fn noncanonical_packed(mut bytes: Vec<u8>) -> Vec<u8> {
    let index = bytes
        .windows(CANONICAL_ONE.len())
        .position(|window| window == CANONICAL_ONE)
        .expect("fixture should contain canonical integer one");
    let end = index.saturating_add(CANONICAL_ONE.len());
    bytes.splice(index..end, NONCANONICAL_ONE.iter().copied());
    bytes
}
