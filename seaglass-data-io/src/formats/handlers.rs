use super::model::*;

mod csv;
mod excel;
mod json;
mod parquet;
mod toml;
mod xml;
mod yaml;

struct CsvFormatHandler;
struct ExcelFormatHandler;
struct ParquetFormatHandler;
struct JsonFormatHandler;
struct YamlFormatHandler;
struct TomlFormatHandler;
struct XmlFormatHandler;

static CSV_FORMAT_HANDLER: CsvFormatHandler = CsvFormatHandler;
static EXCEL_FORMAT_HANDLER: ExcelFormatHandler = ExcelFormatHandler;
static PARQUET_FORMAT_HANDLER: ParquetFormatHandler = ParquetFormatHandler;
static JSON_FORMAT_HANDLER: JsonFormatHandler = JsonFormatHandler;
static YAML_FORMAT_HANDLER: YamlFormatHandler = YamlFormatHandler;
static TOML_FORMAT_HANDLER: TomlFormatHandler = TomlFormatHandler;
static XML_FORMAT_HANDLER: XmlFormatHandler = XmlFormatHandler;

pub(super) static TABULAR_FORMAT_HANDLERS: [&'static dyn TabularFormatHandler;
    TABULAR_FORMAT_HANDLER_COUNT] = [
    &CSV_FORMAT_HANDLER,
    &JSON_FORMAT_HANDLER,
    &PARQUET_FORMAT_HANDLER,
    &EXCEL_FORMAT_HANDLER,
    &XML_FORMAT_HANDLER,
    &YAML_FORMAT_HANDLER,
    &TOML_FORMAT_HANDLER,
];

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every file format must map to one explicit handler owner"
    )
)]
pub(super) fn handler_for_format(format: FileFormat) -> &'static dyn TabularFormatHandler {
    match format {
        FileFormat::Csv => &CSV_FORMAT_HANDLER,
        FileFormat::Excel => &EXCEL_FORMAT_HANDLER,
        FileFormat::Parquet => &PARQUET_FORMAT_HANDLER,
        FileFormat::Json => &JSON_FORMAT_HANDLER,
        FileFormat::Yaml => &YAML_FORMAT_HANDLER,
        FileFormat::Toml => &TOML_FORMAT_HANDLER,
        FileFormat::Xml => &XML_FORMAT_HANDLER,
    }
}

pub(super) fn handler_for_extension(extension: &str) -> Option<&'static dyn TabularFormatHandler> {
    let normalized_extension = extension.to_ascii_lowercase();
    TABULAR_FORMAT_HANDLERS.iter().copied().find(|handler| {
        handler
            .extensions()
            .contains(&normalized_extension.as_str())
    })
}
