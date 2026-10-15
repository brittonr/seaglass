const HTTP_MAX_TIMEOUT_MILLIS: i64 = 30_000;
const HTTP_MIN_PARAMETER_VALUE: i64 = 1;

#[derive(Debug, Clone, Copy)]
struct HttpParameterContext<'a> {
    function: &'a str,
    params: &'a std::collections::BTreeMap<String, AbiValue>,
}

#[derive(Debug, Clone, Copy)]
struct BoundedHttpInteger<'a> {
    context: HttpParameterContext<'a>,
    name: &'a str,
    minimum: i64,
    maximum: i64,
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "BTreeMap lookup and owned diagnostic construction are not const-compatible"
    )
)]
fn http_data_plane_format(context: HttpParameterContext<'_>) -> RegistryResult<DataPlaneFormat> {
    match string_param(context.params, HTTP_FORMAT_PARAM) {
        Some("arrow_ipc") => Ok(DataPlaneFormat::ArrowIpc),
        Some("parquet") => Ok(DataPlaneFormat::Parquet),
        Some(_) => Err(local_endpoint_denied(
            context.function,
            "unsupported HTTP data-plane format",
        )),
        None => Err(local_endpoint_failed(
            context.function,
            "missing required format parameter",
        )),
    }
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "BTreeMap lookup and checked integer error conversion are not const-compatible"
    )
)]
fn bounded_timeout_millis(context: HttpParameterContext<'_>) -> RegistryResult<u32> {
    match context.params.get(HTTP_TIMEOUT_MS_PARAM) {
        Some(AbiValue::I64(value))
            if *value >= HTTP_MIN_PARAMETER_VALUE && *value <= HTTP_MAX_TIMEOUT_MILLIS =>
        {
            u32::try_from(*value)
                .map_err(|error| local_endpoint_failed(context.function, error.to_string()))
        }
        Some(AbiValue::I64(_)) => Err(local_endpoint_denied(
            context.function,
            "HTTP timeout must be a positive bounded millisecond value",
        )),
        Some(_) => Err(local_endpoint_failed(
            context.function,
            "HTTP timeout must be an integer",
        )),
        None => Err(local_endpoint_failed(
            context.function,
            "missing required timeout_ms parameter",
        )),
    }
}

fn bounded_http_integer(request: BoundedHttpInteger<'_>) -> RegistryResult<i64> {
    match request.context.params.get(request.name) {
        Some(AbiValue::I64(value)) if *value >= request.minimum && *value <= request.maximum => {
            Ok(*value)
        }
        Some(AbiValue::I64(_)) => Err(local_endpoint_denied(
            request.context.function,
            format!("{} must be within host-approved bounds", request.name),
        )),
        Some(_) => Err(local_endpoint_failed(
            request.context.function,
            format!("{} must be an integer", request.name),
        )),
        None => Err(local_endpoint_failed(
            request.context.function,
            format!("missing required {} parameter", request.name),
        )),
    }
}
