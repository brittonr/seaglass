/// Static-native MySQL/MariaDB source/sink provider behind a host-owned client seam.
#[derive(Debug, Clone)]
pub struct MysqlIoProvider<C> {
    pub(crate) client: C,
    policy: MysqlConnectorPolicy,
    limits: AbiLimits,
    allowed_capabilities: Vec<ProviderCapability>,
}

const MYSQL_SOURCE_PARAMS: &[&str] = &[
    MYSQL_ENDPOINT_PARAM,
    MYSQL_DATABASE_PARAM,
    MYSQL_CREDENTIAL_REF_PARAM,
    MYSQL_TLS_MODE_PARAM,
    MYSQL_FORMAT_PARAM,
    MYSQL_TABLE_PARAM,
    MYSQL_COLUMNS_PARAM,
    MYSQL_QUERY_PARAM,
    MYSQL_BOOLEAN_COLUMNS_PARAM,
    MYSQL_ZERO_DATES_PARAM,
];

const MYSQL_SINK_PARAMS: &[&str] = &[
    MYSQL_ENDPOINT_PARAM,
    MYSQL_DATABASE_PARAM,
    MYSQL_CREDENTIAL_REF_PARAM,
    MYSQL_TLS_MODE_PARAM,
    MYSQL_FORMAT_PARAM,
    MYSQL_TABLE_PARAM,
    MYSQL_WRITE_MODE_PARAM,
];

