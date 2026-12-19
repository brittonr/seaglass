//! Canonical sorted-key JSON encoding and BLAKE3 receipt sealing for table diffs.

const RECEIPT_DOMAIN_PREFIX: &str = "seaglass.table-diff.v1\n";
const ESTIMATED_JSON_BYTES: usize = 512;
const ASCII_CONTROL_END: u32 = 0x20;

/// Minimal deterministic JSON builder avoiding `&mut String` arguments.
pub(crate) struct JsonWriter {
    buf: String,
}

impl JsonWriter {
    pub(crate) fn with_capacity(bytes: usize) -> Self {
        Self {
            buf: String::with_capacity(bytes),
        }
    }

    pub(crate) fn push_char(&mut self, ch: char) {
        self.buf.push(ch);
    }

    pub(crate) fn push_raw(&mut self, text: &str) {
        self.buf.push_str(text);
    }

    pub(crate) fn push_key(&mut self, key: &str, is_first: bool) {
        if !is_first {
            self.buf.push(',');
        }
        self.push_string(key);
        self.buf.push(':');
    }

    pub(crate) fn push_string(&mut self, value: &str) {
        self.buf.push('"');
        for ch in value.chars() {
            match ch {
                '"' => self.buf.push_str("\\\""),
                '\\' => self.buf.push_str("\\\\"),
                '\n' => self.buf.push_str("\\n"),
                '\r' => self.buf.push_str("\\r"),
                '\t' => self.buf.push_str("\\t"),
                c if (c as u32) < ASCII_CONTROL_END => {
                    self.buf.push_str(&format!("\\u{:04x}", c as u32));
                }
                c => self.buf.push(c),
            }
        }
        self.buf.push('"');
    }

    pub(crate) fn push_u64(&mut self, value: u64) {
        self.buf.push_str(&value.to_string());
    }

    pub(crate) fn push_bool(&mut self, value: bool) {
        self.buf.push_str(if value { "true" } else { "false" });
    }

    pub(crate) fn push_optional_string(&mut self, value: Option<&str>) {
        match value {
            Some(text) => self.push_string(text),
            None => self.buf.push_str("null"),
        }
    }

    pub(crate) fn push_string_array(&mut self, items: &[String]) {
        self.buf.push('[');
        for (idx, item) in items.iter().enumerate() {
            if idx > 0 {
                self.buf.push(',');
            }
            self.push_string(item);
        }
        self.buf.push(']');
    }

    pub(crate) fn push_u64_map(&mut self, map: &std::collections::BTreeMap<String, u64>) {
        self.buf.push('{');
        for (idx, (key, value)) in map.iter().enumerate() {
            self.push_key(key, idx == 0);
            self.push_u64(*value);
        }
        self.buf.push('}');
    }

    pub(crate) fn into_string(self) -> String {
        self.buf
    }
}

/// Compute the deterministic BLAKE3 hex receipt digest for a table diff report.
pub(crate) fn compute_digest(report: &super::types::TableDiffReport) -> String {
    debug_assert_eq!(
        report.schema_version,
        super::types::TABLE_DIFF_SCHEMA_VERSION
    );
    debug_assert_ne!(RECEIPT_DOMAIN_PREFIX, "");
    let canonical_payload = encode_report_json(report, false);
    let mut preimage = String::with_capacity(
        RECEIPT_DOMAIN_PREFIX
            .len()
            .saturating_add(canonical_payload.len()),
    );
    preimage.push_str(RECEIPT_DOMAIN_PREFIX);
    preimage.push_str(&canonical_payload);
    seaglass_registry_model::process_port_blake3_hex(preimage.as_bytes())
}

/// Encode `report` as deterministic sorted-key JSON.
pub(crate) fn encode_report_json(
    report: &super::types::TableDiffReport,
    include_digest: bool,
) -> String {
    debug_assert_ne!(report.schema_version, "");
    debug_assert_ne!(ESTIMATED_JSON_BYTES, 0);
    let mut writer = JsonWriter::with_capacity(ESTIMATED_JSON_BYTES);
    writer.push_char('{');
    writer.push_key("added_columns", true);
    writer.push_string_array(&report.added_columns);
    writer.push_key("added_rows", false);
    writer.push_u64(report.added_rows);
    writer.push_key("column_mutation_counts", false);
    writer.push_u64_map(&report.column_mutation_counts);
    writer.push_key("key_columns", false);
    writer.push_string_array(&report.key_columns);
    writer.push_key("left_rows", false);
    writer.push_u64(report.left_rows);
    writer.push_key("modified_rows", false);
    writer.push_u64(report.modified_rows);
    if include_digest {
        writer.push_key("receipt_digest_b3", false);
        writer.push_string(&report.receipt_digest_b3);
    }
    writer.push_key("redact_values", false);
    writer.push_bool(report.redact_values);
    writer.push_key("removed_columns", false);
    writer.push_string_array(&report.removed_columns);
    writer.push_key("removed_rows", false);
    writer.push_u64(report.removed_rows);
    writer.push_key("right_rows", false);
    writer.push_u64(report.right_rows);
    writer.push_key("sample_changes", false);
    write_sample_changes(&mut writer, &report.sample_changes);
    writer.push_key("schema_version", false);
    writer.push_string(&report.schema_version);
    writer.push_key("type_changes", false);
    write_type_changes(&mut writer, &report.type_changes);
    writer.push_key("unchanged_rows", false);
    writer.push_u64(report.unchanged_rows);
    writer.push_char('}');
    writer.into_string()
}

fn write_type_changes(writer: &mut JsonWriter, items: &[super::types::ColumnTypeChange]) {
    writer.push_char('[');
    for (idx, item) in items.iter().enumerate() {
        if idx > 0 {
            writer.push_char(',');
        }
        writer.push_char('{');
        writer.push_key("column", true);
        writer.push_string(&item.column);
        writer.push_key("left_type", false);
        writer.push_string(&item.left_type);
        writer.push_key("right_type", false);
        writer.push_string(&item.right_type);
        writer.push_char('}');
    }
    writer.push_char(']');
}

fn write_sample_changes(writer: &mut JsonWriter, items: &[super::types::TableDiffCellChange]) {
    debug_assert!(items.len() <= super::types::MAX_SAMPLE_CHANGES_LIMIT);
    debug_assert_ne!(super::types::MAX_SAMPLE_CHANGES_LIMIT, 0);
    writer.push_char('[');
    for (idx, item) in items.iter().enumerate() {
        if idx > 0 {
            writer.push_char(',');
        }
        writer.push_char('{');
        writer.push_key("change_kind", true);
        writer.push_string(item.change_kind.as_str());
        writer.push_key("column", false);
        writer.push_string(&item.column);
        if let Some(left_preview) = item.left_preview.as_deref() {
            writer.push_key("left_preview", false);
            writer.push_string(left_preview);
        }
        if let Some(right_preview) = item.right_preview.as_deref() {
            writer.push_key("right_preview", false);
            writer.push_string(right_preview);
        }
        writer.push_key("row_key_hash", false);
        writer.push_string(&item.row_key_hash);
        writer.push_char('}');
    }
    writer.push_char(']');
}
