use crate::*;

const CANONICAL_BYTES: &[u8] = br#"{"name":"demo"}"#;
const CONTRACT_IDENTITY: &str = "docs/full-test-harness.ncl#FullTestHarnessMatrix";
const DIGEST_HEX_LEN: usize = crate::DIGEST_HEX_LEN;
const REDACTION_KEY_BYTE: u8 = b'k';
const OTHER_REDACTION_KEY_BYTE: u8 = b'q';
const LEGACY_DOMAIN_SEPARATOR: &[u8] = b"\0";
const EXPECTED_LEGACY_POLICY_DIGEST: &str =
    "99299b672f4a71bfcde91b9dcab411a8f5ee989febf9470d0b6308228a367033";
const EXPECTED_SHARED_POLICY_DIGEST: &str =
    "05daebbf1300c1c73e011749c4657b055216f4fdbfa486ab84117def833e68cb";
const EXPECTED_KEYED_REDACTION_DIGEST: &str =
    "37a5a1b6e0978903e525086d3a155e0f1fa65301ccc9ac1a6c71c801cbf993fc";

mod behavior;
mod compatibility;
mod framing;
mod sensitive;
