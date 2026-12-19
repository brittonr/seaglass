//! Re-exports of domain model types for component consumption.
//!
//! Components import from here instead of seaglass_types::pipeline.

pub use seaglass_data_io::csv::CsvDetectionResult;
pub use seaglass_dataframe_model::shared_df::{
    get_available_columns, FrameHandle, SharedDataFrame,
};
pub use seaglass_types::pipeline::{Pipeline, ValidationReport};
pub use seaglass_ui_model::history::HistoryActionType;
pub use seaglass_ui_model::keybindings::KeyboardAction;
pub use seaglass_ui_model::notifications::{DurationMs, Notification, NotificationLevel};
pub use seaglass_ui_model::ui_actions::MenuItem;
