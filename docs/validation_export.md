# Validation Export Feature

The validation export functionality allows you to export detailed validation reports in multiple formats for documentation, sharing, and analysis purposes.

## Overview

When performing operations like column removal, reordering, or type conversions, Seaglass validates these operations and shows potential issues. You can now export these validation results for:

- **Documentation**: Create formal validation reports for auditing
- **Sharing**: Send validation reports to team members or stakeholders  
- **Analysis**: Process validation data programmatically
- **Compliance**: Generate reports for regulatory requirements

## Export Formats

### 📋 CSV Format
- **Use case**: Data analysis, spreadsheet import
- **Features**: 
  - Structured tabular data with issue details
  - Summary statistics section
  - Easy to process with data analysis tools
- **File extension**: `.csv`

### 📄 JSON Format  
- **Use case**: Programmatic processing, API integration
- **Features**:
  - Complete structured data including metadata
  - Nested issue details with affected columns/transformations
  - Summary statistics and recommendations
  - Machine-readable format for automation
- **File extension**: `.json`

### 🌐 HTML Format
- **Use case**: Human-readable reports, presentations
- **Features**:
  - Styled, professional-looking reports
  - Visual severity indicators with colors and icons
  - Expandable sections for detailed information
  - Print-friendly styling
  - Self-contained (includes CSS)
- **File extension**: `.html`

## How to Use

### In the UI

1. **Trigger Validation**: Perform an operation that requires validation (e.g., removing columns)
2. **View Results**: The validation dialog will appear with validation issues
3. **Export Options**: Click the "📊 Export" button in the validation display
4. **Choose Format**: Select CSV, JSON, or HTML from the dropdown menu
5. **Download**: The file will be automatically downloaded to your browser's download folder

### Programmatically

```rust
use seaglass::services::validation_export_service::{ValidationExportService, ExportFormat};

// Export validation results
let content = ValidationExportService::export_validation(
    &validation_result,
    ExportFormat::Html,
    Some("My Pipeline".to_string()),
    Some("Column Removal".to_string())
)?;

// Generate filename
let filename = ValidationExportService::generate_filename(
    ExportFormat::Html, 
    Some("my_pipeline")
);

// Save or process the content
// ... platform-specific save logic
```

## Export Content Structure

### Metadata
- **Generated timestamp**: When the report was created
- **Pipeline name**: Name of the pipeline being validated (if provided)
- **Operation context**: Type of operation being performed (if provided)
- **Issue counts**: Total counts by severity level
- **Export format**: Format used for the export

### Issues
Each validation issue includes:
- **Severity**: Error, Warning, or Info
- **Message**: Human-readable description of the issue
- **Affected columns**: List of columns involved
- **Affected transformations**: List of transformations that use these columns
- **Issue ID**: Unique identifier for tracking

### Summary & Recommendations
- **Severity breakdown**: Count of issues by type
- **Most affected columns**: Columns appearing in multiple issues
- **Transformation impact**: Which transformations are most affected
- **Actionable recommendations**: Suggested next steps

## File Naming Convention

Export files follow this naming pattern:
```
validation_report_[pipeline_name]_YYYYMMDD_HHMMSS.[extension]
```

Examples:
- `validation_report_customer_data_20250126_143025.html`
- `validation_report_20250126_143025.csv` (when no pipeline name)

## Platform Support

- **Web (WASM)**: Automatic browser download
- **Desktop/CLI**: File saved to current directory
- **All platforms**: Same export content and format support

## Use Cases

### 1. Documentation & Compliance
Export HTML reports for:
- Pipeline validation documentation
- Compliance audits
- Change management records
- Team reviews and approvals

### 2. Data Analysis
Export CSV for:
- Tracking validation trends over time
- Analyzing common validation issues
- Integration with monitoring dashboards
- Statistical analysis of pipeline changes

### 3. Automation & Integration
Export JSON for:
- Automated validation in CI/CD pipelines
- Integration with external monitoring systems
- Programmatic analysis and alerting
- API-based validation workflows

### 4. Sharing & Collaboration
- Send validation reports to stakeholders
- Include in project documentation
- Share validation results in team meetings
- Archive validation history for reference

## Technical Details

### Error Handling
- Graceful fallback for export failures
- User-friendly error messages
- Platform-specific error handling (browser vs. native)

### Performance
- Streaming export for large validation results
- Efficient memory usage
- Compressed output where applicable

### Security
- No sensitive data exposure in exports
- Safe HTML generation (XSS protection)
- Secure file download mechanisms

### Extensibility
The export system is designed for easy extension:
- Additional export formats can be added
- Custom templates for different use cases
- Configurable export options
- Plugin-based export processors

## Best Practices

1. **Regular Exports**: Export validation reports for significant pipeline changes
2. **Naming Convention**: Use descriptive pipeline names for better file organization
3. **Format Selection**: Choose format based on intended use (HTML for humans, JSON for automation)
4. **Archive Reports**: Keep validation reports for audit trails and change history
5. **Review Recommendations**: Always review the automated recommendations in reports