/// UI-related constants including CSS classes, colors, and common UI text.
/// Terminal theme classes only — no Tailwind.

// Button classes
pub const BTN_PRIMARY: &str = "btn btn--primary";
pub const BTN_SECONDARY: &str = "btn btn--secondary";
pub const BTN_DANGER: &str = "btn button--danger";
pub const BTN_SUCCESS: &str = "btn button--success";
pub const BTN_ICON: &str = "btn btn--icon";

// Modal and overlay classes
pub const MODAL_OVERLAY: &str = "modal__overlay";
pub const MODAL_CONTENT: &str = "modal";

// Card and panel classes
pub const CARD_BASE: &str = "card";
pub const PANEL_HEADER: &str = "panel-header";
pub const PANEL_BODY: &str = "panel-body";

// Table classes
pub const TABLE_HEADER: &str = "table__header-cell";
pub const TABLE_CELL: &str = "table__cell";
pub const TABLE_ROW_HOVER: &str = "table__row";

// Status indicators
pub const STATUS_INDICATOR_SUCCESS: &str = "status-indicator status-active";
pub const STATUS_INDICATOR_ERROR: &str = "status-indicator status-error";
pub const STATUS_INDICATOR_WARNING: &str = "status-indicator status-warning";
pub const STATUS_INDICATOR_IDLE: &str = "status-indicator status-inactive";

// Text colors
pub const TEXT_ERROR: &str = "text-error";
pub const TEXT_SUCCESS: &str = "text-success";
pub const TEXT_WARNING: &str = "text-warning";
pub const TEXT_MUTED: &str = "text-muted";
pub const TEXT_PRIMARY: &str = "text-primary";

// Message classes
pub const ERROR_MESSAGE: &str = "text-error text-sm mt-sm";
pub const SUCCESS_MESSAGE: &str = "text-success text-sm mt-sm";
pub const WARNING_MESSAGE: &str = "text-warning text-sm mt-sm";

// Badge classes
pub const BADGE_BASE: &str = "badge";
pub const BADGE_PRIMARY: &str = "badge badge-primary";
pub const BADGE_SUCCESS: &str = "badge badge-success";
pub const BADGE_WARNING: &str = "badge badge-warning";
pub const BADGE_ERROR: &str = "badge badge-danger";

// Form elements
pub const INPUT_BASE: &str = "form-input w-full";
pub const LABEL_BASE: &str = "form-label";
pub const REQUIRED_ASTERISK: &str = "text-error";

// Layout constants
pub const CONTAINER_PADDING: &str = "p-md";
pub const SECTION_SPACING: &str = "mb-md";
pub const GRID_COLS_2: &str = "flex gap-md";
pub const GRID_COLS_3: &str = "flex gap-md";

// Animation classes — intentionally empty, transitions handled by CSS
pub const TRANSITION_COLORS: &str = "";
pub const TRANSITION_ALL: &str = "";
pub const TRANSITION_OPACITY: &str = "";

// Z-index levels
pub const Z_DROPDOWN: &str = "z-10";
pub const Z_MODAL: &str = "z-50";
pub const Z_TOOLTIP: &str = "z-40";
pub const Z_NOTIFICATION: &str = "z-50";

// Common UI text
pub const LOADING_TEXT: &str = "Loading...";
pub const SAVING_TEXT: &str = "Saving...";
pub const PROCESSING_TEXT: &str = "Processing...";
pub const NO_DATA_TEXT: &str = "No data available";
pub const REQUIRED_FIELD_TEXT: &str = "This field is required";
pub const CANCEL_TEXT: &str = "Cancel";
pub const SAVE_TEXT: &str = "Save";
pub const DELETE_TEXT: &str = "Delete";
pub const CONFIRM_TEXT: &str = "Confirm";
pub const CLOSE_TEXT: &str = "Close";

// Display limit constants
pub const MAX_TABLE_ERRORS: usize = 5;
pub const MAX_RECENT_COMMANDS: usize = 5;
pub const MAX_ROW_ERRORS_DISPLAYED: usize = 50;
pub const MAX_VALIDATION_PREVIEW: usize = 3;
pub const MAX_AGGREGATE_ERRORS_PREVIEW: usize = 2;
pub const MAX_WARNINGS_PREVIEW: usize = 3;
pub const TRUNCATE_ERROR_LENGTH: usize = 20;
pub const TRUNCATE_WARNING_LENGTH: usize = 30;
pub const TRUNCATE_ROW_KEY_LENGTH: usize = 30;
pub const MAX_GROUP_VALUES_COMPACT: usize = 2;
pub const MAX_DEPENDENCIES_TOOLTIP: usize = 3;
pub const MAX_PATTERN_EXAMPLES: usize = 3;
pub const MAX_PATTERNS_DISPLAY: usize = 10;
pub const MAX_CELL_ERROR_DISPLAY: usize = 10;
pub const PREVIEW_ERROR_ROWS_DISPLAYED: usize = 3;

// String and filename limits
pub const MAX_FILENAME_PART_LENGTH: usize = 50;
pub const MAX_FILENAME_LENGTH: usize = 255;
pub const MIN_VALIDATION_FILENAME_PARTS: usize = 4;
