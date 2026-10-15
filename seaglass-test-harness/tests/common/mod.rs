use std::future::Future;

pub(crate) fn fail_test(message: impl std::fmt::Display) -> ! {
    assert!(false, "{message}");
    std::process::abort();
}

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

#[allow(dead_code)]
pub(crate) const WORKFLOW_FIRST_NAME: &str = "Alice";

/// Import a small caller-owned fixture through the same controls as a user.
#[allow(dead_code)]
pub(crate) async fn import_workflow_data(
    harness: &seaglass_test_harness::harness::WebTestHarness<
        seaglass_test_harness::drivers::omp::OmpDriver,
    >,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    use seaglass_test_harness::{test_setup, wait_profiles};

    test_setup::run_command_palette_command(
        harness,
        test_setup::CommandPaletteCommand {
            query: "New Pipeline",
            item_test_id: "command-palette-item-new_pipeline",
        },
    )
    .await?;
    test_setup::click_menu_item(
        harness,
        test_setup::MenuItemTarget {
            menu_test_id: "pipeline-menu",
            item_test_id: "pipeline-add-node-button",
        },
    )
    .await?;
    harness.wait_for_test_id("node-card-0", wait_profiles::FLOW_NODE_CREATE).await?;
    harness.click_by_test_id("node-card-0").await?;
    harness.wait_for_test_id("file-picker-input", wait_profiles::FILE_PICKER).await?;
    let contents = format!("customer_id,name,age\n1,{WORKFLOW_FIRST_NAME},21\n2,Bob,34\n3,Carol,55\n");
    test_setup::upload_text_file_to_input(
        harness,
        test_setup::TextFileUpload {
            input_test_id: "file-picker-input",
            file_name: "workflow-contract.csv",
            mime_type: "text/csv",
            contents: &contents,
        },
    )
    .await?;
    harness.wait_for_app_idle(wait_profiles::FILE_IMPORT).await?;
    harness.click_by_test_id("apply-button").await?;
    harness.wait_for_app_idle(wait_profiles::APP_IDLE).await?;
    harness.wait_for_text("3 rows", wait_profiles::FILE_IMPORT).await
}

/// Add a deterministic warning rule to the imported workflow fixture.
#[allow(dead_code)]
pub(crate) async fn import_validation_data(
    harness: &seaglass_test_harness::harness::WebTestHarness<
        seaglass_test_harness::drivers::omp::OmpDriver,
    >,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    use seaglass_test_harness::{test_setup, wait_profiles};

    import_workflow_data(harness).await?;
    test_setup::upload_text_file_to_input(
        harness,
        test_setup::TextFileUpload {
            input_test_id: "open-pipeline-input",
            file_name: "validation-contract.json",
            mime_type: "application/json",
            contents: r#"{
                "version": "0.1", "metadata": {}, "io": {},
                "execution": {}, "validation": {},
                "pipeline": [{
                    "id": "validation-contract", "name": "Validation contract",
                    "input_source": "original", "transformations": [],
                    "validations": [{
                        "name": "Minimum contract age", "expression": "age >= 30",
                        "error_message": "Contract age must be at least 30",
                        "mode": "warn", "severity": "warning", "index": 0
                    }]
                }]
            }"#,
        },
    )
    .await?;
    harness.wait_for_app_idle(wait_profiles::FILE_IMPORT).await?;
    harness.wait_for_test_id("node-card-0", wait_profiles::FILE_IMPORT).await?;
    harness.click_by_test_id("node-card-0").await?;
    harness.click_by_test_id("apply-button").await?;
    harness.wait_for_app_idle(wait_profiles::APP_IDLE).await?;
    harness.wait_for_text("Contract age must be at least 30", wait_profiles::FILE_IMPORT).await
}
