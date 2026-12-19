/// A single input selection, including an in-memory input.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum InputEndpoint {
    Files(alloc::vec::Vec<alloc::string::String>),
    Provider(ProviderEndpointSpec),
    #[default]
    None,
}

/// A single output selection, including an in-memory result.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum OutputEndpoint {
    File(alloc::string::String),
    Provider(ProviderEndpointSpec),
    #[default]
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IoConfig {
    pub input: InputEndpoint,
    pub output: OutputEndpoint,
    pub source_endpoints: alloc::collections::BTreeMap<alloc::string::String, ProviderEndpointSpec>,
    pub sink_endpoints: alloc::collections::BTreeMap<alloc::string::String, ProviderEndpointSpec>,
    pub input_format: ParsedFileFormat,
    pub output_format: ParsedFileFormat,
    pub delimiter: alloc::string::String,
    pub excel_sheet_name: Option<alloc::string::String>,
    pub has_header: bool,
    pub parquet_options: Option<ParquetOptions>,
    pub json_row_pointer: Option<alloc::string::String>,
    pub json_column_paths:
        Option<alloc::collections::BTreeMap<alloc::string::String, alloc::string::String>>,
    pub xml_row_path: Option<alloc::string::String>,
    pub xml_column_paths:
        Option<alloc::collections::BTreeMap<alloc::string::String, alloc::string::String>>,
}

impl IoConfig {
    pub fn input_files(&self) -> &[alloc::string::String] {
        match &self.input {
            InputEndpoint::Files(files) => files,
            _ => &[],
        }
    }

    pub fn output_file(&self) -> Option<&str> {
        match &self.output {
            OutputEndpoint::File(file) => Some(file),
            _ => None,
        }
    }

    pub fn source_endpoint(&self) -> Option<&ProviderEndpointSpec> {
        match &self.input {
            InputEndpoint::Provider(endpoint) => Some(endpoint),
            _ => None,
        }
    }

    pub fn sink_endpoint(&self) -> Option<&ProviderEndpointSpec> {
        match &self.output {
            OutputEndpoint::Provider(endpoint) => Some(endpoint),
            _ => None,
        }
    }

    pub fn source_endpoints(
        &self,
    ) -> &alloc::collections::BTreeMap<alloc::string::String, ProviderEndpointSpec> {
        &self.source_endpoints
    }

