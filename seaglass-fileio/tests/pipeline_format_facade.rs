#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_fileio::pipeline_format::{PipelineFormat, ALL_FORMATS};

const EXPECTED_FORMAT_COUNT: usize = 5;

#[test]
fn pipeline_format_facade_reexports_pipeline_io_symbols() {
    assert_eq!(ALL_FORMATS.len(), EXPECTED_FORMAT_COUNT);
    assert_eq!(
        PipelineFormat::from_extension("workflow.ncl"),
        Some(PipelineFormat::Nickel)
    );
    assert_eq!(
        PipelineFormat::from_extension("workflow.json"),
        Some(PipelineFormat::Json)
    );
    assert_eq!(
        PipelineFormat::from_extension("workflow.sg"),
        Some(PipelineFormat::SeaglassBinary)
    );
    assert_eq!(
        PipelineFormat::from_extension("workflow.pr"),
        Some(PipelineFormat::PreservesText)
    );
    assert_eq!(
        PipelineFormat::from_extension("workflow.prb"),
        Some(PipelineFormat::PreservesBinary)
    );
}

#[test]
fn pipeline_format_facade_rejects_unsupported_extension() {
    assert_eq!(PipelineFormat::from_extension("workflow.txt"), None);
}
