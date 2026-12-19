/// Output Parquet codec supported by native and streaming file sinks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ParquetCompression {
    #[default]
    Snappy,
    Uncompressed,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParquetOptions {
    #[serde(default)]
    pub compression: ParquetCompression,
}

/// Parsed data-file format shared by durable specs and runtime wrappers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ParsedFileFormat {
    #[default]
    Csv,
    Excel,
    Parquet,
    Json,
    Arrow,
    Xml,
}

impl ParsedFileFormat {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "every supported file format requires an explicit stable wire name; no fallback may mislabel a new format"
        )
    )]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Excel => "excel",
            Self::Parquet => "parquet",
            Self::Json => "json",
            Self::Arrow => "arrow",
            Self::Xml => "xml",
        }
    }
}

impl core::str::FromStr for ParsedFileFormat {
    type Err = alloc::string::String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.eq_ignore_ascii_case("csv") {
            Ok(Self::Csv)
        } else if value.eq_ignore_ascii_case("excel")
            || value.eq_ignore_ascii_case("xls")
            || value.eq_ignore_ascii_case("xlsx")
        {
            Ok(Self::Excel)
        } else if value.eq_ignore_ascii_case("parquet") {
            Ok(Self::Parquet)
        } else if value.eq_ignore_ascii_case("json") {
            Ok(Self::Json)
        } else if value.eq_ignore_ascii_case("arrow")
            || value.eq_ignore_ascii_case("ipc")
            || value.eq_ignore_ascii_case("feather")
        {
            Ok(Self::Arrow)
        } else if value.eq_ignore_ascii_case("xml") {
            Ok(Self::Xml)
        } else {
            Err(alloc::format!(
                "invalid file format '{value}'; expected csv, excel (xls/xlsx), parquet, json, arrow (ipc/feather), or xml"
            ))
        }
    }
}

impl core::fmt::Display for ParsedFileFormat {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl serde::Serialize for ParsedFileFormat {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> serde::Deserialize<'de> for ParsedFileFormat {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FormatVisitor;
        impl serde::de::Visitor<'_> for FormatVisitor {
            type Value = ParsedFileFormat;
            fn expecting(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                formatter.write_str("a supported data file format")
            }
            fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Self::Value, E> {
                value.parse().map_err(E::custom)
            }
            fn visit_borrowed_str<E: serde::de::Error>(
                self,
                value: &'_ str,
            ) -> Result<Self::Value, E> {
                self.visit_str(value)
            }
            fn visit_string<E: serde::de::Error>(
                self,
                value: alloc::string::String,
            ) -> Result<Self::Value, E> {
                self.visit_str(&value)
            }
        }
        deserializer.deserialize_str(FormatVisitor)
    }
}


#[cfg(test)]
mod format_tests {
    use super::*;

    #[test]
    fn an_unknown_format_names_the_value_and_the_accepted_set() {
        let error = "yaml"
            .parse::<ParsedFileFormat>()
            .expect_err("yaml is not a tabular data format");
        assert!(error.contains("invalid file format 'yaml'"), "{error}");
        for accepted in ["csv", "excel", "parquet", "json", "arrow", "xml"] {
            assert!(error.contains(accepted), "{error}");
        }
    }

    #[test]
    fn excel_spellings_parse_as_one_format() {
        assert_eq!("xls".parse::<ParsedFileFormat>(), Ok(ParsedFileFormat::Excel));
        assert_eq!("XLSX".parse::<ParsedFileFormat>(), Ok(ParsedFileFormat::Excel));
    }
}
