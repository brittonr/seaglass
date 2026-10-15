/// Common error messages used throughout the application
///
/// These constants ensure consistent error messaging and make it easier
/// to update error text across the entire codebase.
// File operation errors
pub const ERR_FAILED_OPEN_EXCEL: &str = "Failed to open Excel file";
pub const ERR_FAILED_CREATE_DATAFRAME: &str = "Failed to create DataFrame";
pub const ERR_FAILED_LOAD_DATA: &str = "Failed to load data";
pub const ERR_FAILED_APPLY_TRANSFORMATION: &str = "Failed to apply transformation";
pub const ERR_FAILED_APPLY_TRANSFORMATIONS: &str = "Failed to apply transformations";

// Storage errors
pub const ERR_FAILED_ACCESS_LOCALSTORAGE: &str = "Failed to access localStorage";
pub const ERR_FAILED_STORE_ITEM: &str = "Failed to store item with key";
pub const ERR_FAILED_RETRIEVE_ITEM: &str = "Failed to retrieve item with key";
pub const ERR_FAILED_REMOVE_ITEM: &str = "Failed to remove item with key";
pub const ERR_FAILED_GET_STORAGE_LENGTH: &str = "Failed to get storage length";
pub const ERR_FAILED_CLEAR_STORAGE: &str = "Failed to clear storage";

// Pipeline errors
pub const ERR_FAILED_PARSE_PIPELINE: &str = "Failed to parse pipeline";
pub const ERR_FAILED_EXECUTE_PIPELINE: &str = "Failed to execute pipeline";
pub const ERR_FAILED_SAVE_PIPELINE: &str = "Failed to save pipeline";
pub const ERR_FAILED_EXPORT_PIPELINE: &str = "Failed to export pipeline";

// Validation errors
pub const ERR_FAILED_VALIDATE: &str = "Failed to validate";
pub const ERR_VALIDATION_FAILED: &str = "Validation failed";
pub const ERR_INVALID_CONDITION: &str = "Invalid condition";
pub const ERR_INVALID_REGEX: &str = "Invalid regex pattern";

// Node operation errors
pub const ERR_FAILED_ADD_NODE: &str = "Failed to add node";
pub const ERR_FAILED_REMOVE_NODE: &str = "Failed to remove node";
pub const ERR_FAILED_UPDATE_NODE: &str = "Failed to update node";
pub const ERR_NODE_NOT_FOUND: &str = "Node not found";

// Column errors
pub const ERR_COLUMN_NOT_FOUND: &str = "Column not found";
pub const ERR_DUPLICATE_COLUMN: &str = "Duplicate column name";
pub const ERR_INVALID_COLUMN_TYPE: &str = "Invalid column type";

// Command errors
pub const ERR_FAILED_UNDO: &str = "Failed to undo";
pub const ERR_FAILED_REDO: &str = "Failed to redo";
pub const ERR_COMMAND_EXECUTION_FAILED: &str = "Command execution failed";

// Cache errors
pub const ERR_CACHE_WRITE_FAILED: &str = "Failed to write to cache";
pub const ERR_CACHE_READ_FAILED: &str = "Failed to read from cache";
pub const ERR_CACHE_CLEAR_FAILED: &str = "Failed to clear cache";

// Export errors
pub const ERR_EXPORT_FAILED: &str = "Export failed";
pub const ERR_FAILED_CREATE_EXPORT: &str = "Failed to create export";
pub const ERR_FAILED_DOWNLOAD_FILE: &str = "Failed to download file";
