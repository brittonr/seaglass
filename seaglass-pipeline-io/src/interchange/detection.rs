pub const ALL_FORMATS: &[PipelineFormat] = &[
    PipelineFormat::Nickel,
    PipelineFormat::Json,
    PipelineFormat::SeaglassBinary,
    PipelineFormat::PreservesText,
    PipelineFormat::PreservesBinary,
];

pub fn detect_pipeline_format_from_extension_request(
    request: PipelineFormatExtensionRequest<'_>,
) -> Result<PipelineFormatDetection, PipelineFormatDetectionError> {
    let normalized_extension = normalize_pipeline_format_extension(request.extension)?;
    let format = match normalized_extension.as_str() {
        "ncl" => PipelineFormat::Nickel,
        "json" => PipelineFormat::Json,
        "sg" => PipelineFormat::SeaglassBinary,
        seaglass_preserves::PRESERVES_TEXT_EXTENSION => PipelineFormat::PreservesText,
        seaglass_preserves::PRESERVES_PACKED_EXTENSION => PipelineFormat::PreservesBinary,
        _ => {
            return Err(PipelineFormatDetectionError::UnsupportedExtension(
                normalized_extension,
            ));
        }
    };

    Ok(PipelineFormatDetection {
        format,
        normalized_extension,
    })
}

fn normalize_pipeline_format_extension(
    extension: &str,
) -> Result<String, PipelineFormatDetectionError> {
    let trimmed = extension.trim();
    if trimmed.is_empty() {
        return Err(PipelineFormatDetectionError::EmptyExtension);
    }
    if trimmed.contains('.')
        || trimmed.contains(POSIX_PATH_SEPARATOR)
        || trimmed.contains(WINDOWS_PATH_SEPARATOR)
    {
        return Err(PipelineFormatDetectionError::InvalidExtension(
            trimmed.to_string(),
        ));
    }
    Ok(trimmed.to_lowercase())
}

impl PipelineFormat {
    /// Detect a format from the final path component's filename extension.
    ///
    /// Extensionless names such as `json` or `.json` return `None`. For a raw
    /// extension, use [`detect_pipeline_format_from_extension_request`] instead.
    pub fn from_extension(path: &str) -> Option<Self> {
        let ext = std::path::Path::new(path).extension()?.to_str()?;
        detect_pipeline_format_from_extension_request(PipelineFormatExtensionRequest {
            extension: ext,
        })
        .ok()
        .map(|detection| detection.format)
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_lowercase().as_str() {
            "ncl" | "nickel" => Some(Self::Nickel),
            "json" => Some(Self::Json),
            "sg" | "seaglass-binary" => Some(Self::SeaglassBinary),
            "pr" | "preserves-text" => Some(Self::PreservesText),
            "prb" | "preserves-binary" | "preserves-packed" => Some(Self::PreservesBinary),
            _ => None,
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new durable formats must fail compilation until their extension is defined"
        )
    )]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Nickel => "ncl",
            Self::Json => "json",
            Self::SeaglassBinary => "sg",
            Self::PreservesText => seaglass_preserves::PRESERVES_TEXT_EXTENSION,
            Self::PreservesBinary => seaglass_preserves::PRESERVES_PACKED_EXTENSION,
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new durable formats must fail compilation until their user-visible name is defined"
        )
    )]
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Nickel => "Nickel",
            Self::Json => "JSON",
            Self::SeaglassBinary => "Seaglass Binary",
            Self::PreservesText => "Preserves Text Interchange",
            Self::PreservesBinary => "Preserves Binary Interchange",
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new durable formats must fail compilation until their media type is defined"
        )
    )]
    pub fn media_type(self) -> &'static str {
        match self {
            Self::Nickel => "application/x-nickel",
            Self::Json => "application/json",
            Self::SeaglassBinary => "application/vnd.seaglass.document",
            Self::PreservesText => seaglass_preserves::PRESERVES_TEXT_MEDIA_TYPE,
            Self::PreservesBinary => seaglass_preserves::PRESERVES_PACKED_MEDIA_TYPE,
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new durable formats must fail compilation until their text or binary class is defined"
        )
    )]
    pub fn is_binary(self) -> bool {
        match self {
            Self::Nickel | Self::Json | Self::PreservesText => false,
            Self::SeaglassBinary | Self::PreservesBinary => true,
        }
    }

    pub fn all_extensions_csv() -> String {
        ALL_FORMATS
            .iter()
            .map(|f| format!(".{}", f.extension()))
            .collect::<Vec<_>>()
            .join(",")
    }
}

impl std::fmt::Display for PipelineFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (.{})", self.display_name(), self.extension())
    }
}

// ---------------------------------------------------------------------------
