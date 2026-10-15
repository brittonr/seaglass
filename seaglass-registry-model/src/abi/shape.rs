/// Explicit table schema or host-resolved schema reference.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum TableSchemaRef {
    Any,
    SameAsInput,
    Schema(TableSchema),
    HostRef(String),
}

/// Backend-neutral tabular schema.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TableSchema {
    pub fields: Vec<FieldSchema>,
}

/// Backend-neutral field schema.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FieldSchema {
    pub name: FieldName,
    pub data_type: AbiDataType,
    pub nullable: bool,
}

/// Backend-neutral data type vocabulary.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", content = "inner", rename_all = "snake_case")]
pub enum AbiDataType {
    Utf8,
    Int64,
    Float64,
    Boolean,
    Date,
    DateTime,
    Time,
    Duration,
    Binary,
    List(Box<AbiDataType>),
    Struct(Vec<FieldSchema>),
    Unknown,
}
