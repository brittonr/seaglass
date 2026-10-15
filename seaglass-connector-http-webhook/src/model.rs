pub const HTTP_WEBHOOK_PROVIDER_NAME: &str = "http-webhook";
pub const HTTP_WEBHOOK_SOURCE_ENDPOINT: &str = "read_http_template";
pub const HTTP_WEBHOOK_SINK_ENDPOINT: &str = "deliver_webhook_template";
pub const HTTP_TEMPLATE_PARAM: &str = "template_id";
pub const HTTP_ENDPOINT_PARAM: &str = "endpoint_id";
pub const HTTP_METHOD_PARAM: &str = "method";
pub const HTTP_CONTENT_TYPE_PARAM: &str = "content_type";
pub const HTTP_FORMAT_PARAM: &str = "format";
pub const HTTP_CREDENTIAL_REF_PARAM: &str = "credential_ref";
pub const HTTP_RETRY_POLICY_PARAM: &str = "retry_policy";
pub const HTTP_TIMEOUT_MS_PARAM: &str = "timeout_ms";
pub const HTTP_IDEMPOTENCY_KEY_PARAM: &str = "idempotency_key";
pub const HTTP_RESPONSE_SHAPE_PARAM: &str = "response_shape_id";
pub const HTTP_RESPONSE_ENVELOPE_PARAM: &str = "response_envelope";
pub const HTTP_RESPONSE_SCHEMA_HASH_PARAM: &str = "response_schema_hash";
pub const HTTP_RESPONSE_MAX_ROWS_PARAM: &str = "response_max_rows";
pub const HTTP_RESPONSE_CONTRACT_PARAM: &str = "response_contract_id";
pub const HTTP_PAGINATION_MODE_PARAM: &str = "pagination_mode";
pub const HTTP_PAGE_HANDLE_PARAM: &str = "page_handle";
pub const HTTP_PAGINATION_NONE: &str = "none";
pub const HTTP_PAGINATION_PAGE_TOKEN: &str = "page_token";
pub const HTTP_PAGINATION_CURSOR: &str = "cursor";
pub const HTTP_ENVELOPE_JSON_ARRAY: &str = "json_array";
pub const HTTP_ENVELOPE_JSON_OBJECT_ROWS: &str = "json_object_rows";
pub const HTTP_ENVELOPE_NDJSON: &str = "ndjson";
pub const HTTP_ENVELOPE_CSV_HEADER: &str = "csv_header";
pub const HTTP_METHOD_GET: &str = "GET";
pub const HTTP_METHOD_POST: &str = "POST";
pub const HTTP_RETRY_NONE: &str = "none";
pub const HTTP_RETRY_BOUNDED: &str = "bounded";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpWebhookPolicyOptions {
    pub allowed_templates: Vec<String>,
    pub allowed_endpoints: Vec<String>,
    pub allowed_methods: Vec<String>,
    pub allowed_content_types: Vec<String>,
    pub allowed_credential_refs: Vec<String>,
    pub allowed_retry_policies: Vec<String>,
    pub allowed_response_shapes: Vec<String>,
    pub allowed_response_envelopes: Vec<String>,
    pub allowed_response_contracts: Vec<String>,
    pub allowed_pagination_modes: Vec<String>,
    pub allowed_page_handles: Vec<String>,
    pub accepted_statuses: Vec<u16>,
    pub max_request_bytes: u64,
    pub max_response_bytes: u64,
    pub max_shape_rows: u64,
    pub max_shaped_bytes: u64,
    pub require_idempotency_key: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpWebhookConnectorPolicy {
    pub allowed_templates: Vec<String>,
    pub allowed_endpoints: Vec<String>,
    pub allowed_methods: Vec<String>,
    pub allowed_content_types: Vec<String>,
    pub allowed_credential_refs: Vec<String>,
    pub allowed_retry_policies: Vec<String>,
    pub allowed_response_shapes: Vec<String>,
    pub allowed_response_envelopes: Vec<String>,
    pub allowed_response_contracts: Vec<String>,
    pub allowed_pagination_modes: Vec<String>,
    pub allowed_page_handles: Vec<String>,
    pub accepted_statuses: Vec<u16>,
    pub max_request_bytes: u64,
    pub max_response_bytes: u64,
    pub max_shape_rows: u64,
    pub max_shaped_bytes: u64,
    pub require_idempotency_key: bool,
}

impl HttpWebhookConnectorPolicy {
    pub fn new(options: HttpWebhookPolicyOptions) -> Self {
        Self {
            allowed_templates: options.allowed_templates,
            allowed_endpoints: options.allowed_endpoints,
            allowed_methods: options.allowed_methods,
            allowed_content_types: options.allowed_content_types,
            allowed_credential_refs: options.allowed_credential_refs,
            allowed_retry_policies: options.allowed_retry_policies,
            allowed_response_shapes: options.allowed_response_shapes,
            allowed_response_envelopes: options.allowed_response_envelopes,
            allowed_response_contracts: options.allowed_response_contracts,
            allowed_pagination_modes: options.allowed_pagination_modes,
            allowed_page_handles: options.allowed_page_handles,
            accepted_statuses: options.accepted_statuses,
            max_request_bytes: options.max_request_bytes,
            max_response_bytes: options.max_response_bytes,
            max_shape_rows: options.max_shape_rows,
            max_shaped_bytes: options.max_shaped_bytes,
            require_idempotency_key: options.require_idempotency_key,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpWebhookMaterial {
    pub bytes: Vec<u8>,
    pub status: u16,
    pub row_count: Option<u64>,
    pub schema_hash: String,
    pub response_ref: Option<String>,
    pub delivery_ref: Option<String>,
}

pub struct HttpWebhookRequestTarget<'a> {
    pub template_id: &'a str,
    pub endpoint_id: &'a str,
    pub method: &'a str,
    pub content_type: &'a str,
    pub credential_ref: Option<&'a str>,
    pub retry_policy: &'a str,
    pub timeout_ms: u32,
    pub idempotency_key: Option<&'a str>,
    pub response_shape: Option<HttpResponseShapeRequest<'a>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HttpResponseShapeRequest<'a> {
    pub shape_id: &'a str,
    pub envelope: &'a str,
    pub schema_hash: &'a str,
    pub max_rows: u64,
    pub contract_id: &'a str,
    pub pagination: HttpPaginationRequest<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HttpPaginationRequest<'a> {
    pub mode: &'a str,
    pub page_handle: Option<&'a str>,
}
