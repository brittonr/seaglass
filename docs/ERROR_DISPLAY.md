# Enhanced Error Display System

## Overview
Seaglass now features a comprehensive error display system that provides clear, actionable feedback when issues occur during pipeline execution, validation, or data processing.

## Key Features

### 1. Inline Error Display in Nodes
- **Location**: Directly within NodeComp components
- **Features**:
  - Error icon (❌) with truncated error message
  - Full error message on hover
  - Animated appearance for immediate attention
  - "Retry Processing" button for quick recovery
- **Benefits**: Immediate visibility of execution failures without leaving the main view

### 2. Centralized Error Panel
- **Access**: 
  - Keyboard shortcut: `Ctrl+Shift+E`
  - Menu: Tools → Show Error Panel
- **Features**:
  - All pipeline errors in one location
  - Categorized by error type:
    - ⚙️ Execution Errors
    - 🔍 Validation Errors
    - 🔄 Type Conversion Errors
  - Expandable details for each error
  - Quick navigation to error source (click → to go to node)
  - Export error report as CSV

### 3. Error Context and Suggestions
Each error includes:
- **Node Information**: Node number and name
- **Error Message**: Clear description of what went wrong
- **Context**: Additional details (row numbers, column names, values)
- **Suggestions**: Actionable steps to resolve the issue

Example suggestions:
- For execution errors: Check column names, verify parameters
- For validation errors: Review rules, check data values
- For type conversion errors: Use appropriate transformations

### 4. Visual Design
- **Color Coding**: 
  - Error backgrounds in light red tones
  - High contrast text for readability
- **Dark Theme Support**: Adjusted colors for dark mode
- **Animations**: Smooth transitions when errors appear/disappear
- **Responsive Layout**: Works well at different screen sizes

## Implementation Details

### Error Collection
The system automatically collects errors from:
1. Node execution state (`NodeExecutionState::Error`)
2. Validation reports from each node
3. Future: Type conversion failures, connection errors

### Error Structure
```rust
struct PipelineError {
    node_id: String,
    node_name: String,
    node_index: usize,
    error_type: ErrorType,
    message: String,
    context: Option<String>,
    timestamp: DateTime<Local>,
}
```

### Export Format
Error reports are exported as CSV with columns:
- Node name
- Error type
- Message
- Context
- Timestamp

## Usage Guide

### Viewing Execution Errors
1. Look for red "Retry Processing" button in nodes
2. Hover over error message below button for full details
3. Click "Retry Processing" to attempt recovery

### Using the Error Panel
1. Press `Ctrl+Shift+E` or use Tools menu
2. Browse categorized errors
3. Click error items to expand details
4. Click → arrow to navigate to problematic node
5. Export report for debugging or sharing

### Best Practices
1. **Check errors early**: Open error panel when you see red indicators
2. **Read suggestions**: Follow the provided troubleshooting steps
3. **Export for support**: Save error reports when seeking help
4. **Clear errors systematically**: Work through errors from top to bottom

## Future Enhancements

1. **Real-time Error Notifications**: Toast notifications for new errors
2. **Error History**: Track resolved errors across sessions
3. **Smart Fix Suggestions**: AI-powered error resolution hints
4. **Error Patterns**: Detect and warn about common error patterns
5. **Bulk Error Actions**: Apply fixes to multiple similar errors
6. **Integration with Validation**: Link errors to validation rules
7. **Performance Impact**: Show how errors affect pipeline performance

## Technical Architecture

### Components
- `error_panel.rs`: Main error panel component
- `nodecomp.rs`: Enhanced with inline error display
- CSS: `node-error.css`, `error-panel.css`

### State Management
- Errors collected from pipeline state via Radio
- No additional state needed - derives from existing data
- Real-time updates as pipeline state changes

### Platform Support
- **WASM**: Full support with browser-based export
- **Native**: File system export for error reports

## Related Documentation
- [Validation Framework](./validation_framework.md)
- [Command History](./UNDO_REDO_GUIDE.md)
- [UI Testing](./UI_TESTING.md)