fn clean_input() -> Input {
    Input {
        active_changes: Vec::new(),
        archive_names: vec![ARCHIVE.to_string()],
        delta_specs: vec![DeltaSpec {
            archive_name: ARCHIVE.to_string(),
            relative_spec_path: SPEC_PATH.to_string(),
            content: format!("# Delta\n\n### Requirement\nr[{REQUIREMENT}]\n"),
        }],
        accepted_specs: vec![AcceptedSpecInput {
            relative_spec_path: SPEC_PATH.to_string(),
            content: format!("# Accepted\n\n### Requirement [r[{REQUIREMENT}]]\n"),
        }],
        archived_tasks: vec![ArchivedTasksInput {
            archive_name: ARCHIVE.to_string(),
            content: format!("# Tasks\n\n- [x] evidence under `.cairn/archive/{ARCHIVE}/evidence/`\n"),
        }],
    }
}
