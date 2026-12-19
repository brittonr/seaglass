use super::{admit_requested_files, reject_stdio_path, RequestedFile};
use crate::cli::errors::Error;
use std::path::Path;

fn artifact<'a>(label: &'static str, path: &'a str) -> RequestedFile<'a> {
    RequestedFile::artifact(label, Path::new(path))
}

fn gated_output<'a>(label: &'static str, path: &'a str) -> RequestedFile<'a> {
    RequestedFile::gated_output(label, Path::new(path))
}

fn source<'a>(label: &'static str, path: &'a str) -> RequestedFile<'a> {
    RequestedFile::protected_source(label, Path::new(path))
}

fn argument_error(files: &[RequestedFile<'_>]) -> String {
    match admit_requested_files(files) {
        Err(Error::InvalidArguments { message }) => message,
        other => panic!("expected an argument error, got {other:?}"),
    }
}

#[test]
fn identical_paths_collide_without_resolving_them() {
    let message = argument_error(&[
        artifact("--output", "missing-parent/out.csv"),
        artifact("--save-sg", "missing-parent/out.csv"),
    ]);

    assert!(
        message.contains("--output") && message.contains("--save-sg"),
        "the diagnostic must name both colliding requests: {message}"
    );
}

#[test]
fn lexical_aliases_collide() {
    let message = argument_error(&[
        artifact("--output", "out.csv"),
        artifact("--log-file", "uncreated/../out.csv"),
    ]);

    assert!(
        message.contains("--output") && message.contains("--log-file"),
        "the diagnostic must name both colliding requests: {message}"
    );
}

#[test]
fn collisions_are_found_between_any_pair() {
    let message = argument_error(&[
        artifact("--output", "out.csv"),
        artifact("--save-sg", "pipeline.sg"),
        artifact("--validation-csv", "./pipeline.sg"),
    ]);

    assert!(
        message.contains("--save-sg") && message.contains("--validation-csv"),
        "the diagnostic must name the colliding pair, not the first request: {message}"
    );
}

#[test]
fn distinct_files_are_admitted() {
    admit_requested_files(&[
        artifact("--output", "out.csv"),
        artifact("--save-sg", "pipeline.sg"),
        artifact("--log-file", "logs/run.log"),
        source("the --input file", "in.csv"),
    ])
    .expect("distinct leaf names stay admissible");
}

#[test]
fn a_lone_file_has_nothing_to_collide_with() {
    admit_requested_files(&[]).expect("no files are admissible");
    admit_requested_files(&[artifact("--output", "out.csv")]).expect("a lone file is admissible");
}

#[test]
fn nameless_artifact_is_rejected_with_its_label() {
    let message = argument_error(&[
        artifact("--output", "out.csv"),
        artifact("--report-json", ".."),
    ]);

    assert!(
        message.contains("--report-json"),
        "the diagnostic must name the request without a file name: {message}"
    );
}

#[test]
fn artifact_cannot_replace_a_protected_source() {
    let message = argument_error(&[
        source("the --input file", "in.csv"),
        artifact("--validation-csv", "./in.csv"),
    ]);

    assert!(
        message.contains("--validation-csv")
            && message.contains("the --input file")
            && message.contains("in.csv"),
        "the diagnostic must name the writer and the file it would replace: {message}"
    );
}

#[test]
fn source_aliases_are_found_through_parent_components() {
    let message = argument_error(&[
        artifact("--save-sg", "uncreated/../pipeline.ncl"),
        source("the --pipeline file", "pipeline.ncl"),
    ]);

    assert!(
        message.contains("--save-sg") && message.contains("the --pipeline file"),
        "the diagnostic must name the writer and the file it would replace: {message}"
    );
}

#[test]
fn gated_output_may_replace_a_source() {
    admit_requested_files(&[
        source("the --input file", "in.csv"),
        gated_output("--output", "uncreated/../in.csv"),
    ])
    .expect("--overwrite is the explicit opt-in for replacing an input in place");
}

#[test]
fn gated_output_still_collides_with_other_published_files() {
    let message = argument_error(&[
        gated_output("--output", "out.csv"),
        artifact("--save-sg", "out.csv"),
    ]);

    assert!(
        message.contains("--output") && message.contains("--save-sg"),
        "an overwrite opt-in covers inputs, not other artifacts: {message}"
    );
}

#[test]
fn sources_may_name_one_file_twice() {
    admit_requested_files(&[
        source("the --input file", "in.csv"),
        source("the pipeline's input file", "in.csv"),
        artifact("--output", "out.csv"),
    ])
    .expect("two reads of one file endanger nothing");
}

#[test]
fn sources_alone_need_no_resolution() {
    admit_requested_files(&[
        source("the --input file", ".."),
        source("the --pipeline file", ""),
    ])
    .expect("without a writer there is nothing to protect");
}

#[test]
fn unresolvable_source_does_not_block_unrelated_artifacts() {
    let dir = tempfile::tempdir().expect("create scratch directory");
    let file = dir.path().join("file.txt");
    std::fs::write(&file, "not a directory").expect("seed regular file");
    let unusable = file.join("in.csv");

    admit_requested_files(&[
        RequestedFile::protected_source("the --input file", &unusable),
        artifact("--output", "out.csv"),
    ])
    .expect("a source that cannot load is reported by the command itself");
}

#[test]
fn parent_that_is_a_file_reports_the_unusable_artifact() {
    let dir = tempfile::tempdir().expect("create scratch directory");
    let file = dir.path().join("file.txt");
    std::fs::write(&file, "not a directory").expect("seed regular file");
    let blocked = file.join("out.csv");

    let result = admit_requested_files(&[
        artifact("--output", "out.csv"),
        RequestedFile::artifact("--save-sg", &blocked),
    ]);

    assert!(
        matches!(result, Err(Error::OutputWrite { .. })),
        "an unusable parent is an output failure, not a collision: {result:?}"
    );
}

#[cfg(unix)]
#[test]
fn symlinked_parent_resolves_to_its_target_entry() {
    let dir = tempfile::tempdir().expect("create scratch directory");
    let real = dir.path().join("real");
    std::fs::create_dir(&real).expect("create real parent");
    let alias = dir.path().join("alias");
    std::os::unix::fs::symlink(&real, &alias).expect("create parent alias");
    let through_real = real.join("out.csv");
    let through_alias = alias.join("out.csv");

    let result = admit_requested_files(&[
        RequestedFile::artifact("--output", &through_real),
        RequestedFile::artifact("--save-sg", &through_alias),
    ]);

    assert!(
        matches!(result, Err(Error::InvalidArguments { .. })),
        "a parent alias must resolve to the same entry: {result:?}"
    );
}

#[cfg(unix)]
#[test]
fn symlinked_parent_exposes_a_protected_source() {
    let dir = tempfile::tempdir().expect("create scratch directory");
    let real = dir.path().join("real");
    std::fs::create_dir(&real).expect("create real parent");
    let alias = dir.path().join("alias");
    std::os::unix::fs::symlink(&real, &alias).expect("create parent alias");
    let input = real.join("in.csv");
    let through_alias = alias.join("in.csv");

    let result = admit_requested_files(&[
        RequestedFile::protected_source("the --input file", &input),
        RequestedFile::artifact("--validation-report", &through_alias),
    ]);

    assert!(
        matches!(result, Err(Error::InvalidArguments { .. })),
        "a report written through a directory alias would still replace the input: {result:?}"
    );
}

#[cfg(unix)]
#[test]
fn leaf_symlinks_remain_distinct_entries() {
    let dir = tempfile::tempdir().expect("create scratch directory");
    let target = dir.path().join("out.csv");
    std::fs::write(&target, "previous").expect("seed target");
    let link = dir.path().join("link.csv");
    std::os::unix::fs::symlink(&target, &link).expect("create leaf symlink");

    admit_requested_files(&[
        RequestedFile::artifact("--output", &target),
        RequestedFile::artifact("--save-sg", &link),
    ])
    .expect("publication replaces each leaf entry, so leaf aliases stay independent");
}

#[test]
fn a_gated_output_may_replace_input_data_but_not_the_pipeline_definition() {
    // `-o p.json --overwrite` wrote the rows over the pipeline file and exited 0.
    let dir = tempfile::tempdir().expect("create scratch directory");
    let pipeline = dir.path().join("p.json");
    let input = dir.path().join("in.csv");

    let definition = admit_requested_files(&[
        RequestedFile::protected_definition("the --pipeline file", &pipeline),
        RequestedFile::gated_output("--output", &pipeline),
    ]);
    assert!(
        matches!(definition, Err(Error::InvalidArguments { .. })),
        "a gated output must not replace the pipeline definition: {definition:?}"
    );

    admit_requested_files(&[
        RequestedFile::protected_source("the pipeline input file", &input),
        RequestedFile::gated_output("--output", &input),
    ])
    .expect("--overwrite may still replace an input data file");
}

#[cfg(unix)]
#[test]
fn a_log_file_leaf_symlink_resolves_to_the_file_it_appends_to() {
    // `--log-file` opens the existing file and appends, so a leaf symlink writes through to its
    // target; the admission used to keep leaves unresolved (right for atomic replace) and let a
    // log file append into the pipeline input.
    let dir = tempfile::tempdir().expect("create scratch directory");
    let input = dir.path().join("in.csv");
    std::fs::write(&input, "id\n1\n").expect("seed input");
    let link = dir.path().join("run.log");
    std::os::unix::fs::symlink(&input, &link).expect("create leaf symlink");

    let result = admit_requested_files(&[
        RequestedFile::protected_source("the pipeline input file", &input),
        RequestedFile::in_place_artifact("--log-file", &link),
    ]);

    assert!(
        matches!(result, Err(Error::InvalidArguments { .. })),
        "a log file symlinked to the input appends into it: {result:?}"
    );

    // A validation report writes in place too, so its leaf resolves as well.
    let report = dir.path().join("report.csv");
    std::os::unix::fs::symlink(&input, &report).expect("create report leaf symlink");
    let report_result = admit_requested_files(&[
        RequestedFile::protected_source("the pipeline input file", &input),
        RequestedFile::in_place_artifact("--validation-csv", &report),
    ]);
    assert!(
        matches!(report_result, Err(Error::InvalidArguments { .. })),
        "a report symlinked to the input truncates it: {report_result:?}"
    );

    let other = dir.path().join("other.log");
    admit_requested_files(&[
        RequestedFile::protected_source("the pipeline input file", &input),
        RequestedFile::in_place_artifact("--log-file", &other),
    ])
    .expect("an appending log file beside the input is fine");
}

#[test]
fn an_artifact_with_a_trailing_separator_is_refused_before_the_run() {
    // `Path::file_name` ignores a trailing separator, so `--save-sg x/` created a file named `x`
    // while `--validation-csv x/` failed later with "Is a directory".
    let dir = tempfile::tempdir().expect("create scratch directory");
    let pipeline = dir.path().join("p.json");
    std::fs::write(&pipeline, "{}").expect("seed pipeline");
    let destination = dir.path().join("x").join("");

    let error = admit_requested_files(&[
        RequestedFile::protected_source("the --pipeline file", &pipeline),
        RequestedFile::artifact("--save-sg", &destination),
    ])
    .expect_err("a trailing separator must be refused");
    let Error::InvalidArguments { message } = error else {
        panic!("expected an argument error");
    };
    assert!(message.contains("--save-sg"), "{message}");
    assert!(
        message.contains("must name a file, not a directory"),
        "{message}"
    );
}

#[test]
fn an_artifact_naming_a_directory_is_refused_before_the_run() {
    // `--save-sg reports` used to run the pipeline and then fail with
    // "output publication failed (NotCommitted): destination not committed: Rename".
    let dir = tempfile::tempdir().expect("create scratch directory");
    let destination = dir.path().join("reports");
    std::fs::create_dir(&destination).expect("create destination directory");

    let pipeline = dir.path().join("p.json");
    std::fs::write(&pipeline, "{}").expect("seed pipeline");
    let error = admit_requested_files(&[
        RequestedFile::protected_source("the --pipeline file", &pipeline),
        RequestedFile::artifact("--save-sg", &destination),
    ])
    .expect_err("a directory destination must be refused");
    let Error::InvalidArguments { message } = error else {
        panic!("expected an argument error");
    };
    assert!(message.contains("--save-sg"), "{message}");
    assert!(
        message.contains("must name a file, not a directory"),
        "{message}"
    );
}

#[test]
fn a_dash_destination_is_refused_instead_of_created() {
    // `-o -` used to create a file literally named `-` while stdout showed logs.
    for label in ["--output", "--save-sg", "--validation-csv", "--log-file"] {
        let error = reject_stdio_path(label, Path::new("-"))
            .expect_err("'-' is not stdout for a file flag");
        let Error::InvalidArguments { message } = error else {
            panic!("expected an argument error");
        };
        assert!(message.contains(label), "{message}");
        assert!(message.contains("is not stdin/stdout here"), "{message}");
        // `--report-json` is a `seaglass-run` option; a bare name sends `seaglass-cli`
        // users looking for a flag their binary does not have.
        assert!(message.contains("seaglass-run --report-json"), "{message}");
    }
    assert!(reject_stdio_path("--output", Path::new("out.csv")).is_ok());
    assert!(reject_stdio_path("--output", Path::new("./-")).is_ok());
}
