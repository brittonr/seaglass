mod shell;

mod parts {
    include!("driver/core/entry.rs");
    include!("driver/core/validation.rs");
    include!("driver/core/helpers.rs");
    include!("driver/generated/colors.rs");
    include!("driver/generated/spacing.rs");
    include!("driver/dimensions/head.rs");
    include!("driver/dimensions/tail.rs");
    include!("driver/config/head.rs");
    include!("driver/config/tail.rs");
    include!("driver/generated/messages.rs");
    include!("driver/generated/ui.rs");
    include!("driver/generated/data.rs");
    include!("driver/generated/keys.rs");
    include!("driver/generated/outputs.rs");
    include!("driver/core/tests.rs");
}

pub use parts::run_from_env;
