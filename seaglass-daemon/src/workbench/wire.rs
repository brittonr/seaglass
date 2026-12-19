//! Output serialization helpers for `POST /offload/execute` (Arrow IPC, CSV, JSON rows).

const MAX_JSON_ENVELOPE_ROWS: u32 = 10_000;

/// Serialized offload output payload parts plus canonical BLAKE3 output digest.
pub(crate) struct SerializedOffload {
    pub raw_arrow_bytes: Option<Vec<u8>>,
    pub raw_csv_text: Option<String>,
    pub output_rows: Option<Vec<std::collections::BTreeMap<String, serde_json::Value>>>,
    pub output_digest_b3: String,
}

pub(crate) fn serialize_offload_output(
    dataframe: &polars::frame::DataFrame,
    format: super::offloaddto::OffloadOutputFormat,
) -> Result<SerializedOffload, super::offloaddto::OffloadError> {
    debug_assert_eq!(dataframe.width(), dataframe.columns().len());
    if format == super::offloaddto::OffloadOutputFormat::ArrowIpc {
        let bytes = super::codec::encode_arrow_ipc_bytes(dataframe).map_err(|error| {
            super::offloaddto::OffloadError::Serialization {
                reason: error.to_string(),
            }
        })?;
        let digest = seaglass_runtime::process_ports::process_port_blake3_hex(&bytes);
        debug_assert_eq!(digest.len(), 64);
        return Ok(SerializedOffload {
            raw_arrow_bytes: Some(bytes),
            raw_csv_text: None,
            output_rows: None,
            output_digest_b3: digest,
        });
    }
    if format == super::offloaddto::OffloadOutputFormat::Csv {
        let payload = crate::routes::process_data_plane::serialize_output(
            crate::routes::process_data_plane::SerializeOutputRequest {
                dataframe,
                format: seaglass_data_io::file_formats::FileFormat::Csv,
            },
        )
        .map_err(|error| super::offloaddto::OffloadError::Serialization {
            reason: error.to_string(),
        })?;
        let crate::routes::process_data_plane::OutputPayload::Text { body: text, .. } = payload
        else {
            return Err(super::offloaddto::OffloadError::Serialization {
                reason: "expected text payload for CSV export".to_string(),
            });
        };
        let digest = seaglass_runtime::process_ports::process_port_blake3_hex(text.as_bytes());
        debug_assert_eq!(digest.len(), 64);
        return Ok(SerializedOffload {
            raw_arrow_bytes: None,
            raw_csv_text: Some(text),
            output_rows: None,
            output_digest_b3: digest,
        });
    }
    let rows = dataframe_to_json_rows(dataframe)?;
    let digest =
        super::codec::canonical_blake3_hex("seaglass.offload-rows.v1", &rows).map_err(|error| {
            super::offloaddto::OffloadError::Serialization {
                reason: error.to_string(),
            }
        })?;
    debug_assert_eq!(digest.len(), 64);
    Ok(SerializedOffload {
        raw_arrow_bytes: None,
        raw_csv_text: None,
        output_rows: Some(rows),
        output_digest_b3: digest,
    })
}

fn dataframe_to_json_rows(
    dataframe: &polars::frame::DataFrame,
) -> Result<
    Vec<std::collections::BTreeMap<String, serde_json::Value>>,
    super::offloaddto::OffloadError,
> {
    let max_row_count = usize::try_from(MAX_JSON_ENVELOPE_ROWS).map_err(|_| {
        super::offloaddto::OffloadError::Serialization {
            reason: "JSON row cap exceeds platform usize".to_string(),
        }
    })?;
    if dataframe.height() > max_row_count {
        return Err(super::offloaddto::OffloadError::Serialization {
            reason: format!(
                "JSON offload response exceeds {max_row_count} row cap; request Arrow IPC or CSV instead"
            ),
        });
    }
    debug_assert!(dataframe.height() <= max_row_count);
    let table = seaglass_runtime::adapters::polars::data_frame_to_runtime_table(dataframe)
        .map_err(|error| super::offloaddto::OffloadError::Serialization {
            reason: error.to_string(),
        })?;
    let rows: Vec<std::collections::BTreeMap<String, serde_json::Value>> = (0..dataframe.height())
        .map(|row_idx| project_json_row(&table, row_idx))
        .collect();
    debug_assert_eq!(rows.len(), dataframe.height());
    Ok(rows)
}

fn project_json_row(
    table: &seaglass_runtime::RuntimeTable,
    row_idx: usize,
) -> std::collections::BTreeMap<String, serde_json::Value> {
    table
        .columns()
        .iter()
        .map(|col| {
            let val = col
                .values()
                .get(row_idx)
                .map(runtime_value_to_json)
                .unwrap_or(serde_json::Value::Null);
            (col.name().to_string(), val)
        })
        .collect()
}

pub(crate) fn runtime_value_to_json(value: &seaglass_runtime::RuntimeValue) -> serde_json::Value {
    match value {
        seaglass_runtime::RuntimeValue::Null => serde_json::Value::Null,
        seaglass_runtime::RuntimeValue::Boolean(flag) => serde_json::Value::Bool(*flag),
        seaglass_runtime::RuntimeValue::Integer(num) => serde_json::Value::from(*num),
        seaglass_runtime::RuntimeValue::Float(num) => serde_json::Number::from_f64(*num)
            .map_or(serde_json::Value::Null, serde_json::Value::Number),
        seaglass_runtime::RuntimeValue::Text(text) => serde_json::Value::String(text.clone()),
    }
}
