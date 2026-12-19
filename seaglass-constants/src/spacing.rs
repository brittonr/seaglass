//! Spacing constants and CSS variable generation.
//!
//! Constant values are generated from `configs/spacing.ncl`.
//! Hand-written CSS variable generation lives in [`authored_owner`].
//! Stable downstream imports continue to use this module and the root
//! `seaglass_constants::{space, padding, margin, radius, z_index, font_size}`
//! compatibility re-exports.

/// Generated spacing outputs owned by `seaglass-config-nickel/src/configs/spacing.ncl`.
///
/// Do not hand-edit values through this owner. Re-generate them with
/// `cargo run --bin seaglass-codegen` and let golden/codegen checks prove drift.
pub mod generated_owner {
    pub use super::super::generated::spacing::*;
}

/// Authored spacing helpers that are not generated artifacts.
pub mod authored_owner {
    /// Generate CSS variable definitions for use in stylesheets.
    #[must_use]
    pub fn generate_css_variables() -> String {
        format!(
            r":root {{
    /* Spacing scale */
    --spacing-xs: {sp_xs};
    --spacing-sm: {sp_sm};
    --spacing-sm-md: {sp_sm_md};
    --spacing-md: {sp_md};
    --spacing-lg: {sp_lg};
    --spacing-xl: {sp_xl};
    --spacing-xl2: {sp_xl2};
    --spacing-xl3: {sp_xl3};
    --spacing-xl4: {sp_xl4};
    
    /* Border radius */
    --radius-xs: {r_xs};
    --radius-sm: {r_sm};
    --radius-md: {r_md};
    --radius-lg: {r_lg};
    --radius-xl: {r_xl};
    
    /* Font sizes */
    --font-size-xs: {f_xs};
    --font-size-sm: {f_sm};
    --font-size-sm-md: {f_sm_md};
    --font-size-md: {f_md};
    --font-size-lg: {f_lg};
    --font-size-xl: {f_xl};
    --font-size-xl2: {f_xl2};
    --font-size-xl3: {f_xl3};
}}",
            sp_xs = super::generated_owner::spacing::XS,
            sp_sm = super::generated_owner::spacing::SM,
            sp_sm_md = super::generated_owner::spacing::SM_MD,
            sp_md = super::generated_owner::spacing::MD,
            sp_lg = super::generated_owner::spacing::LG,
            sp_xl = super::generated_owner::spacing::XL,
            sp_xl2 = super::generated_owner::spacing::XL2,
            sp_xl3 = super::generated_owner::spacing::XL3,
            sp_xl4 = super::generated_owner::spacing::XL4,
            r_xs = super::generated_owner::radius::XS,
            r_sm = super::generated_owner::radius::SM,
            r_md = super::generated_owner::radius::MD,
            r_lg = super::generated_owner::radius::LG,
            r_xl = super::generated_owner::radius::XL,
            f_xs = super::generated_owner::font_size::XS,
            f_sm = super::generated_owner::font_size::SM,
            f_sm_md = super::generated_owner::font_size::SM_MD,
            f_md = super::generated_owner::font_size::MD,
            f_lg = super::generated_owner::font_size::LG,
            f_xl = super::generated_owner::font_size::XL,
            f_xl2 = super::generated_owner::font_size::XL2,
            f_xl3 = super::generated_owner::font_size::XL3,
        )
    }
}

// Compatibility exports: keep historical module paths stable while the owner
// modules document where generated values and authored helpers live.
pub use authored_owner::generate_css_variables;
pub use generated_owner::*;
