# Source-of-truth error message constants used throughout the application
# This file defines consistent error messaging text that can be updated
# across the entire codebase from one place. Generates Rust constants via codegen.

{
  file = {
    open_excel = "Failed to open Excel file",
    create_dataframe = "Failed to create DataFrame",
    load_data = "Failed to load data",
    apply_transformation = "Failed to apply transformation",
    apply_transformations = "Failed to apply transformations",
  },
  storage = {
    access_localstorage = "Failed to access localStorage",
    store_item = "Failed to store item with key",
    retrieve_item = "Failed to retrieve item with key",
    remove_item = "Failed to remove item with key",
    get_storage_length = "Failed to get storage length",
    clear_storage = "Failed to clear storage",
  },
  pipeline = {
    parse = "Failed to parse pipeline",
    execute = "Failed to execute pipeline",
    save = "Failed to save pipeline",
    export = "Failed to export pipeline",
  },
  validation = {
    validate = "Failed to validate",
    failed = "Validation failed",
    invalid_condition = "Invalid condition",
    invalid_regex = "Invalid regex pattern",
  },
  node = {
    add = "Failed to add node",
    remove = "Failed to remove node",
    update = "Failed to update node",
    not_found = "Node not found",
  },
  column = {
    not_found = "Column not found",
    duplicate = "Duplicate column name",
    invalid_type = "Invalid column type",
  },
  command = {
    undo = "Failed to undo",
    redo = "Failed to redo",
    execution_failed = "Command execution failed",
  },
  cache = {
    write_failed = "Failed to write to cache",
    read_failed = "Failed to read from cache",
    clear_failed = "Failed to clear cache",
  },
  export = {
    failed = "Export failed",
    create_failed = "Failed to create export",
    download_failed = "Failed to download file",
  },
}