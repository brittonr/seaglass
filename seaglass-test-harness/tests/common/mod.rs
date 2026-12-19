use std::future::Future;

pub(crate) fn fail_test(message: impl std::fmt::Display) -> ! {
    assert!(false, "{message}");
    std::process::abort();
}

// Shared by many test binaries; some (e.g. dogfood_ui_parity) never invoke it.
#[allow(unused_macros)]
macro_rules! ok_or_return {
    ($expr:expr, $context:expr) => {
        match $expr {
            Ok(value) => value,
            Err(error) => $crate::common::fail_test(format!("{}: {}", $context, error)),
        }
    };
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        reason = "the test-support module re-exports a macro; call sites cannot qualify an unexported macro_rules definition"
    )
)]
#[allow(unused_imports)]
pub(crate) use ok_or_return;

#[allow(dead_code)]
pub(crate) fn run_async_test<F>(future: F)
where
    F: Future<Output = ()>,
{
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => fail_test(format!("tokio runtime build failed: {error}")),
    };
    runtime.block_on(future);
}
