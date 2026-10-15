#[derive(Debug, Clone, Copy)]
struct HttpShapeInput<'a> {
    function: &'a str,
    content_type: &'a str,
    envelope: &'a str,
    bytes: &'a [u8],
}

#[derive(Debug, Clone, Copy)]
struct HttpTextShapeInput<'a> {
    function: &'a str,
    content_type: &'a str,
    text: &'a str,
    shaped_bytes: u64,
}

#[derive(Debug, Clone, Copy)]
struct HttpContentTypeCheck<'a> {
    function: &'a str,
    actual: &'a str,
    expected: &'a str,
}

fn http_response_shape_summary(
    input: HttpShapeInput<'_>,
) -> RegistryResult<HttpResponseShapeSummary> {
    let text = std::str::from_utf8(input.bytes).map_err(|_| {
        local_endpoint_denied(
            input.function,
            "HTTP response shape must be valid UTF-8 text",
        )
    })?;
    let shaped_bytes = u64::try_from(input.bytes.len()).map_err(|error| {
        local_endpoint_failed(
            input.function,
            format!("HTTP response is too large: {error}"),
        )
    })?;
    let text_input = HttpTextShapeInput {
        function: input.function,
        content_type: input.content_type,
        text,
        shaped_bytes,
    };
    debug_assert_eq!(text.as_bytes(), input.bytes);
    debug_assert_eq!(usize::try_from(shaped_bytes).ok(), Some(input.bytes.len()));
    match input.envelope {
        HTTP_ENVELOPE_JSON_ARRAY => http_json_array_shape_summary(text_input),
        HTTP_ENVELOPE_JSON_OBJECT_ROWS => http_json_object_rows_shape_summary(text_input),
        HTTP_ENVELOPE_NDJSON => http_ndjson_shape_summary(text_input),
        HTTP_ENVELOPE_CSV_HEADER => http_csv_shape_summary(text_input),
        _ => Err(local_endpoint_denied(
            input.function,
            "unsupported HTTP response envelope",
        )),
    }
}

fn http_json_array_shape_summary(
    input: HttpTextShapeInput<'_>,
) -> RegistryResult<HttpResponseShapeSummary> {
    ensure_http_content_type(HttpContentTypeCheck {
        function: input.function,
        actual: input.content_type,
        expected: "application/json",
    })?;
    let value: serde_json::Value = serde_json::from_str(input.text)
        .map_err(|_| local_endpoint_denied(input.function, "malformed JSON response shape"))?;
    let rows = value.as_array().ok_or_else(|| {
        local_endpoint_denied(input.function, "HTTP JSON array response envelope mismatch")
    })?;
    let row_count = u64::try_from(rows.len()).map_err(|error| {
        local_endpoint_failed(input.function, format!("too many JSON rows: {error}"))
    })?;
    let summary = HttpResponseShapeSummary {
        row_count,
        schema_hash: hash_redacted(&http_json_schema_identity(rows.iter())?),
        shaped_bytes: input.shaped_bytes,
    };
    debug_assert_eq!(Some(summary.row_count), u64::try_from(rows.len()).ok());
    debug_assert!(summary.shaped_bytes >= summary.row_count);
    Ok(summary)
}

fn http_json_object_rows_shape_summary(
    input: HttpTextShapeInput<'_>,
) -> RegistryResult<HttpResponseShapeSummary> {
    ensure_http_content_type(HttpContentTypeCheck {
        function: input.function,
        actual: input.content_type,
        expected: "application/json",
    })?;
    let value: serde_json::Value = serde_json::from_str(input.text)
        .map_err(|_| local_endpoint_denied(input.function, "malformed JSON response shape"))?;
    let rows = value
        .get("rows")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| local_endpoint_denied(input.function, "HTTP JSON rows envelope mismatch"))?;
    let row_count = u64::try_from(rows.len()).map_err(|error| {
        local_endpoint_failed(input.function, format!("too many JSON rows: {error}"))
    })?;
    let summary = HttpResponseShapeSummary {
        row_count,
        schema_hash: hash_redacted(&http_json_schema_identity(rows.iter())?),
        shaped_bytes: input.shaped_bytes,
    };
    debug_assert_eq!(Some(summary.row_count), u64::try_from(rows.len()).ok());
    debug_assert!(summary.shaped_bytes >= summary.row_count);
    Ok(summary)
}

