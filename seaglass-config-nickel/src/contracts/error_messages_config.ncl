# Contract for error_messages.ncl config structure.

{
  FileErrors = {
    open_excel | String,
    create_dataframe | String,
    load_data | String,
    apply_transformation | String,
    apply_transformations | String,
  },

  StorageErrors = {
    access_localstorage | String,
    store_item | String,
    retrieve_item | String,
    remove_item | String,
    get_storage_length | String,
    clear_storage | String,
  },

  PipelineErrors = {
    parse | String,
    execute | String,
    save | String,
    export | String,
  },

  ValidationErrors = {
    validate | String,
    failed | String,
    invalid_condition | String,
    invalid_regex | String,
  },

  NodeErrors = {
    add | String,
    remove | String,
    update | String,
    not_found | String,
  },

  ColumnErrors = {
    not_found | String,
    duplicate | String,
    invalid_type | String,
  },

  CommandErrors = {
    undo | String,
    redo | String,
    execution_failed | String,
  },

  CacheErrors = {
    write_failed | String,
    read_failed | String,
    clear_failed | String,
  },

  ExportErrors = {
    failed | String,
    create_failed | String,
    download_failed | String,
  },

  ErrorMessagesConfig = {
    file | FileErrors,
    storage | StorageErrors,
    pipeline | PipelineErrors,
    validation | ValidationErrors,
    node | NodeErrors,
    column | ColumnErrors,
    command | CommandErrors,
    cache | CacheErrors,
    export | ExportErrors,
  },
}