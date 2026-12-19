//! @generated from configs/spacing.ncl — do not edit manually.
//! Re-generate with: cargo run --bin seaglass-codegen

// Generated module name matches the stable downstream import path.
#[allow(clippy::module_inception)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::type_accumulation,
        reason = "generated spacing token namespace preserves stable downstream constant paths"
    )
)]
pub mod spacing {
    /// Extra small spacing (2px)
    pub const XS: &str = "2px";
    pub const XS_VALUE: i32 = 2;

    /// Small spacing (4px)
    pub const SM: &str = "4px";
    pub const SM_VALUE: i32 = 4;

    /// Small-medium spacing (6px)
    pub const SM_MD: &str = "6px";
    pub const SM_MD_VALUE: i32 = 6;

    /// Medium spacing (8px)
    pub const MD: &str = "8px";
    pub const MD_VALUE: i32 = 8;

    /// Large spacing (12px)
    pub const LG: &str = "12px";
    pub const LG_VALUE: i32 = 12;

    /// Extra large spacing (16px)
    pub const XL: &str = "16px";
    pub const XL_VALUE: i32 = 16;

    /// 2x Extra large spacing (24px)
    pub const XL2: &str = "24px";
    pub const XL2_VALUE: i32 = 24;

    /// 3x Extra large spacing (32px)
    pub const XL3: &str = "32px";
    pub const XL3_VALUE: i32 = 32;

    /// 4x Extra large spacing (48px)
    pub const XL4: &str = "48px";
    pub const XL4_VALUE: i32 = 48;

}

pub mod padding {
    pub const NONE: &str = "0";
    pub const XS: &str = super::spacing::XS;
    pub const SM: &str = super::spacing::SM;
    pub const MD: &str = super::spacing::MD;
    pub const LG: &str = super::spacing::LG;
    pub const XL: &str = super::spacing::XL;
    pub const BUTTON: &str = "6px 12px";
    pub const INPUT: &str = "4px 8px";
    pub const CARD: &str = super::spacing::XL;
    pub const MODAL: &str = super::spacing::XL2;
}

pub mod margin {
    pub const NONE: &str = "0";
    pub const XS: &str = super::spacing::XS;
    pub const SM: &str = super::spacing::SM;
    pub const MD: &str = super::spacing::MD;
    pub const LG: &str = super::spacing::LG;
    pub const XL: &str = super::spacing::XL;
    pub const AUTO: &str = "auto";
    pub const SECTION: &str = super::spacing::XL3;
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::type_accumulation,
        reason = "generated radius token namespace preserves stable downstream constant paths"
    )
)]
pub mod radius {
    /// Extra small radius (2px)
    pub const XS: &str = "2px";
    pub const XS_VALUE: i32 = 2;

    /// Small radius (3px)
    pub const SM: &str = "3px";
    pub const SM_VALUE: i32 = 3;

    /// Medium radius (4px)
    pub const MD: &str = "4px";
    pub const MD_VALUE: i32 = 4;

    /// Large radius (6px)
    pub const LG: &str = "6px";
    pub const LG_VALUE: i32 = 6;

    /// Extra large radius (8px)
    pub const XL: &str = "8px";
    pub const XL_VALUE: i32 = 8;

    pub const FULL: &str = "50%";
    pub const NONE: &str = "0";
}

pub mod z_index {
    /// Base level for dropdowns
    pub const DROPDOWN: &str = "50";
    pub const DROPDOWN_VALUE: i32 = 50;

    /// Mid level for overlays
    pub const OVERLAY: &str = "999";
    pub const OVERLAY_VALUE: i32 = 999;

    /// High level for modals
    pub const MODAL: &str = "1000";
    pub const MODAL_VALUE: i32 = 1000;

    /// Highest level for tooltips
    pub const TOOLTIP: &str = "10000";
    pub const TOOLTIP_VALUE: i32 = 10000;

}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::type_accumulation,
        reason = "generated font-size token namespace preserves stable downstream constant paths"
    )
)]
pub mod font_size {
    /// Extra small font (8px)
    pub const XS: &str = "8px";
    pub const XS_VALUE: i32 = 8;

    /// Small font (10px)
    pub const SM: &str = "10px";
    pub const SM_VALUE: i32 = 10;

    /// Small-large font (11px)
    pub const SM_LG: &str = "11px";
    pub const SM_LG_VALUE: i32 = 11;

    /// Small-medium font (12px)
    pub const SM_MD: &str = "12px";
    pub const SM_MD_VALUE: i32 = 12;

    /// Medium-small font (13px)
    pub const MD_SM: &str = "13px";
    pub const MD_SM_VALUE: i32 = 13;

    /// Medium font - base size (14px)
    pub const MD: &str = "14px";
    pub const MD_VALUE: i32 = 14;

    /// Large font (16px)
    pub const LG: &str = "16px";
    pub const LG_VALUE: i32 = 16;

    /// Extra large font (18px)
    pub const XL: &str = "18px";
    pub const XL_VALUE: i32 = 18;

    /// 2x Extra large font (20px)
    pub const XL2: &str = "20px";
    pub const XL2_VALUE: i32 = 20;

    /// 3x Extra large font (24px)
    pub const XL3: &str = "24px";
    pub const XL3_VALUE: i32 = 24;

}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::type_accumulation,
        reason = "generated CSS variable families preserve stable nested downstream constant paths"
    )
)]
pub mod css_vars {
    pub mod spacing {
        pub const XS: &str = "var(--spacing-xs)";
        pub const SM: &str = "var(--spacing-sm)";
        pub const SM_MD: &str = "var(--spacing-sm-md)";
        pub const MD: &str = "var(--spacing-md)";
        pub const LG: &str = "var(--spacing-lg)";
        pub const XL: &str = "var(--spacing-xl)";
        pub const XL2: &str = "var(--spacing-xl2)";
        pub const XL3: &str = "var(--spacing-xl3)";
        pub const XL4: &str = "var(--spacing-xl4)";
    }
    pub mod radius {
        pub const XS: &str = "var(--radius-xs)";
        pub const SM: &str = "var(--radius-sm)";
        pub const MD: &str = "var(--radius-md)";
        pub const LG: &str = "var(--radius-lg)";
        pub const XL: &str = "var(--radius-xl)";
    }
    pub mod font_size {
        pub const XS: &str = "var(--font-size-xs)";
        pub const SM: &str = "var(--font-size-sm)";
        pub const SM_MD: &str = "var(--font-size-sm-md)";
        pub const MD: &str = "var(--font-size-md)";
        pub const LG: &str = "var(--font-size-lg)";
        pub const XL: &str = "var(--font-size-xl)";
        pub const XL2: &str = "var(--font-size-xl2)";
        pub const XL3: &str = "var(--font-size-xl3)";
    }
}
