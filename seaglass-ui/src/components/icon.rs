use dioxus::prelude::*;

const ICON_SVG_CLASS: &str = "icon icon-svg";
const ICON_EMOJI_CLASS: &str = "icon icon-emoji";

/// Icon names following a consistent naming convention
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconName {
    // File & Document
    File,
    FileAdd,
    FileRemove,
    FileExport,
    FileImport,
    Folder,
    FolderOpen,

    // Actions
    Add,
    Remove,
    Edit,
    Delete,
    Save,
    Cancel,
    Check,
    Close,
    Refresh,
    Search,
    Filter,
    Sort,

    // Navigation
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    ChevronUp,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    Menu,
    Home,

    // Status
    Info,
    Warning,
    Error,
    Success,
    Question,

    // Data
    Database,
    Table,
    Column,
    Row,
    Transform,
    Pipeline,

    // UI
    Settings,
    User,
    Lock,
    Unlock,
    Eye,
    EyeOff,
    Copy,
    Paste,
    Download,
    Upload,

    // Validation
    Validate,
    Rule,
    RuleSet,

    // Common
    Play,
    Pause,
    Stop,
    History,
    Calendar,
    Clock,
}

impl IconName {
    /// Get the SVG path for the icon
    const fn svg_path(&self) -> &'static str {
        match self {
            // File & Document
            IconName::File => {
                "M13 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z M13 2v7h7"
            }
            IconName::FileAdd => {
                "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z M14 2v6h6 M12 18v-6 M9 15h6"
            }
            IconName::FileRemove => {
                "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z M14 2v6h6 M9 15h6"
            }
            IconName::FileExport => {
                "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z M14 2v6h6 M16 17l3-3-3-3 M19 14H9"
            }
            IconName::FileImport => {
                "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z M14 2v6h6 M12 17l-3-3 3-3 M9 14h10"
            }
            IconName::Folder => {
                "M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"
            }
            IconName::FolderOpen => {
                "M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z M2 10h20"
            }

            // Actions
            IconName::Add => "M12 5v14 M5 12h14",
            IconName::Remove => "M5 12h14",
            IconName::Edit => {
                "M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7 M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z"
            }
            IconName::Delete => {
                "M3 6h18 M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2 M10 11v6 M14 11v6"
            }
            IconName::Save => {
                "M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z M17 21v-8H7v8 M7 3v5h8"
            }
            IconName::Cancel => "M18 6L6 18 M6 6l12 12",
            IconName::Check => "M20 6L9 17l-5-5",
            IconName::Close => "M18 6L6 18 M6 6l12 12",
            IconName::Refresh => {
                "M23 4v6h-6 M1 20v-6h6 M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15"
            }
            IconName::Search => "M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16z M21 21l-4.35-4.35",
            IconName::Filter => "M22 3H2l8 9.46V19l4 2v-8.54L22 3z",
            IconName::Sort => "M11 5h10 M11 12h7 M11 19h4 M3 5l4 4 4-4",

            // Navigation
            IconName::ArrowUp => "M12 19V5 M5 12l7-7 7 7",
            IconName::ArrowDown => "M12 5v14 M19 12l-7 7-7-7",
            IconName::ArrowLeft => "M19 12H5 M12 19l-7-7 7-7",
            IconName::ArrowRight => "M5 12h14 M12 5l7 7-7 7",
            IconName::ChevronUp => "M18 15l-6-6-6 6",
            IconName::ChevronDown => "M6 9l6 6 6-6",
            IconName::ChevronLeft => "M15 18l-6-6 6-6",
            IconName::ChevronRight => "M9 18l6-6-6-6",
            IconName::Menu => "M3 12h18 M3 6h18 M3 18h18",
            IconName::Home => "M3 9l9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z M9 22V12h6v10",

            // Status
            IconName::Info => "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20z M12 16v-4 M12 8h.01",
            IconName::Warning => {
                "M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z M12 9v4 M12 17h.01"
            }
            IconName::Error => "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20z M15 9l-6 6 M9 9l6 6",
            IconName::Success => "M22 11.08V12a10 10 0 1 1-5.93-9.14 M22 4L12 14.01l-3-3",
            IconName::Question => {
                "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20z M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3 M12 17h.01"
            }

            // Data
            IconName::Database => {
                "M3 7c0 1.1 2.2 2 5 2s5-.9 5-2M3 7c0-1.1 2.2-2 5-2s5 .9 5 2M3 7v10c0 1.1 2.2 2 5 2s5-.9 5-2V7M3 12c0 1.1 2.2 2 5 2s5-.9 5-2"
            }
            IconName::Table => "M3 3h18v18H3zM3 9h18M3 15h18M9 3v18M15 3v18",
            IconName::Column => "M3 3h18v18H3zM12 3v18",
            IconName::Row => "M3 3h18v18H3zM3 12h18",
            IconName::Transform => {
                "M12 2l3.09 6.26L22 9.27l-5 4.87 1.18 6.88L12 17.77l-6.18 3.25L7 14.14 2 9.27l6.91-1.01L12 2z"
            }
            IconName::Pipeline => "M22 12h-4l-3 9L9 3l-3 9H2",

            // UI
            IconName::Settings => {
                "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z"
            }
            IconName::User => {
                "M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2 M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8z"
            }
            IconName::Lock => {
                "M7 11V7a5 5 0 0 1 10 0v4 M5 11h14a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2z"
            }
            IconName::Unlock => {
                "M7 11V7a5 5 0 0 1 9.9-1 M5 11h14a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2z"
            }
            IconName::Eye => {
                "M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z"
            }
            IconName::EyeOff => {
                "M17.94 17.94A10.07 10.07 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.16 3.19m-6.72-1.07a3 3 0 1 1-4.24-4.24 M1 1l22 22"
            }
            IconName::Copy => {
                "M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2 M9 14h6 M9 18h6 M9 10h6"
            }
            IconName::Paste => {
                "M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2 M9 2h6a1 1 0 0 1 1 1v2a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1z"
            }
            IconName::Download => {
                "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4 M7 10l5 5 5-5 M12 15V3"
            }
            IconName::Upload => "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4 M17 8l-5-5-5 5 M12 3v12",

            // Validation
            IconName::Validate => {
                "M9 11l3 3L22 4 M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11"
            }
            IconName::Rule => "M3 6h18 M3 12h18 M3 18h10",
            IconName::RuleSet => "M8 6h13 M8 12h13 M8 18h13 M3 6h.01 M3 12h.01 M3 18h.01",

            // Common
            IconName::Play => "M5 3l14 9-14 9V3z",
            IconName::Pause => "M6 4h4v16H6zM14 4h4v16h-4z",
            IconName::Stop => "M4 4h16v16H4z",
            IconName::History => "M12 8v4l3 3m6-3a9 9 0 1 1-18 0 9 9 0 0 1 18 0z",
            IconName::Calendar => {
                "M8 2v4 M16 2v4 M3 10h18 M5 4h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z"
            }
            IconName::Clock => "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20z M12 6v6l4 2",
        }
    }

    /// Get the emoji fallback for the icon
    pub fn emoji(&self) -> &'static str {
        match self {
            // File & Document
            IconName::File => "📄",
            IconName::FileAdd => "📄➕",
            IconName::FileRemove => "📄➖",
            IconName::FileExport => "📤",
            IconName::FileImport => "📥",
            IconName::Folder => "📁",
            IconName::FolderOpen => "📂",

            // Actions
            IconName::Add => "➕",
            IconName::Remove => "➖",
            IconName::Edit => "✏️",
            IconName::Delete => "🗑️",
            IconName::Save => "💾",
            IconName::Cancel => "❌",
            IconName::Check => "✅",
            IconName::Close => "✖️",
            IconName::Refresh => "🔄",
            IconName::Search => "🔍",
            IconName::Filter => "🔽",
            IconName::Sort => "↕️",

            // Navigation
            IconName::ArrowUp => "⬆️",
            IconName::ArrowDown => "⬇️",
            IconName::ArrowLeft => "⬅️",
            IconName::ArrowRight => "➡️",
            IconName::ChevronUp => "︿",
            IconName::ChevronDown => "﹀",
            IconName::ChevronLeft => "‹",
            IconName::ChevronRight => "›",
            IconName::Menu => "☰",
            IconName::Home => "🏠",

            // Status
            IconName::Info => "ℹ️",
            IconName::Warning => "⚠️",
            IconName::Error => "❌",
            IconName::Success => "✅",
            IconName::Question => "❓",

            // Data
            IconName::Database => "🗄️",
            IconName::Table => "📊",
            IconName::Column => "📏",
            IconName::Row => "📋",
            IconName::Transform => "🔄",
            IconName::Pipeline => "🚰",

            // UI
            IconName::Settings => "⚙️",
            IconName::User => "👤",
            IconName::Lock => "🔒",
            IconName::Unlock => "🔓",
            IconName::Eye => "👁️",
            IconName::EyeOff => "🚫",
            IconName::Copy => "📋",
            IconName::Paste => "📋",
            IconName::Download => "⬇️",
            IconName::Upload => "⬆️",

            // Validation
            IconName::Validate => "✓",
            IconName::Rule => "📏",
            IconName::RuleSet => "📐",

            // Common
            IconName::Play => "▶️",
            IconName::Pause => "⏸️",
            IconName::Stop => "⏹️",
            IconName::History => "📜",
            IconName::Calendar => "📅",
            IconName::Clock => "🕐",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconSize {
    Small,
    Medium,
    Large,
    ExtraLarge,
}

#[derive(Props, Clone, PartialEq)]
pub struct IconProps {
    /// The icon to display
    pub icon: IconName,

    /// Icon rendered dimension in pixels
    #[props(default = IconSize::Medium)]
    pub dimension_px: IconSize,

    /// Icon color (CSS color value)
    #[props(default = "currentColor".to_string())]
    pub color: String,

    /// Whether to use emoji fallback instead of SVG
    #[props(default = false)]
    pub is_emoji_fallback: bool,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn Icon(props: IconProps) -> Element {
    let size = icon_size_to_meteorite(props.dimension_px);
    let class = icon_classes(props.is_emoji_fallback, &props.class);

    rsx! {
        met_widgets::Icon {
            icon: met_widgets::IconName::Info,
            size,
            color: props.color,
            class,
            testid: props.testid,
            emoji_fallback: props.is_emoji_fallback,
            svg_path: Some(props.icon.svg_path()),
            emoji: Some(props.icon.emoji()),
        }
    }
}

const fn icon_size_to_meteorite(size: IconSize) -> met_core::Size {
    match size {
        IconSize::Small => met_core::Size::Sm,
        IconSize::Medium => met_core::Size::Md,
        IconSize::Large => met_core::Size::Lg,
        IconSize::ExtraLarge => met_core::Size::Xl,
    }
}

fn icon_classes(is_emoji_fallback: bool, extra_class: &str) -> String {
    let base_class = if is_emoji_fallback {
        ICON_EMOJI_CLASS
    } else {
        ICON_SVG_CLASS
    };

    join_classes(&[base_class, extra_class])
}

fn join_classes(classes: &[&str]) -> String {
    classes
        .iter()
        .copied()
        .filter(|class| !class.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXTRA_CLASS: &str = "custom-icon";

    #[test]
    fn icon_size_mapping_preserves_extra_large_size() {
        let size = icon_size_to_meteorite(IconSize::ExtraLarge);

        assert_eq!(size, met_core::Size::Xl);
    }

    #[test]
    fn icon_classes_include_svg_base_and_extra_class() {
        let classes = icon_classes(false, EXTRA_CLASS);

        assert_eq!(classes, "icon icon-svg custom-icon");
    }

    #[test]
    fn icon_classes_include_emoji_base_and_omit_empty_extra_class() {
        let classes = icon_classes(true, "");

        assert_eq!(classes, "icon icon-emoji");
    }

    #[test]
    fn icon_catalog_still_provides_seaglass_specific_paths() {
        assert_eq!(IconName::Pipeline.emoji(), "🚰");
        assert!(!IconName::Pipeline.svg_path().is_empty());
    }
}