impl<C> MysqlIoProvider<C>
where
    C: MysqlClient,
{
    /// Create a MySQL provider from a host-configured client seam and policy.
    pub fn new(
        client: C,
        policy: MysqlConnectorPolicy,
        limits: AbiLimits,
        allowed_capabilities: Vec<ProviderCapability>,
    ) -> Self {
        Self {
            client,
            policy,
            limits,
            allowed_capabilities,
        }
    }

    /// Return provider manifest metadata for the MySQL source/sink endpoints.
    pub fn manifest(&self) -> PluginManifest {
        PluginManifest {
            abi_version: PLUGIN_ABI_VERSION.to_string(),
            provider: ProviderMetadata {
                name: MYSQL_PROVIDER_NAME.to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
                display_name: "Seaglass MySQL/MariaDB database".to_string(),
                description: "Experimental MySQL/MariaDB source/sink provider".to_string(),
                adapter: ProviderAdapterKind::TrustedNative,
                capabilities: vec![
                    ProviderCapability::SourceRead,
                    ProviderCapability::SinkWrite,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                    ProviderCapability::TransactionalWrite,
                ],
            },
            operations: Vec::new(),
            source_endpoints: vec![mysql_endpoint(EndpointMode::Source)],
            sink_endpoints: vec![mysql_endpoint(EndpointMode::Sink)],
            transform_endpoints: Vec::new(),
        }
    }

    /// Read a bounded approved table or read-only query into one Parquet payload.
    ///
    /// Capability, endpoint, credential-reference, TLS, identifier, and query
    /// checks finish before the client seam opens a connection.
    pub fn source(&self, request: &SourceRequest) -> RegistryResult<SourceResponse> {
        let plan = self.source_plan(request)?;
        let target = plan.target.as_request();
        let statement = self.read_statement(&target, &plan)?;
        let result = self.client.read(&target, &statement)?;
        let table = encode_mysql_result(&plan, result)?;
        mysql_source_response(request, &plan, table)
    }

    /// Write a bounded Parquet payload with an explicit write mode.
    ///
    /// Policy and payload checks finish before any network I/O; the table's
    /// storage engine is checked before any row is written.
    pub fn sink(&self, request: &SinkRequest) -> RegistryResult<SinkResponse> {
        let plan = self.sink_plan(request)?;
        let target = plan.target.as_request();
        let existing = self.client.describe_table(&target, &plan.table)?;
        let write = plan_mysql_write(&plan, existing.as_ref())?;
        let rows_written = self.client.write(&target, write)?;
        mysql_sink_response(request, &plan, rows_written)
    }

    fn approved_target_params<'a>(
        &self,
        function: &str,
        params: &'a std::collections::BTreeMap<String, AbiValue>,
    ) -> RegistryResult<MysqlTargetParams<'a>> {
        let endpoint = required_string_param(function, params, MYSQL_ENDPOINT_PARAM)?;
        let database = required_string_param(function, params, MYSQL_DATABASE_PARAM)?;
        let credential_ref = required_string_param(function, params, MYSQL_CREDENTIAL_REF_PARAM)?;
        let tls_mode = required_string_param(function, params, MYSQL_TLS_MODE_PARAM)?;
        parse_mysql_endpoint(function, endpoint)?;
        validate_mysql_identifier(function, MysqlIdentifier { label: "database", value: database })?;
        validate_mysql_credential_ref(function, credential_ref)?;
        ensure_allowed(function, "MySQL endpoint", endpoint, &self.policy.allowed_endpoints)?;
        ensure_allowed(function, "MySQL database", database, &self.policy.allowed_databases)?;
        ensure_allowed(
            function,
            "MySQL credential reference",
            credential_ref,
            &self.policy.allowed_credential_refs,
        )?;
        ensure_allowed(function, "MySQL TLS mode", tls_mode, &self.policy.allowed_tls_modes)?;
        if string_param(params, MYSQL_FORMAT_PARAM) != Some("parquet") {
            return Err(local_endpoint_denied(function, "MySQL format must be parquet"));
        }
        Ok(MysqlTargetParams {
            endpoint,
            database,
            credential_ref,
            tls_mode,
        })
    }

    fn approved_table(&self, function: &str, table: &str) -> RegistryResult<()> {
        validate_mysql_identifier(function, MysqlIdentifier { label: "table", value: table })?;
        ensure_allowed(function, "MySQL table", table, &self.policy.allowed_tables)
    }

    fn source_plan(&self, request: &SourceRequest) -> RegistryResult<MysqlSourcePlan> {
        if request.provider != MYSQL_PROVIDER_NAME || request.endpoint != MYSQL_SOURCE_ENDPOINT {
            return Err(local_endpoint_failed(MYSQL_SOURCE_FUNCTION, "unknown MySQL source endpoint"));
        }
        ensure_no_raw_mysql_authority(MYSQL_SOURCE_FUNCTION, &request.params, MYSQL_SOURCE_PARAMS)?;
        ensure_local_endpoint_allowed(
            MYSQL_SOURCE_FUNCTION,
            &mysql_source_capabilities(),
            &request.allowed_capabilities,
            &self.allowed_capabilities,
        )?;
        let target = self.approved_target_params(MYSQL_SOURCE_FUNCTION, &request.params)?;
        let shape = self.approved_read_shape(&request.params)?;
        let options = mysql_read_options(&request.params)?;
        Ok(MysqlSourcePlan {
            target: target.owned(),
            shape,
            options,
            limits: effective_limits(self.limits, request.limits),
        })
    }

    fn approved_read_shape(
        &self,
        params: &std::collections::BTreeMap<String, AbiValue>,
    ) -> RegistryResult<MysqlReadShape> {
        let columns = mysql_identifier_list(MYSQL_SOURCE_FUNCTION, params, MYSQL_COLUMNS_PARAM)?;
        match (string_param(params, MYSQL_TABLE_PARAM), string_param(params, MYSQL_QUERY_PARAM)) {
            (Some(table), None) => {
                self.approved_table(MYSQL_SOURCE_FUNCTION, table)?;
                Ok(MysqlReadShape::Table {
                    table: table.to_string(),
                    columns,
                })
            }
            (None, Some(query)) if columns.is_empty() => {
                let sql = validate_mysql_read_query(query)?;
                let query_hash = hash_redacted(&sql);
                ensure_allowed(
                    MYSQL_SOURCE_FUNCTION,
                    "MySQL query hash",
                    &query_hash,
                    &self.policy.allowed_query_hashes,
                )?;
                Ok(MysqlReadShape::Query { sql, query_hash })
            }
            (None, Some(_)) => Err(local_endpoint_denied(
                MYSQL_SOURCE_FUNCTION,
                "columns applies to table reads only; project inside the query instead",
            )),
            (Some(_), Some(_)) => Err(local_endpoint_denied(
                MYSQL_SOURCE_FUNCTION,
                "provide either table or query, not both",
            )),
            (None, None) => Err(local_endpoint_failed(
                MYSQL_SOURCE_FUNCTION,
                "missing required table or query parameter",
            )),
        }
    }

    /// Resolve the statement to run; table reads need the table's columns and key first.
    fn read_statement(
        &self,
        target: &MysqlRequestTarget<'_>,
        plan: &MysqlSourcePlan,
    ) -> RegistryResult<MysqlReadStatement> {
        let sql = match &plan.shape {
            MysqlReadShape::Table { table, columns } => {
                let facts = self.client.describe_table(target, table)?.ok_or_else(|| {
                    local_endpoint_failed(MYSQL_SOURCE_FUNCTION, format!("unknown MySQL table {table}"))
                })?;
                mysql_table_read_sql(target.database, &facts, columns, plan.limits.max_rows)?
            }
            MysqlReadShape::Query { sql, .. } => sql.clone(),
        };
        Ok(MysqlReadStatement {
            sql,
            max_rows: plan.limits.max_rows,
            max_bytes: plan.limits.max_payload_bytes,
        })
    }

    fn sink_plan(&self, request: &SinkRequest) -> RegistryResult<MysqlSinkPlan> {
        if request.provider != MYSQL_PROVIDER_NAME || request.endpoint != MYSQL_SINK_ENDPOINT {
            return Err(local_endpoint_failed(MYSQL_SINK_FUNCTION, "unknown MySQL sink endpoint"));
        }
        ensure_no_raw_mysql_authority(MYSQL_SINK_FUNCTION, &request.params, MYSQL_SINK_PARAMS)?;
        ensure_local_endpoint_allowed(
            MYSQL_SINK_FUNCTION,
            &mysql_sink_capabilities(),
            &request.allowed_capabilities,
            &self.allowed_capabilities,
        )?;
        let target = self.approved_target_params(MYSQL_SINK_FUNCTION, &request.params)?;
        let table = required_string_param(MYSQL_SINK_FUNCTION, &request.params, MYSQL_TABLE_PARAM)?;
        self.approved_table(MYSQL_SINK_FUNCTION, table)?;
        let write_mode = mysql_write_mode(&request.params)?;
        ensure_allowed(
            MYSQL_SINK_FUNCTION,
            "MySQL write mode",
            write_mode.as_str(),
            &self.policy.allowed_write_modes,
        )?;
        validate_mysql_shared_sink_policy(request, &target, table, write_mode)?;
        let limits = effective_limits(self.limits, request.limits);
        let rows = decode_mysql_sink_payload(&request.input, limits)?;
        Ok(MysqlSinkPlan {
            target: target.owned(),
            table: table.to_string(),
            write_mode,
            rows,
        })
    }
}
