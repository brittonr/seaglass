#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdkBuildError {
    pub field: &'static str,
    pub message: &'static str,
}

impl std::fmt::Display for SdkBuildError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.field, self.message)
    }
}

impl std::error::Error for SdkBuildError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ManifestBuilder {
    provider: ProviderMetadata,
    operations: Vec<OperationMetadata>,
}

impl ManifestBuilder {
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::ambiguous_params,
            reason = "published builder API preserves provider name/version ordering"
        )
    )]
    pub fn declarative_provider(name: &str, version: &str) -> Result<Self, SdkBuildError> {
        let provider = ProviderMetadataBuilder::declarative_extism(name, version)?.build();
        Ok(Self {
            provider,
            operations: Vec::new(),
        })
    }

    pub fn display_name(mut self, display_name: &str) -> Self {
        self.provider.display_name = display_name.to_string();
        self
    }

    pub fn description(mut self, description: &str) -> Self {
        self.provider.description = description.to_string();
        self
    }

    pub fn operation(mut self, operation: OperationMetadata) -> Self {
        self.operations.push(operation);
        self
    }

    pub fn build(self) -> PluginManifest {
        PluginManifest {
            abi_version: SDK_ABI_VERSION.to_string(),
            provider: self.provider,
            operations: self.operations,
            source_endpoints: Vec::new(),
            sink_endpoints: Vec::new(),
            transform_endpoints: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProviderMetadataBuilder {
    provider: ProviderMetadata,
}

impl ProviderMetadataBuilder {
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::ambiguous_params,
            reason = "published builder API preserves provider name/version ordering"
        )
    )]
    pub fn declarative_extism(name: &str, version: &str) -> Result<Self, SdkBuildError> {
        require_non_empty(RequiredText {
            field: "provider_name",
            value: name,
        })?;
        require_non_empty(RequiredText {
            field: "provider_version",
            value: version,
        })?;
        Ok(Self {
            provider: ProviderMetadata {
                name: name.to_string(),
                version: version.to_string(),
                display_name: name.to_string(),
                description: String::new(),
                adapter: ProviderAdapterKind::ExtismWasm,
                capabilities: vec![ProviderCapability::PureTransformPlan],
            },
        })
    }

    pub fn display_name(mut self, display_name: &str) -> Self {
        self.provider.display_name = display_name.to_string();
        self
    }

    pub fn description(mut self, description: &str) -> Self {
        self.provider.description = description.to_string();
        self
    }

    pub fn capability(mut self, capability: ProviderCapability) -> Self {
        if !self.provider.capabilities.contains(&capability) {
            self.provider.capabilities.push(capability);
        }
        self
    }

    pub fn build(self) -> ProviderMetadata {
        self.provider
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OperationMetadataBuilder {
    operation: OperationMetadata,
}

impl OperationMetadataBuilder {
    pub fn same_schema(name: &str) -> Result<Self, SdkBuildError> {
        require_non_empty(RequiredText {
            field: "operation_name",
            value: name,
        })?;
        Ok(Self {
            operation: OperationMetadata {
                name: name.to_string(),
                display_name: name.to_string(),
                description: String::new(),
                parameter_schema: ParameterSchema {
                    fields: Vec::new(),
                    allow_extra: false,
                },
                input_schema: TableSchemaRef::Any,
                output_schema: TableSchemaRef::SameAsInput,
                capabilities: vec![ProviderCapability::PureTransformPlan],
                deterministic: true,
            },
        })
    }

    pub fn display_name(mut self, display_name: &str) -> Self {
        self.operation.display_name = display_name.to_string();
        self
    }

    pub fn description(mut self, description: &str) -> Self {
        self.operation.description = description.to_string();
        self
    }

    pub fn parameter(mut self, parameter: ParameterField) -> Self {
        self.operation.parameter_schema.fields.push(parameter);
        self
    }

    pub fn input_schema(mut self, input_schema: TableSchemaRef) -> Self {
        self.operation.input_schema = input_schema;
        self
    }

    pub fn output_schema(mut self, output_schema: TableSchemaRef) -> Self {
        self.operation.output_schema = output_schema;
        self
    }

    pub fn capability(mut self, capability: ProviderCapability) -> Self {
        if !self.operation.capabilities.contains(&capability) {
            self.operation.capabilities.push(capability);
        }
        self
    }

    pub fn build(self) -> Result<OperationMetadata, SdkBuildError> {
        validate_sdk_parameter_count(&self.operation.parameter_schema)?;
        Ok(self.operation)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableSchemaBuilder {
    fields: Vec<FieldSchema>,
}

impl TableSchemaBuilder {
    pub fn new() -> Self {
        Self { fields: Vec::new() }
    }

    pub fn field(
        mut self,
        name: &str,
        data_type: AbiDataType,
        nullable: bool,
    ) -> Result<Self, SdkBuildError> {
        require_non_empty(RequiredText {
            field: "field_name",
            value: name,
        })?;
        self.fields.push(FieldSchema {
            name: name.to_string(),
            data_type,
            nullable,
        });
        Ok(self)
    }

    pub fn build(self) -> Result<TableSchema, SdkBuildError> {
        let schema = TableSchema {
            fields: self.fields,
        };
        validate_sdk_field_count(&schema)?;
        Ok(schema)
    }
}

impl Default for TableSchemaBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidateResponseBuilder {
    response: ValidateResponse,
}

impl ValidateResponseBuilder {
    pub fn valid(output_schema: TableSchema) -> Self {
        Self {
            response: validate_ok(output_schema),
        }
    }

    pub fn requested_capability(mut self, capability: ProviderCapability) -> Self {
        if !self.response.requested_capabilities.contains(&capability) {
            self.response.requested_capabilities.push(capability);
        }
        self
    }

    pub fn build(self) -> ValidateResponse {
        self.response
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanResponseBuilder {
    response: PlanResponse,
}

impl PlanResponseBuilder {
    pub fn plan(plan: TransformPlan) -> Self {
        Self {
            response: PlanResponse {
                plan: Some(plan),
                diagnostics: Vec::new(),
            },
        }
    }

    pub fn build(self) -> PlanResponse {
        self.response
    }
}
