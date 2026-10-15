//! @generated from configs/ui_constants.ncl — do not edit manually.
//! Re-generate with: cargo run --bin seaglass-codegen

// Common CSS classes for buttons
pub const BTN_PRIMARY: &str = "px-4 py-2 bg-blue-500 text-white rounded hover:bg-blue-600";
pub const BTN_SECONDARY: &str = "px-3 py-2 bg-gray-100 hover:bg-gray-200 rounded transition-colors";
pub const BTN_DANGER: &str = "px-4 py-2 bg-red-500 text-white rounded hover:bg-red-600";
pub const BTN_SUCCESS: &str = "px-4 py-2 bg-green-500 text-white rounded hover:bg-green-600";
pub const BTN_ICON: &str =
    "p-1 rounded hover:bg-gray-100 disabled:opacity-50 disabled:cursor-not-allowed";

// Modal and overlay classes
pub const MODAL_OVERLAY: &str =
    "fixed inset-0 bg-black bg-opacity-50 flex items-center justify-center z-50";
pub const MODAL_CONTENT: &str =
    "bg-white rounded-lg shadow-xl p-6 max-w-2xl max-h-[90vh] overflow-auto";

// Card and panel classes
pub const CARD_BASE: &str = "p-4 bg-white rounded-lg shadow";
pub const PANEL_HEADER: &str = "p-md px-lg bg-secondary border-b flex justify-between items-center";
pub const PANEL_BODY: &str = "p-lg bg-surface";

// Table classes
pub const TABLE_HEADER: &str = "text-left p-2 bg-gray-50 font-medium";
pub const TABLE_CELL: &str = "p-2 border-b border-gray-200";
pub const TABLE_ROW_HOVER: &str = "hover:bg-gray-50 transition-colors";

// Status indicators
pub const STATUS_INDICATOR_SUCCESS: &str = "inline-block w-2 h-2 rounded-full bg-green-500";
pub const STATUS_INDICATOR_ERROR: &str = "inline-block w-2 h-2 rounded-full bg-red-500";
pub const STATUS_INDICATOR_WARNING: &str = "inline-block w-2 h-2 rounded-full bg-yellow-500";
pub const STATUS_INDICATOR_IDLE: &str = "inline-block w-2 h-2 rounded-full bg-gray-400";

// Text colors
pub const TEXT_ERROR: &str = "text-red-500";
pub const TEXT_SUCCESS: &str = "text-green-600";
pub const TEXT_WARNING: &str = "text-yellow-600";
pub const TEXT_MUTED: &str = "text-gray-500";
pub const TEXT_PRIMARY: &str = "text-blue-600";

// Common error text classes
pub const ERROR_MESSAGE: &str = "text-red-500 text-sm mt-1";
pub const SUCCESS_MESSAGE: &str = "text-green-600 text-sm mt-1";
pub const WARNING_MESSAGE: &str = "text-yellow-600 text-sm mt-1";

// Badge classes
pub const BADGE_BASE: &str = "px-2 py-1 rounded text-xs font-medium";
pub const BADGE_PRIMARY: &str = "bg-blue-100 text-blue-800";
pub const BADGE_SUCCESS: &str = "bg-green-100 text-green-800";
pub const BADGE_WARNING: &str = "bg-yellow-100 text-yellow-800";
pub const BADGE_ERROR: &str = "bg-red-100 text-red-800";

// Form elements
pub const INPUT_BASE: &str = "w-full px-3 py-2 border border-gray-300 rounded focus:outline-none focus:ring-2 focus:ring-blue-500";
pub const LABEL_BASE: &str = "block text-sm font-medium text-gray-700 mb-1";
pub const REQUIRED_ASTERISK: &str = "text-red-500 ml-1";

// Layout constants
pub const CONTAINER_PADDING: &str = "p-4";
pub const SECTION_SPACING: &str = "mb-6";
pub const GRID_COLS_2: &str = "grid grid-cols-2 gap-4";
pub const GRID_COLS_3: &str = "grid grid-cols-3 gap-4";

// Animation classes
pub const TRANSITION_COLORS: &str = "transition-colors duration-200";
pub const TRANSITION_ALL: &str = "transition-all duration-200";
pub const TRANSITION_OPACITY: &str = "transition-opacity duration-300";

// Z-index levels
pub const Z_DROPDOWN: &str = "z-10";
pub const Z_MODAL: &str = "z-50";
pub const Z_TOOLTIP: &str = "z-40";
pub const Z_NOTIFICATION: &str = "z-60";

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