    pub fn sink_endpoints(
        &self,
    ) -> &alloc::collections::BTreeMap<alloc::string::String, ProviderEndpointSpec> {
        &self.sink_endpoints
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct IoConfigWire {
    #[serde(default = "default_none")]
    input_files: Option<alloc::vec::Vec<alloc::string::String>>,
    #[serde(default = "default_none")]
    output_file: Option<alloc::string::String>,
    #[serde(default = "default_none")]
    source_endpoint: Option<ProviderEndpointSpec>,
    #[serde(default = "default_none")]
    sink_endpoint: Option<ProviderEndpointSpec>,
    #[serde(default = "default_endpoint_map")]
    source_endpoints: alloc::collections::BTreeMap<alloc::string::String, ProviderEndpointSpec>,
    #[serde(default = "default_endpoint_map")]
    sink_endpoints: alloc::collections::BTreeMap<alloc::string::String, ProviderEndpointSpec>,
    #[serde(default)]
    input_format: ParsedFileFormat,
    #[serde(default)]
    output_format: ParsedFileFormat,
    #[serde(default = "default_delimiter")]
    delimiter: alloc::string::String,
    #[serde(default = "default_none")]
    excel_sheet_name: Option<alloc::string::String>,
    #[serde(default = "default_true")]
    has_header: bool,
    #[serde(default = "default_none")]
    parquet_options: Option<ParquetOptions>,
    #[serde(default = "default_none")]
    json_row_pointer: Option<alloc::string::String>,
    #[serde(default = "default_none")]
    json_column_paths:
        Option<alloc::collections::BTreeMap<alloc::string::String, alloc::string::String>>,
    #[serde(default = "default_none")]
    xml_row_path: Option<alloc::string::String>,
    #[serde(default = "default_none")]
    xml_column_paths:
        Option<alloc::collections::BTreeMap<alloc::string::String, alloc::string::String>>,
}

impl<'de> serde::Deserialize<'de> for IoConfig {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = <IoConfigWire as serde::Deserialize>::deserialize(deserializer)?;
        let input = match (wire.input_files, wire.source_endpoint) {
            (Some(files), Some(endpoint)) if files.is_empty() => InputEndpoint::Provider(endpoint),
            (Some(_), Some(_)) => {
                return Err(serde::de::Error::custom(
                    "input_files conflicts with source_endpoint",
                ));
            }
            (Some(files), None) if !files.is_empty() => InputEndpoint::Files(files),
            (None, Some(endpoint)) => InputEndpoint::Provider(endpoint),
            _ => InputEndpoint::None,
        };
        let output = match (wire.output_file, wire.sink_endpoint) {
            (Some(_), Some(_)) => {
                return Err(serde::de::Error::custom(
                    "output_file conflicts with sink_endpoint",
                ));
            }
            (Some(file), None) => OutputEndpoint::File(file),
            (None, Some(endpoint)) => OutputEndpoint::Provider(endpoint),
            _ => OutputEndpoint::None,
        };
        for alias in wire.source_endpoints.keys() {
            validate_named_endpoint_alias(alias).map_err(serde::de::Error::custom)?;
        }
        for alias in wire.sink_endpoints.keys() {
            validate_named_endpoint_alias(alias).map_err(serde::de::Error::custom)?;
        }
        Ok(Self {
            input,
            output,
            source_endpoints: wire.source_endpoints,
            sink_endpoints: wire.sink_endpoints,
            input_format: wire.input_format,
            output_format: wire.output_format,
            delimiter: wire.delimiter,
            excel_sheet_name: wire.excel_sheet_name,
            has_header: wire.has_header,
            parquet_options: wire.parquet_options,
            json_row_pointer: wire.json_row_pointer,
            json_column_paths: wire.json_column_paths,
            xml_row_path: wire.xml_row_path,
            xml_column_paths: wire.xml_column_paths,
        })
    }
}

impl serde::Serialize for IoConfig {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let optional_count = [
            self.parquet_options.is_some(),
            self.json_row_pointer.is_some(),
            self.json_column_paths.is_some(),
            self.xml_row_path.is_some(),
            self.xml_column_paths.is_some(),
        ]
        .into_iter()
        .filter(|present| *present)
        .count();
        let extra_provider_fields = [
            matches!(self.input, InputEndpoint::Provider(_)),
            matches!(self.output, OutputEndpoint::Provider(_)),
            !self.source_endpoints.is_empty(),
            !self.sink_endpoints.is_empty(),
        ]
        .into_iter()
        .filter(|is_present| *is_present)
        .count();
        let field_count = 7usize
            .checked_add(optional_count)
            .and_then(|count| count.checked_add(extra_provider_fields))
            .ok_or_else(|| serde::ser::Error::custom("IO field count overflow"))?;
        let mut state = serializer.serialize_struct("IoConfig", field_count)?;
        match &self.input {
            InputEndpoint::Files(files) => state.serialize_field("input_files", files)?,
            InputEndpoint::Provider(endpoint) => {
                state.serialize_field("input_files", &[] as &[alloc::string::String])?;
                state.serialize_field("source_endpoint", endpoint)?;
            }
            InputEndpoint::None => {
                state.serialize_field("input_files", &[] as &[alloc::string::String])?;
            }
        }
        match &self.output {
            OutputEndpoint::File(file) => state.serialize_field("output_file", file)?,
            OutputEndpoint::Provider(endpoint) => {
                state.serialize_field("output_file", &Option::<&str>::None)?;
                state.serialize_field("sink_endpoint", endpoint)?;
            }
            OutputEndpoint::None => state.serialize_field("output_file", &Option::<&str>::None)?,
        }
        if !self.source_endpoints.is_empty() {
            state.serialize_field("source_endpoints", &self.source_endpoints)?;
        }
        if !self.sink_endpoints.is_empty() {
            state.serialize_field("sink_endpoints", &self.sink_endpoints)?;
        }
        state.serialize_field("input_format", &self.input_format)?;
        state.serialize_field("output_format", &self.output_format)?;
        state.serialize_field("delimiter", &self.delimiter)?;
        state.serialize_field("excel_sheet_name", &self.excel_sheet_name)?;
        state.serialize_field("has_header", &self.has_header)?;
        if let Some(value) = &self.parquet_options {
            state.serialize_field("parquet_options", value)?;
        }
        if let Some(value) = &self.json_row_pointer {
            state.serialize_field("json_row_pointer", value)?;
        }
        if let Some(value) = &self.json_column_paths {
            state.serialize_field("json_column_paths", value)?;
        }
        if let Some(value) = &self.xml_row_path {
            state.serialize_field("xml_row_path", value)?;
        }
        if let Some(value) = &self.xml_column_paths {
            state.serialize_field("xml_column_paths", value)?;
        }
        state.end()
    }
}

impl Default for IoConfig {
    fn default() -> Self {
        Self {
            input: InputEndpoint::None,
            output: OutputEndpoint::None,
            source_endpoints: alloc::collections::BTreeMap::new(),
            sink_endpoints: alloc::collections::BTreeMap::new(),
            input_format: ParsedFileFormat::Csv,
            output_format: ParsedFileFormat::Csv,
            delimiter: default_delimiter(),
            excel_sheet_name: None,
            has_header: default_true(),
            parquet_options: None,
            json_row_pointer: None,
            json_column_paths: None,
            xml_row_path: None,
            xml_column_paths: None,
        }
    }
}

const fn default_none<T>() -> Option<T> {
    None
}

fn default_endpoint_map(
) -> alloc::collections::BTreeMap<alloc::string::String, ProviderEndpointSpec> {
    alloc::collections::BTreeMap::new()
}