fn http_ndjson_shape_summary(
    input: HttpTextShapeInput<'_>,
) -> RegistryResult<HttpResponseShapeSummary> {
    ensure_http_content_type(HttpContentTypeCheck {
        function: input.function,
        actual: input.content_type,
        expected: "application/x-ndjson",
    })?;
    let line_count = input
        .text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count();
    let mut values = Vec::with_capacity(line_count);
    for line in input.text.lines().filter(|line| !line.trim().is_empty()) {
        let value: serde_json::Value = serde_json::from_str(line).map_err(|_| {
            local_endpoint_denied(input.function, "malformed NDJSON response shape")
        })?;
        values.push(value);
    }
    let row_count = u64::try_from(values.len()).map_err(|error| {
        local_endpoint_failed(input.function, format!("too many NDJSON rows: {error}"))
    })?;
    let summary = HttpResponseShapeSummary {
        row_count,
        schema_hash: hash_redacted(&http_json_schema_identity(values.iter())?),
        shaped_bytes: input.shaped_bytes,
    };
    debug_assert_eq!(values.len(), line_count);
    debug_assert!(summary.shaped_bytes >= summary.row_count);
    Ok(summary)
}

fn http_csv_shape_summary(
    input: HttpTextShapeInput<'_>,
) -> RegistryResult<HttpResponseShapeSummary> {
    ensure_http_content_type(HttpContentTypeCheck {
        function: input.function,
        actual: input.content_type,
        expected: "text/csv",
    })?;
    let mut lines = input.text.lines().filter(|line| !line.trim().is_empty());
    let header = lines.next().ok_or_else(|| {
        local_endpoint_denied(input.function, "CSV response shape requires a header")
    })?;
    let columns: Vec<&str> = header.split(',').map(str::trim).collect();
    if columns.is_empty() || columns.iter().any(|column| column.is_empty()) {
        return Err(local_endpoint_denied(
            input.function,
            "CSV response shape requires named columns",
        ));
    }
    let mut row_count = 0_u64;
    for line in lines {
        if line.split(',').count() != columns.len() {
            return Err(local_endpoint_denied(
                input.function,
                "CSV response row width does not match header",
            ));
        }
        row_count = row_count.checked_add(1).ok_or_else(|| {
            local_endpoint_failed(input.function, "CSV response row count overflow")
        })?;
    }
    debug_assert!(!columns.is_empty());
    debug_assert!(row_count <= input.shaped_bytes);
    Ok(HttpResponseShapeSummary {
        row_count,
        schema_hash: hash_redacted(&columns.join("|")),
        shaped_bytes: input.shaped_bytes,
    })
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "stable string equality and owned denial construction are not const-compatible"
    )
)]
fn ensure_http_content_type(check: HttpContentTypeCheck<'_>) -> RegistryResult<()> {
    if check.actual == check.expected {
        return Ok(());
    }
    Err(local_endpoint_denied(
        check.function,
        "HTTP response content type does not match response shape",
    ))
}

fn http_json_schema_identity<'a, I>(rows: I) -> RegistryResult<String>
where
    I: IntoIterator<Item = &'a serde_json::Value>,
{
    let mut fields = std::collections::BTreeSet::new();
    for row in rows {
        let object = row.as_object().ok_or_else(|| {
            local_endpoint_denied("http source", "HTTP response rows must be JSON objects")
        })?;
        for (name, value) in object {
            fields.insert(format!("{}:{}", name, http_json_type_name(value)));
        }
    }
    Ok(fields.into_iter().collect::<Vec<_>>().join("|"))
}

const fn http_json_type_name(value: &serde_json::Value) -> &'static str {
    match value {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "bool",
        serde_json::Value::Number(_) => "number",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "object",
    }
}
