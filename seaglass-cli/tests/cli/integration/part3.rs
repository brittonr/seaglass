#[test]
fn list_transformations_alias_ls() {
    let out = cli().arg("ls").output_or_abort("run cli command");
    assert!(out.status.success(), "ls alias should work");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("UpperCase"));
}

// ---------------------------------------------------------------------------
// contracts subcommand
// ---------------------------------------------------------------------------

#[test]
fn contracts_all() {
    let out = cli().arg("contracts").output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "contracts should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("Transformation Parameter Contracts"),
        "should show header: {stdout}"
    );
}

#[test]
fn contracts_single() {
    let out = cli()
        .args(["contracts", "RegexReplace"])
        .output_or_abort("run cli command");

    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_contains_any(
        &stdout,
        &["pattern", "regex"],
        "RegexReplace contract should mention pattern",
    );
}

#[test]
fn contracts_unknown_type() {
    let out = cli()
        .args(["contracts", "NonexistentTransform"])
        .output_or_abort("run cli command");

    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_contains_any(
        &stderr,
        &["NonexistentTransform", "Unknown"],
        "should mention unknown transform",
    );
}

#[test]
fn contracts_unknown_type_suggests_the_closest_name() {
    let out = cli()
        .args(["contracts", "Uppercas"])
        .output_or_abort("run cli command");

    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("did you mean 'UpperCase'?"),
        "contracts should suggest the closest registered name: {stderr}"
    );
    assert!(
        stderr.contains("'seaglass-cli list-transformations'"),
        "the unknown-contract hint names the real command: {stderr}"
    );
}

#[test]
fn generated_contracts_check_the_params_of_a_whole_transformation_record() {
    // The generated records were closed, so `transformation | C.Round` failed on a valid
    // transformation with "extra fields `type`, `column`, ..." and the file had no use.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "price,name\n1.26,Ann\n");
    let save_stdout = |args: &[&str], file: &str| {
        let out = cli()
            .args(args)
            .output_or_abort("print generated contracts");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        write_text(
            &dir.path().join(file),
            String::from_utf8_lossy(&out.stdout).as_ref(),
            "save generated contracts",
        );
    };
    save_stdout(&["contracts", "--nickel"], "transformation_contracts.ncl");
    save_stdout(&["contracts", "Round"], "round_contract.ncl");
    save_stdout(&["contracts", "RenameColumn"], "rename_contract.ncl");

    let run = |transformation: &str| {
        let source = format!(
            "let C = import \"transformation_contracts.ncl\" in\n\
             {{ version = \"0.1.0\", io = {{ input_files = [\"in.csv\"], output_file = \"out.csv\" }},\n\
             pipeline = [{{ id = \"n1\", name = \"N\", input_source = \"original\",\n\
             transformations = [({transformation})] }}] }}"
        );
        write_text(
            &dir.path().join("p.ncl"),
            &source,
            "write contract pipeline",
        );
        let out = cli()
            .current_dir(dir.path())
            .args(["-p", "p.ncl", "--overwrite"])
            .output_or_abort("run pipeline with an applied contract");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        (out.status.code(), log)
    };
    let round = |params: &str, contract: &str| {
        format!(
            "{{ \"type\" = \"Round\", column = \"price\", description = \"\", enabled = true, \
             index = 0, params = {{ {params} }} }} | {contract}"
        )
    };
    let rename = |params: &str| {
        format!(
            "{{ \"type\" = \"RenameColumn\", column = \"name\", description = \"\", enabled = true, \
             index = 0, params = {{ {params} }} }} | (import \"rename_contract.ncl\")"
        )
    };

    for contract in ["C.Round", "(import \"round_contract.ncl\")"] {
        let (code, log) = run(&round("decimals = \"1\"", contract));
        assert_eq!(code, Some(0), "{contract}: {log}");
        assert_eq!(
            read_text(&dir.path().join("out.csv"), "read rounded output"),
            "price,name\n1.3,Ann\n"
        );
        let (code, log) = run(&round("decimal = \"1\"", contract));
        assert_eq!(code, Some(3), "{contract}: {log}");
    }
    let (code, log) = run(&rename("new_name = \"customer\""));
    assert_eq!(code, Some(0), "{log}");
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read renamed output"),
        "price,customer\n1.26,Ann\n"
    );
    let (code, log) = run(&rename(""));
    assert_eq!(code, Some(3), "{log}");
}

// ---------------------------------------------------------------------------
// convert subcommand
// ---------------------------------------------------------------------------

#[test]
fn authored_helper_rules_survive_conversion_and_still_run() {
    // `V.with_indices`/`V.rule` are the documented way to author node rules; a converted JSON
    // pipeline must keep their fields (mode, severity, message, order) and check the same rows.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "amount,status\n10,paid\n30,new\n");
    write_text(
        &dir.path().join("p.ncl"),
        r#"let V = import "validations.ncl" in
{
  version = "0.1.0",
  io = { input_files = ["in.csv"], output_file = "out.csv" },
  pipeline = [{
    id = "n1", name = "N", input_source = "original", transformations = [],
    validations = V.with_indices [
      V.rule "range" "amount BETWEEN 0 AND 20" "amount out of range" { mode = "collect", severity = "warning", description = "d" },
      V.rule "status" "status IN ('paid','new')" "bad status" { mode = "warn", description = "d" },
    ],
  }],
}
"#,
        "write a helper-rule pipeline",
    );

    let converted = cli()
        .current_dir(dir.path())
        .args(["convert", "p.ncl", "p.json"])
        .output_or_abort("convert helper rules to JSON");
    assert!(
        converted.status.success(),
        "{}",
        String::from_utf8_lossy(&converted.stderr)
    );
    let document: serde_json::Value = serde_json::from_str(&read_text(
        &dir.path().join("p.json"),
        "read the converted pipeline",
    ))
    .expect("the converted pipeline is JSON");
    let rules = document["pipeline"][0]["validations"]
        .as_array()
        .expect("validations array");
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0]["name"], "range");
    assert_eq!(rules[0]["expression"], "amount BETWEEN 0 AND 20");
    assert_eq!(rules[0]["error_message"], "amount out of range");
    assert_eq!(rules[0]["mode"], "collect");
    assert_eq!(rules[0]["severity"], "warning");
    assert_eq!(rules[0]["order"], 0);
    assert_eq!(rules[1]["name"], "status");
    assert_eq!(rules[1]["mode"], "warn");
    assert_eq!(rules[1]["order"], 1);

    let run = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args([
            "-p",
            "p.json",
            "--overwrite",
            "--validation-csv",
            "findings.csv",
        ])
        .output_or_abort("run the converted helper-rule pipeline");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{log}");
    let findings = read_text(&dir.path().join("findings.csv"), "read the findings");
    assert!(
        findings.contains("n1,N,amount,1,1,30,amount BETWEEN 0 AND 20,amount out of range"),
        "the collect rule flags the out-of-range row: {findings}"
    );
}

#[test]
fn convert_ncl_to_sg_roundtrip() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);
    let sg = dir.path().join("pipeline.sg");

    // ncl → sg
    let out = cli()
        .args([
            "convert",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            sg.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(
        out.status.success(),
        "ncl→sg should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(sg.exists(), ".sg file should be created");

    // sg → ncl (roundtrip)
    let ncl2 = dir.path().join("roundtrip.ncl");
    let out = cli()
        .args([
            "convert",
            sg.utf8_or_abort("convert test path to UTF-8"),
            ncl2.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(
        out.status.success(),
        "sg→ncl should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(ncl2.exists(), "roundtrip .ncl should be created");

    let content = read_text(&ncl2, "read roundtrip Nickel pipeline");
    assert!(
        content.contains("UpperCase"),
        "roundtrip should preserve transformations"
    );
}

#[test]
fn a_json_pipeline_keeps_its_behavioral_fields_through_sg() {
    // `--save-sg` and `convert` promise the artifact is the pipeline that ran. The `.sg` writer
    // materializes defaults and normalizes enum spelling, so this compares the fields that change
    // behavior instead of the whole document.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,g\n1,ada\n");
    let source = dir.path().join("rich.json");
    let _document = dir.path().join("rich.sg");
    let back = dir.path().join("back.json");
    write_text(
        &source,
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": ["in.csv"], "output_file": "out.csv",
                "delimiter": "comma", "has_header": true,
            },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original",
                "transformations": [
                    {
                        "type": "Filter", "column": "id", "description": "keep",
                        "enabled": true, "params": {}, "order": 0,
                        "where_clause": "id > 1",
                    },
                    {
                        "type": "UpperCase", "column": "g", "description": "off",
                        "enabled": false, "params": {}, "order": 1,
                    },
                ],
                "validations": [{
                    "name": "r0", "column": "id", "expression": "id > 0",
                    "error_message": "must be positive", "severity": "warning",
                    "enabled": true, "order": 0, "mode": "warn",
                    "where_clause": "g IS NOT NULL",
                }],
            }],
        })
        .to_string(),
        "write a pipeline with behavioral fields",
    );

    // `temp_dir()` is relative to the repository; the convert runs use the temp directory as
    // their working directory, so name the files relative to it.
    for (input, output) in [("rich.json", "rich.sg"), ("rich.sg", "back.json")] {
        let out = cli()
            .current_dir(dir.path())
            .args(["convert", input, output])
            .output_or_abort("convert the pipeline");
        assert!(
            out.status.success(),
            "convert should succeed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    let parsed: serde_json::Value = must_ok(
        serde_json::from_str(&read_text(&back, "read the round-tripped pipeline")),
        "the round-tripped pipeline should be JSON",
    );
    let node = &parsed["pipeline"][0];
    let filter = &node["transformations"][0];
    assert_eq!(filter["type"], "Filter");
    assert_eq!(filter["where_clause"], "id > 1");
    assert_eq!(filter["column"], "id");
    let disabled = &node["transformations"][1];
    assert_eq!(disabled["type"], "UpperCase");
    assert_eq!(disabled["enabled"], false);
    let rule = &node["validations"][0];
    assert_eq!(rule["mode"], "warn");
    assert_eq!(rule["severity"], "warning");
    assert_eq!(rule["error_message"], "must be positive");
    assert_eq!(rule["where_clause"], "g IS NOT NULL");
    assert_eq!(parsed["io"]["has_header"], true);

    let planned = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "back.json", "--dry-run"])
        .output_or_abort("plan the round-tripped pipeline");
    assert!(
        planned.status.success(),
        "the round-tripped pipeline should load: {}",
        String::from_utf8_lossy(&planned.stderr)
    );
}

#[test]
fn roles_and_join_sources_survive_every_conversion_form() {
    // Node roles drive the role preflight and `join_source` selects the right join input; the
    // behavioral-field round trip covered neither, so a conversion that dropped them could
    // produce a pipeline that no longer plans.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,name\n1,ada\n");
    let pipeline = dir.path().join("join.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [
                { "id": "l", "name": "L", "input_source": "original", "role": "Source",
                  "transformations": [] },
                { "id": "r", "name": "R", "input_source": "original", "role": "Transform",
                  "transformations": [{
                      "type": "UpperCase", "column": "name", "description": "",
                      "enabled": true, "params": {}, "order": 0,
                  }] },
                { "id": "j", "name": "J", "input_source": { "Node": "l" },
                  "join_source": "r", "role": "Transform",
                  "transformations": [{
                      "type": "Join", "column": "*", "description": "", "enabled": true,
                      "params": { "left_on": "[\"id\"]", "right_on": "[\"id\"]" },
                      "order": 0,
                  }] },
            ],
        })
        .to_string(),
        "write a pipeline with roles and a join source",
    );

    for (src, dst) in [
        ("join.json", "join.sg"),
        ("join.sg", "join.ncl"),
        ("join.ncl", "back.json"),
    ] {
        let out = cli()
            .current_dir(dir.path())
            .args(["convert", src, dst])
            .output_or_abort("convert a role/join pipeline");
        assert!(
            out.status.success(),
            "{src} -> {dst}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let back: serde_json::Value = serde_json::from_str(&read_text(
        &dir.path().join("back.json"),
        "read the converted join pipeline",
    ))
    .expect("the converted pipeline is JSON");
    let nodes = back["pipeline"].as_array().expect("pipeline array");
    assert_eq!(nodes[0]["role"], "Source");
    assert_eq!(nodes[1]["role"], "Transform");
    assert_eq!(nodes[2]["role"], "Transform");
    assert_eq!(nodes[2]["join_source"], serde_json::json!({ "Node": "r" }));
    assert_eq!(nodes[2]["input_source"], serde_json::json!({ "Node": "l" }));

    let run = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "back.json", "--overwrite"])
        .output_or_abort("run the converted join pipeline");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the join output"),
        "id,name,name_right\n1,ada,ADA\n"
    );
}

#[test]
fn a_split_branch_survives_every_conversion_form() {
    // `docs/transformations.md`: Seaglass's own writer spells `input_source` in the tagged form
    // (`{"NodeUnmatched": "a"}`) so a node named like a keyword still round-trips; every codec
    // must keep that tag rather than downgrade it to a string.
    let dir = temp_dir();
    let source = dir.path().join("split.json");
    write_text(
        &source,
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [
                { "id": "s", "name": "S", "input_source": "original",
                  "transformations": [{
                      "type": "ConditionalSplit", "column": "*", "description": "",
                      "enabled": true, "params": { "condition": "id > 1" }, "order": 0,
                  }] },
                { "id": "m", "name": "M", "input_source": { "NodeUnmatched": "s" },
                  "transformations": [{
                      "type": "UpperCase", "column": "name", "description": "",
                      "enabled": true, "params": {}, "order": 0,
                  }] },
            ],
        })
        .to_string(),
        "write a pipeline with an unmatched branch",
    );

    for extension in ["ncl", "sg", "pr", "prb"] {
        let converted = format!("split.{extension}");
        let back = format!("back_{extension}.json");
        for target in [&converted, &back] {
            let out = cli()
                .current_dir(dir.path())
                .args([
                    "convert",
                    if target == &converted {
                        "split.json"
                    } else {
                        &converted
                    },
                    target,
                ])
                .output_or_abort("convert a split pipeline");
            assert!(
                out.status.success(),
                "{target}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        let document: serde_json::Value = serde_json::from_str(&read_text(
            &dir.path().join(&back),
            "read the converted split pipeline",
        ))
        .expect("the converted pipeline is JSON");
        assert_eq!(
            document["pipeline"][1]["input_source"],
            serde_json::json!({ "NodeUnmatched": "s" }),
            ".{extension} must keep the tagged branch source"
        );
    }
}

#[test]
fn converting_the_same_pipeline_twice_writes_identical_bytes() {
    // A converted artifact ends up in review diffs and receipts, so the writer must not embed
    // a clock or a random id: two conversions of one source are byte-identical.
    let dir = temp_dir();
    let source = dir.path().join("source.json");
    write_text(
        &source,
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "a", "name": "A", "input_source": "original",
                           "transformations": [{
                               "type": "UpperCase", "column": "name", "description": "",
                               "enabled": true, "params": {}, "order": 0,
                           }] }],
        })
        .to_string(),
        "write a conversion source",
    );

    for extension in ["ncl", "pr", "prb", "sg"] {
        let first = format!("first.{extension}");
        let second = format!("second.{extension}");
        for target in [&first, &second] {
            let out = cli()
                .current_dir(dir.path())
                .args(["convert", "source.json", target])
                .output_or_abort("convert the source twice");
            assert!(
                out.status.success(),
                "{target}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        assert_eq!(
            std::fs::read(dir.path().join(&first)).expect("read the first artifact"),
            std::fs::read(dir.path().join(&second)).expect("read the second artifact"),
            "two conversions to .{extension} must be byte-identical"
        );
    }
}

#[test]
fn a_converted_pipeline_keeps_its_transformation_validate_block() {
    // `TransformationValidation` is a typed field, so a serializer that forgot it would drop
    // a documented block on every JSON -> Nickel conversion.
    let dir = temp_dir();
    let source = dir.path().join("source.json");
    write_text(
        &source,
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "a", "name": "A", "input_source": "original",
                "transformations": [{
                    "type": "Trim", "column": "name", "description": "",
                    "enabled": true, "params": {}, "order": 0,
                    "validate": {
                        "pattern": ".+", "message": "required", "custom": "value != null",
                    },
                }],
            }],
        })
        .to_string(),
        "write a JSON pipeline with a transformation validate block",
    );

    let out = cli()
        .current_dir(dir.path())
        .args(["convert", "source.json", "converted.ncl"])
        .output_or_abort("convert the JSON pipeline to Nickel");
    assert!(
        out.status.success(),
        "convert to .ncl should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let out = cli()
        .current_dir(dir.path())
        .args(["convert", "converted.ncl", "back.json"])
        .output_or_abort("convert the Nickel pipeline back to JSON");
    assert!(
        out.status.success(),
        "convert back to .json should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let back: serde_json::Value = serde_json::from_str(&read_text(
        &dir.path().join("back.json"),
        "read the converted JSON pipeline",
    ))
    .expect("the converted pipeline is JSON");
    assert_eq!(
        back["pipeline"][0]["transformations"][0]["validate"],
        serde_json::json!({ "pattern": ".+", "message": "required", "custom": "value != null" }),
        "the validate block must survive the round trip"
    );
}

#[test]
fn converted_pipelines_execute_like_the_json_source() {
    // The round-trip test above only looked for a transformation name. Converting JSON to
    // .sg and .ncl must keep the custom output column, the Export delimiter, and the rule's
    // where_clause, so all three forms publish the same bytes.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name,amount\nada,10\ngrace,20\n");
    let source = dir.path().join("source.json");
    write_text(
        &source,
        &serde_json::json!({
            "version": "0.1.0",
            // Relative io paths keep the document portable across the three forms.
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "a", "name": "A", "input_source": "original",
                "transformations": [
                    {
                        "type": "UpperCase", "column": "name", "description": "",
                        "enabled": true, "params": {},
                        "output_mode": { "customcolumn": "upper_name" }, "order": 0,
                    },
                    {
                        "type": "Export", "column": "*", "description": "",
                        "enabled": true,
                        "params": {
                            "output_path": "side.csv", "format": "csv",
                            "csv_delimiter": "semicolon",
                        },
                        "order": 1,
                    },
                ],
                "validations": [{
                    "name": "positive", "column": "amount", "expression": "amount > 0",
                    "error_message": "positive", "severity": "warning", "enabled": true,
                    "order": 0, "mode": "warn", "where_clause": "amount < 100",
                }],
            }],
        })
        .to_string(),
        "write a JSON pipeline with an output mode, an export, and a scoped rule",
    );
    for target in [
        "converted.sg",
        "converted.ncl",
        "converted.pr",
        "converted.prb",
    ] {
        // Paths passed to the CLI stay relative: `dir.path()` is already relative to the
        // repository, so an absolute path would resolve against the temp working directory.
        let out = cli()
            .current_dir(dir.path())
            .args(["convert", "source.json", target])
            .output_or_abort("convert the JSON pipeline");
        assert!(
            out.status.success(),
            "convert to {target} should succeed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    let mut published = Vec::new();
    for pipeline in [
        "source.json",
        "converted.sg",
        "converted.ncl",
        "converted.pr",
        "converted.prb",
    ] {
        // `--overwrite` covers the primary sink only, so clear the Export's file too.
        std::fs::remove_file(dir.path().join("side.csv")).ok();
        let out = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["-p", pipeline, "--overwrite"])
            .output_or_abort("run a converted pipeline");
        assert!(
            out.status.success(),
            "{pipeline} should run: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        published.push((
            read_text(&dir.path().join("out.csv"), "read converted output"),
            read_text(&dir.path().join("side.csv"), "read converted export"),
        ));
    }

    assert_eq!(
        published[0], published[1],
        "the .sg form must match the JSON source"
    );
    assert_eq!(
        published[0], published[2],
        "the .ncl form must match the JSON source"
    );
    assert_eq!(
        published[0], published[3],
        "the .pr form must match the JSON source"
    );
    assert_eq!(
        published[0], published[4],
        "the .prb form must match the JSON source"
    );
    assert_eq!(
        published[0].0,
        "name,amount,upper_name\nada,10,ADA\ngrace,20,GRACE\n"
    );
    assert_eq!(
        published[0].1,
        "name;amount;upper_name\nada;10;ADA\ngrace;20;GRACE\n"
    );
}

#[test]
fn converted_pipelines_keep_quotes_backslashes_and_newlines() {
    // The Nickel generator has to escape every string it writes: a SQL literal with doubled
    // quotes, a backslash, and a newline in a description and an error message must survive
    // `.json` -> `.sg`/`.ncl` and produce the same rows and findings.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name,amount\nada,10\nO'Brien,20\n");
    let pipeline = dir.path().join("escaped.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "a", "name": "A", "input_source": "original",
                "transformations": [{
                    "type": "ValueMapExpr", "column": "name",
                    "description": "desc with \"quotes\"\nand a newline",
                    "enabled": true,
                    "params": {
                        "expression": "CASE WHEN name = 'O''Brien' THEN 'found' ELSE 'other' END",
                    },
                    "order": 0,
                }],
                "validations": [{
                    "name": "r", "column": "amount", "expression": "amount > 100",
                    "error_message": "line1 \"quoted\" \\ back\nline2",
                    "severity": "error", "enabled": true, "order": 0, "mode": "collect",
                }],
            }],
        })
        .to_string(),
        "write a JSON pipeline whose strings need escaping",
    );
    for target in ["escaped.sg", "escaped.ncl", "escaped.pr", "escaped.prb"] {
        let out = cli()
            .current_dir(dir.path())
            .args(["convert", "escaped.json", target])
            .output_or_abort("convert a pipeline whose strings need escaping");
        assert!(
            out.status.success(),
            "convert to {target} should succeed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    let mut published = Vec::new();
    for source in [
        "escaped.json",
        "escaped.sg",
        "escaped.ncl",
        "escaped.pr",
        "escaped.prb",
    ] {
        for file in ["out.csv", "findings.csv"] {
            std::fs::remove_file(dir.path().join(file)).ok();
        }
        let out = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args([
                "-p",
                source,
                "--validation-csv",
                "findings.csv",
                "--overwrite",
            ])
            .output_or_abort("run a converted pipeline with escaped strings");
        assert!(
            out.status.success(),
            "{source} should run: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        published.push((
            read_text(&dir.path().join("out.csv"), "read escaped output"),
            read_text(&dir.path().join("findings.csv"), "read escaped findings"),
        ));
    }

    assert_eq!(
        published[0], published[1],
        "the .sg form must match the JSON source"
    );
    assert_eq!(
        published[0], published[2],
        "the .ncl form must match the JSON source"
    );
    assert_eq!(
        published[0], published[3],
        "the .pr form must match the JSON source"
    );
    assert_eq!(
        published[0], published[4],
        "the .prb form must match the JSON source"
    );
    assert_eq!(published[0].0, "name,amount\nother,10\nfound,20\n");
    assert!(
        published[0].1.contains("line1 \"\"quoted\"\" \\ back"),
        "the finding keeps the escaped message: {}",
        published[0].1
    );
}

#[test]
fn convert_to_nickel_refuses_parameters_the_contract_rejects() {
    // A JSON pipeline may use the executor's legacy `Sort` `by`/`descending` form, which the
    // strict Nickel contract does not list; the converted file must not be published only to
    // fail `validate` afterwards.
    let dir = temp_dir();
    write_text(
        &dir.path().join("legacy.json"),
        r#"{
  "version": "0.1.0",
  "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
  "pipeline": [{
    "id": "n1",
    "name": "N",
    "input_source": "original",
    "transformations": [{
      "type": "Sort",
      "column": "s",
      "description": "",
      "enabled": true,
      "params": { "by": "s", "descending": "true" },
      "where_clause": null,
      "validate": null,
      "output_mode": "replace",
      "order": 0
    }]
  }]
}"#,
        "write legacy JSON pipeline",
    );

    let output = cli()
        .current_dir(dir.path())
        .args(["convert", "legacy.json", "converted.ncl"])
        .output_or_abort("convert a legacy JSON pipeline to Nickel");
    assert!(!output.status.success(), "the conversion should be refused");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("converted Nickel pipeline does not load"),
        "{stderr}"
    );
    assert!(
        stderr.contains("Sort.by"),
        "the contract violation should be named: {stderr}"
    );
    assert!(
        !dir.path().join("converted.ncl").exists(),
        "a rejected conversion must not publish the file"
    );

    // The binary format carries the parameters, so the same pipeline still converts to .sg.
    let output = cli()
        .current_dir(dir.path())
        .args(["convert", "legacy.json", "converted.sg"])
        .output_or_abort("convert a legacy JSON pipeline to Seaglass Binary");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(dir.path().join("converted.sg").exists());
}

#[test]
fn validate_rejects_the_legacy_sort_form_the_run_accepts() {
    // The legacy `by`/`descending` Sort shape is a deliberate compatibility form: `validate`
    // reports the registry-contract violation and exits 3, while a plain run warns and sorts.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "s\nb\na\n");
    write_text(
        &dir.path().join("legacy.json"),
        r#"{
  "version": "0.1.0",
  "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
  "pipeline": [{
    "id": "n1", "name": "N", "input_source": "original",
    "transformations": [{
      "type": "Sort", "column": "s", "description": "", "enabled": true,
      "params": { "by": "s", "descending": "true" }, "order": 0
    }]
  }]
}"#,
        "write the legacy Sort pipeline",
    );
    let validated = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "legacy.json"])
        .output_or_abort("validate the legacy Sort pipeline");
    let validated_log = format!(
        "{}{}",
        String::from_utf8_lossy(&validated.stdout),
        String::from_utf8_lossy(&validated.stderr)
    );
    assert_eq!(validated.status.code(), Some(3), "{validated_log}");
    // The record's top-level `column` satisfies Sort's primary parameter, so only the two legacy
    // keys are reported.
    assert!(
        validated_log.contains("Sort.by: unknown parameter"),
        "{validated_log}"
    );
    assert!(
        validated_log.contains("Sort.descending: unknown parameter"),
        "{validated_log}"
    );
    assert!(
        validated_log.contains("parameter contract violation(s) found"),
        "{validated_log}"
    );

    let ran = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "legacy.json", "--overwrite"])
        .output_or_abort("run the legacy Sort pipeline");
    let ran_log = format!(
        "{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(ran.status.code(), Some(0), "{ran_log}");
    assert!(
        ran_log.contains("transformation parameters break their contracts"),
        "{ran_log}"
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the legacy sort output"),
        "s\nb\na\n"
    );
}

#[test]
fn control_characters_in_contract_warnings_cannot_forge_log_lines() {
    // A JSON `params` key can itself contain a newline. The contract warning names that key, so
    // printed raw it forged a warning/log line in both binaries.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [{
                               "type": "Deduplicate", "column": "", "description": "",
                               "enabled": true,
                               "params": { "colums\n2026-01-01T00:00:00Z  INFO seaglass_cli: FORGED": "id" },
                               "where_clause": null, "validate": null,
                               "output_mode": "replace", "order": 0 }],
                           "validations": [] }],
        })
        .to_string(),
        "write a pipeline with a newline in a parameter key",
    );

    let output = cli()
        .current_dir(dir.path())
        .args(["-p", "p.json", "--log-file", "run.log"])
        .output_or_abort("run a pipeline with a newline in a parameter key");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let console = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let log = read_text(&dir.path().join("run.log"), "read the run log");

    let runner = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"))
        .current_dir(dir.path())
        .args(["--pipeline", "p.json", "--report-json", "-", "--overwrite"])
        .output_or_abort("run the runner with a newline in a parameter key");
    assert!(
        runner.status.success(),
        "{}",
        String::from_utf8_lossy(&runner.stderr)
    );
    let runner_log = String::from_utf8_lossy(&runner.stderr).into_owned();

    let validated = cli()
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate a pipeline with a newline in a parameter key");
    assert_eq!(validated.status.code(), Some(3));
    let validated_log = format!(
        "{}{}",
        String::from_utf8_lossy(&validated.stdout),
        String::from_utf8_lossy(&validated.stderr)
    );

    let refused = cli()
        .current_dir(dir.path())
        .args(["-p", "p.json", "--overwrite", "--validate-contracts"])
        .output_or_abort("refuse a pipeline with a newline in a parameter key");
    assert_eq!(refused.status.code(), Some(3));
    let refused_log = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );

    for text in [&console, &log, &runner_log, &validated_log, &refused_log] {
        assert!(
            !text
                .lines()
                .any(|line| line.trim_start().starts_with("2026-01-01T00:00:00Z")),
            "a parameter-name newline starts no line: {text}"
        );
        assert!(
            text.contains("colums\\n2026-01-01"),
            "the parameter name is escaped: {text}"
        );
    }
}

#[test]
fn convert_to_nickel_refuses_an_executor_managed_contract_violation() {
    // The Nickel loader accepts an `Export` without `csv_delimiter`; `validate` then refused the
    // file `convert` had just published.
    let dir = temp_dir();
    write_text(
        &dir.path().join("export.json"),
        r#"{
  "version": "0.1.0",
  "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
  "pipeline": [{
    "id": "n1", "name": "N", "input_source": "original",
    "transformations": [{
      "type": "Export", "column": "*", "description": "", "enabled": true,
      "params": { "output_path": "side.csv", "format": "csv" }, "order": 0
    }]
  }]
}"#,
        "write an export without a delimiter",
    );

    let output = cli()
        .current_dir(dir.path())
        .args(["convert", "export.json", "converted.ncl"])
        .output_or_abort("convert an export without a delimiter");
    assert!(!output.status.success(), "the conversion should be refused");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("converted Nickel pipeline violates its parameter contracts"),
        "{stderr}"
    );
    assert!(stderr.contains("Export.csv_delimiter"), "{stderr}");
    assert!(
        !dir.path().join("converted.ncl").exists(),
        "a rejected conversion must not publish the file"
    );

    // `.sg` carries the parameters and keeps converting, as documented.
    let output = cli()
        .current_dir(dir.path())
        .args(["convert", "export.json", "converted.sg"])
        .output_or_abort("convert an export without a delimiter to .sg");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(dir.path().join("converted.sg").exists());
}

#[test]
fn convert_warns_about_json_keys_the_loader_ignores() {
    // A typo in a top-level key loads an empty pipeline; converting it dropped the key with no
    // sign of why the converted document is empty.
    let dir = temp_dir();
    write_text(
        &dir.path().join("typo.json"),
        r#"{
  "version": "0.1.0",
  "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
  "pipline": [],
  "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                 "transformations": [] }]
}"#,
        "write a JSON pipeline with an ignored key",
    );
    let output = cli()
        .current_dir(dir.path())
        .args(["convert", "typo.json", "converted.json"])
        .output_or_abort("convert a JSON pipeline with an ignored key");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "the conversion itself should succeed: {stderr}"
    );
    assert!(
        stderr.contains("has keys the JSON loader ignores") && stderr.contains("pipline"),
        "{stderr}"
    );
    assert!(dir.path().join("converted.json").exists());
}

#[test]
fn convert_preserves_redacted_import_remediation_for_file_and_stdin_inputs() {
    // An @ in the unresolved import forces diagnostic redaction deterministically.
    let source = r#"let S = import "private@missing-import-must-not-appear.ncl" in
{
  version = "0.1.0",
  io = { input_files = ["in.csv"], output_file = "out.csv" },
  pipeline = [{ id = "n0", name = "N", input_source = "original", transformations = [] }],
}"#;
    let dir = temp_dir();
    write_text(
        &dir.path().join("p.ncl"),
        source,
        "write an unresolved-import pipeline",
    );

    let file = cli()
        .env_remove("SEAGLASS_LIB_PATH")
        .current_dir(dir.path())
        .args(["convert", "p.ncl", "p.json"])
        .output_or_abort("convert an unresolved-import pipeline");
    let file_log = format!(
        "{}{}",
        String::from_utf8_lossy(&file.stdout),
        String::from_utf8_lossy(&file.stderr)
    );
    assert_eq!(file.status.code(), Some(3), "{file_log}");
    assert!(file_log.contains("--lib-path <DIR>"), "{file_log}");
    assert!(file_log.contains("SEAGLASS_LIB_PATH"), "{file_log}");
    assert!(
        !file_log.contains("private@missing-import-must-not-appear.ncl"),
        "{file_log}"
    );

    let mut child = must_ok(
        cli()
            .env_remove("SEAGLASS_LIB_PATH")
            .current_dir(dir.path())
            .args(["convert", "-", "-", "--from", "ncl", "--to", "json"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn(),
        "spawn a stdin conversion with an unresolved import",
    );
    let mut input = must_some(child.stdin.take(), "take conversion input pipe");
    must_ok(
        std::io::Write::write_all(&mut input, source.as_bytes()),
        "write conversion input",
    );
    drop(input);
    let output = must_ok(child.wait_with_output(), "collect the stdin conversion");
    let stdin_log = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(3), "{stdin_log}");
    assert!(stdin_log.contains("--lib-path <DIR>"), "{stdin_log}");
    assert!(stdin_log.contains("SEAGLASS_LIB_PATH"), "{stdin_log}");
    assert!(
        !stdin_log.contains("private@missing-import-must-not-appear.ncl"),
        "{stdin_log}"
    );
}

#[cfg(unix)]
#[test]
fn validate_refuses_an_output_parent_symlink_that_escapes_the_working_directory() {
    let root = temp_dir();
    let outside = temp_dir();
    create_csv(root.path(), "in.csv", "id\n1\n");
    must_ok(
        std::os::unix::fs::symlink(outside.path(), root.path().join("escape")),
        "create an escaping output-directory symlink",
    );
    write_text(
        &root.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "escape/out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a pipeline whose output parent escapes",
    );
    let refused = cli()
        .current_dir(root.path())
        .env_remove("RUST_LOG")
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate an output parent that escapes");
    assert_eq!(refused.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        stderr.contains("output path escapes the allowed output root"),
        "{stderr}"
    );

    // A symlink that stays inside the working directory is accepted, as the sink accepts it.
    must_ok(
        std::fs::create_dir(root.path().join("inner")),
        "create an in-root output directory",
    );
    must_ok(
        std::os::unix::fs::symlink("inner", root.path().join("inside")),
        "create an in-root output-directory symlink",
    );
    write_text(
        &root.path().join("inside.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "inside/out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a pipeline with an in-root symlinked parent",
    );
    let accepted = cli()
        .current_dir(root.path())
        .env_remove("RUST_LOG")
        .args(["validate", "-p", "inside.json"])
        .output_or_abort("validate an in-root output parent");
    assert!(
        accepted.status.success(),
        "{}",
        String::from_utf8_lossy(&accepted.stderr)
    );
}

#[cfg(unix)]
#[test]
fn validate_refuses_an_output_leaf_that_is_a_directory() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    must_ok(
        std::fs::create_dir(dir.path().join("out.csv")),
        "create a directory standing in for the output file",
    );
    must_ok(
        std::fs::create_dir(dir.path().join("target")),
        "create a directory behind a symlinked output leaf",
    );
    must_ok(
        std::os::unix::fs::symlink("target", dir.path().join("link.csv")),
        "create a symlink to a directory as the output leaf",
    );
    for output in ["out.csv", "link.csv"] {
        write_text(
            &dir.path().join(format!("{output}.json")),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": output },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [] }],
            })
            .to_string(),
            "write a pipeline whose output leaf is a directory",
        );
        let refused = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["validate", "-p"])
            .arg(format!("{output}.json"))
            .output_or_abort("validate an output leaf that is a directory");
        assert_eq!(refused.status.code(), Some(3), "{output}");
        let stderr = String::from_utf8_lossy(&refused.stderr);
        assert!(
            stderr.contains("output path is a directory"),
            "{output}: {stderr}"
        );
    }
}

#[test]
fn dry_run_refuses_an_output_leaf_that_is_a_directory() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    must_ok(
        std::fs::create_dir(dir.path().join("out.csv")),
        "create a directory standing in for the output file",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a pipeline whose output leaf is a directory",
    );
    let refused = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.json", "--dry-run"])
        .output_or_abort("dry-run an output leaf that is a directory");
    assert_eq!(refused.status.code(), Some(4));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(stderr.contains("output path is a directory"), "{stderr}");

    // An override that names a file bypasses the bad declared destination, as it does at run.
    let overridden = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.json", "--dry-run", "--output", "ok.csv"])
        .output_or_abort("dry-run with a file output override");
    assert!(
        overridden.status.success(),
        "{}",
        String::from_utf8_lossy(&overridden.stderr)
    );
}

#[cfg(unix)]
#[test]
fn validate_refuses_an_input_file_it_cannot_read() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_dir();
    let input = dir.path().join("in.csv");
    create_csv(dir.path(), "in.csv", "id\n1\n");
    must_ok(
        std::fs::set_permissions(&input, std::fs::Permissions::from_mode(0o000)),
        "remove read permission from the input",
    );
    if std::fs::File::open(&input).is_ok() {
        // Root ignores permission bits; this machine cannot exercise the refusal.
        must_ok(
            std::fs::set_permissions(&input, std::fs::Permissions::from_mode(0o644)),
            "restore input permissions",
        );
        return;
    }
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a minimal pipeline over an unreadable input",
    );
    let refused = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate an unreadable input");
    assert_eq!(refused.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(stderr.contains("Input file is not readable"), "{stderr}");
    assert!(stderr.contains("in.csv"), "the input is named: {stderr}");
    must_ok(
        std::fs::set_permissions(&input, std::fs::Permissions::from_mode(0o644)),
        "restore input permissions",
    );
}

#[test]
fn validate_refuses_an_output_parent_that_is_a_file() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    write_text(
        &dir.path().join("parent"),
        "not a directory\n",
        "write a file as the parent",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "parent/out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a pipeline under a file parent",
    );
    let refused = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate an output parent that is a file");
    assert_eq!(refused.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        stderr.contains("Output parent is not a directory") && stderr.contains("parent/out.csv"),
        "{stderr}"
    );
}

#[test]
fn validate_refuses_an_empty_input_file() {
    let dir = temp_dir();
    write_text(&dir.path().join("in.csv"), "", "write an empty input");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a minimal pipeline over an empty input",
    );
    let refused = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate an empty input");
    assert_eq!(refused.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        stderr.contains("Input file is empty") && stderr.contains("in.csv"),
        "{stderr}"
    );
}

#[test]
fn validate_refuses_a_whole_file_input_over_the_read_limit() {
    let dir = temp_dir();
    let input = dir.path().join("in.json");
    let file = must_ok(
        std::fs::File::create(&input),
        "create a sparse whole-file input",
    );
    must_ok(
        file.set_len(
            seaglass_runtime::executor_compat::DEFAULT_WHOLE_FILE_READ_LIMIT_BYTES
                .saturating_add(1),
        ),
        "extend the sparse input past the whole-file limit",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.json"], "input_format": "json",
                    "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a pipeline reading a whole-file input",
    );
    let refused = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate an oversized JSON input");
    assert_eq!(refused.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        stderr.contains("Whole-file read limit exceeded") && stderr.contains("in.json"),
        "{stderr}"
    );
}

#[test]
fn validate_refuses_binary_bytes_declared_as_csv() {
    let dir = temp_dir();
    must_ok(
        std::fs::write(dir.path().join("in.csv"), b"PAR1\0\0\0\0"),
        "write a Parquet-signature input named CSV",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a CSV pipeline over binary input",
    );
    let refused = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate binary input declared as CSV");
    assert_eq!(refused.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        stderr.contains("is a Parquet file") && stderr.contains("input_format = \"parquet\""),
        "{stderr}"
    );
}

#[test]
fn validate_refuses_a_parquet_input_without_a_header() {
    let dir = temp_dir();
    must_ok(
        std::fs::write(dir.path().join("in.parquet"), b"not parquet"),
        "write a text file named Parquet",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.parquet"], "input_format": "parquet",
                    "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a Parquet pipeline over text",
    );
    let refused = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate text declared as Parquet");
    assert_eq!(refused.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(stderr.contains("Parquet file must contain"), "{stderr}");
}

#[test]
fn validate_refuses_spoofed_excel_inputs() {
    let dir = temp_dir();
    for (name, contents, expected) in [
        (
            "in.xlsx",
            b"not a workbook".as_slice(),
            "is not a ZIP workbook",
        ),
        (
            "in.xls",
            b"not a workbook".as_slice(),
            "lacks the BIFF compound-file signature",
        ),
        (
            "in.xlsm",
            b"PK\x03\x04".as_slice(),
            "only native .xlsx and bounded BIFF .xls",
        ),
    ] {
        must_ok(
            std::fs::write(dir.path().join(name), contents),
            "write a spoofed Excel input",
        );
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": [name], "input_format": "excel",
                        "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [] }],
            })
            .to_string(),
            "write an Excel pipeline over spoofed input",
        );
        let refused = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate a spoofed Excel input");
        assert_eq!(refused.status.code(), Some(3), "{name}");
        let stderr = String::from_utf8_lossy(&refused.stderr);
        assert!(stderr.contains(expected), "{name}: {stderr}");
    }
}

#[test]
fn validate_refuses_csv_text_declared_as_json_or_xml() {
    let dir = temp_dir();
    for (name, format, expected) in [
        (
            "in.json",
            "json",
            "JSON input 'in.json' must start with a JSON array or object",
        ),
        ("in.xml", "xml", "XML input 'in.xml' must start with '<'"),
    ] {
        must_ok(
            std::fs::write(dir.path().join(name), b"id\n1\n"),
            "write CSV text under a structured-data name",
        );
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": [name], "input_format": format,
                        "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [] }],
            })
            .to_string(),
            "write a structured-data pipeline over CSV text",
        );
        let refused = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate CSV text as structured data");
        assert_eq!(refused.status.code(), Some(3), "{name}");
        let stderr = String::from_utf8_lossy(&refused.stderr);
        assert!(stderr.contains(expected), "{name}: {stderr}");
    }
}

#[test]
fn validate_refuses_an_impossible_input_excel_sheet_name() {
    let dir = temp_dir();
    must_ok(
        std::fs::copy(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../examples/file_example_XLSX_50.xlsx"
            ),
            dir.path().join("in.xlsx"),
        ),
        "copy the XLSX fixture",
    );
    for (sheet, accepted) in [("a/b", false), ("NoSuch", true)] {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.xlsx"], "input_format": "excel",
                        "excel_sheet_name": sheet, "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [] }],
            })
            .to_string(),
            "write an Excel pipeline with a sheet name",
        );
        let output = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate an input Excel sheet name");
        if accepted {
            assert!(
                output.status.success(),
                "a missing but syntactically valid sheet stays execution-time: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        } else {
            assert_eq!(output.status.code(), Some(3), "{sheet}");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(
                stderr.contains("Invalid Excel sheet name") && stderr.contains('/'),
                "{sheet}: {stderr}"
            );
        }
    }
}

#[test]
fn validate_refuses_a_bom_only_csv_input() {
    let dir = temp_dir();
    must_ok(
        std::fs::write(dir.path().join("in.csv"), b"\xef\xbb\xbf"),
        "write a CSV containing only a UTF-8 BOM",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a pipeline over a BOM-only input",
    );
    let refused = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate a BOM-only CSV");
    assert_eq!(refused.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        stderr.contains("Input file is empty") && stderr.contains("in.csv"),
        "{stderr}"
    );
}

#[test]
fn validate_checks_excel_output_extensions_against_the_requested_format() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    for (format, output, accepted) in [
        ("excel", "data.xlsm", false),
        ("excel", "data", false),
        ("excel", "data.xlsx", true),
        ("excel", "data.xls", true),
        ("xlsx", "data.xls", true),
        ("xls", "data.xlsx", true),
        ("xls", "data.xls", true),
    ] {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": output,
                        "output_format": format },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [] }],
            })
            .to_string(),
            "write a pipeline with an Excel output format",
        );
        let result = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate an Excel output extension");
        if accepted {
            assert!(
                result.status.success(),
                "{format}/{output}: {}",
                String::from_utf8_lossy(&result.stderr)
            );
        } else {
            assert_eq!(result.status.code(), Some(3), "{format}/{output}");
            let stderr = String::from_utf8_lossy(&result.stderr);
            assert!(
                stderr.contains("sink requires a .xls"),
                "{format}/{output}: {stderr}"
            );
        }
    }
}

#[test]
fn csv_quoted_header_quotes_survive_a_copy() {
    let dir = temp_dir();
    must_ok(
        std::fs::write(dir.path().join("in.csv"), b"\"a\"\"b\"\n1\n"),
        "write a CSV whose quoted header contains a quote",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a pipeline copying a quoted header",
    );
    let output = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("copy a CSV with a quoted header");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let written = must_ok(
        std::fs::read(dir.path().join("out.csv")),
        "read the copied CSV",
    );
    assert_eq!(written, b"\"a\"\"b\"\n1\n");

    // The streaming source builds its schema from the header prefix too.
    write_text(
        &dir.path().join("stream.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "stream.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a streaming copy pipeline",
    );
    let streamed = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "stream.json", "--enable-streaming"])
        .output_or_abort("stream a CSV with a quoted header");
    assert!(
        streamed.status.success(),
        "{}",
        String::from_utf8_lossy(&streamed.stderr)
    );
    let streamed_bytes = must_ok(
        std::fs::read(dir.path().join("stream.csv")),
        "read the streamed CSV",
    );
    assert_eq!(streamed_bytes, b"\"a\"\"b\"\n1\n");
}

#[test]
fn csv_duplicate_quoted_headers_are_decoded_and_deduplicated() {
    let dir = temp_dir();
    must_ok(
        std::fs::write(dir.path().join("in.csv"), b"\"a\"\"b\",\"a\"\"b\"\n1,2\n"),
        "write a CSV with duplicate quoted headers",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a duplicate-header copy pipeline",
    );
    let output = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("copy duplicate quoted headers");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let written = must_ok(
        std::fs::read(dir.path().join("out.csv")),
        "read the duplicate-header copy",
    );
    assert_eq!(written, b"\"a\"\"b\",\"a\"\"b_duplicated_0\"\n1,2\n");

    write_text(
        &dir.path().join("stream.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "stream.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a streaming duplicate-header pipeline",
    );
    let streamed = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "stream.json", "--enable-streaming"])
        .output_or_abort("stream duplicate quoted headers");
    assert!(
        streamed.status.success(),
        "{}",
        String::from_utf8_lossy(&streamed.stderr)
    );
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&streamed.stdout),
        String::from_utf8_lossy(&streamed.stderr)
    );
    assert!(
        log.contains("repeats the column name 'a\"b'")
            && log.contains("loads as 'a\"b_duplicated_0'"),
        "{log}"
    );
}

#[test]
fn csv_whitespace_variant_headers_are_reported() {
    let dir = temp_dir();
    must_ok(
        std::fs::write(dir.path().join("in.csv"), b"id, id \n1,2\n"),
        "write a CSV with whitespace-variant headers",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a whitespace-header copy pipeline",
    );
    let output = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("copy whitespace-variant headers");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        log.contains("column names 'id' and ' id '")
            && log.contains("differ only by surrounding whitespace"),
        "{log}"
    );
}

#[test]
fn csv_header_already_named_like_a_polars_rename_is_not_a_duplicate() {
    let dir = temp_dir();
    must_ok(
        std::fs::write(dir.path().join("in.csv"), b"id,id_duplicated_0\n1,2\n"),
        "write a CSV whose second header looks renamed",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a copy pipeline for a renamed-looking header",
    );
    let output = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("copy a renamed-looking header");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!log.contains("repeats the column name"), "{log}");
    assert_eq!(
        must_ok(
            std::fs::read(dir.path().join("out.csv")),
            "read the renamed-looking header copy",
        ),
        b"id,id_duplicated_0\n1,2\n"
    );
}

#[test]
fn validate_refuses_an_empty_csv_header_name() {
    let dir = temp_dir();
    must_ok(
        std::fs::write(dir.path().join("in.csv"), b",b\n1,2\n"),
        "write a CSV with an empty header cell",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a pipeline over an empty header",
    );
    let refused = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate an empty CSV header");
    assert_eq!(refused.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        stderr.contains("has an empty column name") && stderr.contains("in.csv"),
        "{stderr}"
    );
}

#[test]
fn paths_with_newlines_cannot_forge_success_lines() {
    // Success messages printed destination paths raw, so a newline in `-o`, a report, or
    // `--save-sg` split the line into an operator-looking one.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a minimal pipeline",
    );
    let output_name = "o\nFORGED.csv";
    let report_name = "r\nFORGED.kv";
    let sg_name = "s\nFORGED.sg";
    let output = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args([
            "-p",
            "p.json",
            "--overwrite",
            "-o",
            output_name,
            "--validation-report",
            report_name,
        ])
        .output_or_abort("run with newlines in destination paths");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let console = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !console
            .lines()
            .any(|line| line.trim_start().starts_with("FORGED")),
        "a destination-path newline starts no line: {console}"
    );
    for escaped in ["o\\nFORGED.csv", "r\\nFORGED.kv"] {
        assert!(console.contains(escaped), "the path is escaped: {console}");
    }
    for name in [output_name, report_name] {
        assert!(dir.path().join(name).exists(), "{name} should be written");
    }

    // `--save-sg` goes through the owner publication rule, which refuses an unsafe leaf
    // name; the refusal must not print the raw newline either.
    let refused = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.json", "--overwrite", "--save-sg", sg_name])
        .output_or_abort("save a pipeline to a newline-bearing .sg path");
    let refused_log = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert!(!refused.status.success(), "{refused_log}");
    assert!(
        !refused_log
            .lines()
            .any(|line| line.trim_start().starts_with("FORGED")),
        "{refused_log}"
    );
    assert!(
        refused_log.contains("s\\nFORGED.sg"),
        "the refused path is escaped: {refused_log}"
    );
}

#[test]
fn a_log_file_path_with_a_newline_cannot_forge_a_log_line() {
    // The "Logging to file" line printed the flag value raw, so a filename containing a
    // newline split it into an operator-looking line in the console and the log.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a minimal pipeline",
    );
    let log_name = "x\nFORGED.log";
    let output = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.json", "--overwrite", "--log-file", log_name])
        .output_or_abort("run with a newline in the log-file path");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let console = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let log = read_text(&dir.path().join(log_name), "read the log file");

    for text in [&console, &log] {
        assert!(
            !text
                .lines()
                .any(|line| line.trim_start().starts_with("FORGED")),
            "a log-file path newline starts no line: {text}"
        );
        assert!(
            text.contains("Logging to file: x\\nFORGED.log"),
            "the path is escaped: {text}"
        );
    }
}

#[test]
fn a_missing_input_names_the_working_directory() {
    // `-p sub/p.ncl` resolves `in.csv` from the cwd, not from the pipeline's directory; the
    // bare "Input file not found" gave no hint why the file beside the pipeline did not load.
    let dir = temp_dir();
    must_ok(
        std::fs::create_dir_all(dir.path().join("sub")),
        "create the pipeline directory",
    );
    create_csv(dir.path(), "sub/in.csv", "id\n1\n");
    write_text(
        &dir.path().join("sub/p.ncl"),
        r#"{
  version = "0.1.0",
  io = { input_files = ["in.csv"], output_file = "out.csv" },
  pipeline = [],
}
"#,
        "write a pipeline that declares a cwd-relative input",
    );
    let output = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "sub/p.ncl", "--overwrite"])
        .output_or_abort("run a pipeline whose declared input is beside it");
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Relative paths resolve from the current working directory"),
        "{stderr}"
    );
    assert!(
        stderr.contains("Input file not found"),
        "the missing input is named: {stderr}"
    );
}

#[test]
fn convert_labels_the_stdio_side_in_its_summary() {
    // `-` was labelled `stdin/stdout` on both sides, so `convert - out.ncl` looked like it wrote
    // stdout too.
    let dir = temp_dir();
    write_text(
        &dir.path().join("p.json"),
        r#"{"version":"0.1.0","io":{"input_files":["in.csv"],"output_file":"out.csv"},"pipeline":[]}"#,
        "write a minimal pipeline",
    );

    let mut child = must_ok(
        cli()
            .current_dir(dir.path())
            .args(["convert", "-", "from-stdin.ncl", "--from", "json"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn(),
        "spawn a stdin conversion",
    );
    let mut input = must_some(child.stdin.take(), "take conversion input pipe");
    must_ok(
        std::io::Write::write_all(
            &mut input,
            br#"{"version":"0.1.0","io":{"input_files":["in.csv"],"output_file":"out.csv"},"pipeline":[]}"#,
        ),
        "write conversion input",
    );
    drop(input);
    let output = must_ok(child.wait_with_output(), "collect the stdin conversion");
    let summary = String::from_utf8_lossy(&output.stdout).into_owned();
    assert_eq!(output.status.code(), Some(0), "{summary}");
    assert!(
        summary.contains("Converted stdin (JSON) → from-stdin.ncl"),
        "{summary}"
    );
    assert!(!summary.contains("stdin/stdout"), "{summary}");

    let to_stdout = cli()
        .current_dir(dir.path())
        .args(["convert", "p.json", "-", "--to", "json"])
        .output_or_abort("convert a pipeline to stdout");
    assert!(to_stdout.status.success());
    let stderr = String::from_utf8_lossy(&to_stdout.stderr).into_owned();
    assert!(
        stderr.contains("Converted p.json → stdout (JSON)"),
        "{stderr}"
    );
    assert!(!stderr.contains("stdin/stdout"), "{stderr}");
}

#[test]
fn convert_warns_about_ignored_json_keys_on_stdin() {
    let dir = temp_dir();
    let mut child = must_ok(
        cli()
            .current_dir(dir.path())
            .args(["convert", "-", "-", "--from", "json", "--to", "json"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn(),
        "spawn a stdin JSON conversion",
    );
    let mut input = must_some(child.stdin.take(), "take conversion input pipe");
    must_ok(
        std::io::Write::write_all(
            &mut input,
            br#"{"version":"0.1.0","extra":1,"io":{"input_files":["in.csv"],"output_file":"out.csv"},"pipeline":[{"id":"n0","name":"N","input_source":"original","transformations":[]}]}"#,
        ),
        "write conversion input",
    );
    drop(input);
    let output = must_ok(child.wait_with_output(), "collect the stdin conversion");
    assert_eq!(output.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("pipeline file '<stdin>' has keys the JSON loader ignores")
            && stderr.contains("extra"),
        "{stderr}"
    );
    assert!(
        !String::from_utf8_lossy(&output.stdout).contains("extra"),
        "the ignored key is not carried into the output"
    );
}

#[test]
fn convert_to_stdout_publishes_nothing_it_would_refuse() {
    // The Nickel-output contract check runs before the bytes are printed, so a pipe consumer
    // never receives a pipeline `validate` would reject.
    let dir = temp_dir();
    std::fs::write(dir.path().join("in.csv"), "id\n1\n").expect("write input");
    let source = r#"{
  version = "0.1.0",
  io = { input_files = ["in.csv"], output_file = "out.csv" },
  pipeline = [{
    id = "n0", name = "N", input_source = "original",
    transformations = [{ type = "Export", column = "*", description = "", enabled = true, index = 0,
      params = { output_path = "side.csv", format = "csv" } }],
  }],
}"#;

    let run = |to: &str| {
        let mut child = must_ok(
            cli()
                .current_dir(dir.path())
                .args(["convert", "-", "-", "--from", "ncl", "--to", to])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn(),
            "spawn a stdio conversion",
        );
        let mut input = must_some(child.stdin.take(), "take conversion input pipe");
        must_ok(
            std::io::Write::write_all(&mut input, source.as_bytes()),
            "write conversion input",
        );
        drop(input);
        let output = must_ok(child.wait_with_output(), "collect the stdio conversion");
        (
            output.status.code(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    };

    let (code, stdout, stderr) = run("ncl");
    assert_eq!(code, Some(3), "{stderr}");
    assert_eq!(stdout, "", "nothing may be published: {stdout}");
    assert!(
        stderr.contains("converted Nickel pipeline violates its parameter contracts"),
        "{stderr}"
    );
    assert!(stderr.contains("Export.csv_delimiter"), "{stderr}");

    let (code, stdout, stderr) = run("json");
    assert_eq!(code, Some(0), "{stderr}");
    serde_json::from_str::<serde_json::Value>(&stdout)
        .expect("the JSON target keeps legacy shapes and publishes valid JSON");
}

#[test]
fn convert_to_nickel_writes_named_delimiters_that_load() {
    // JSON accepts `semicolon`/`tab`/... for `io.delimiter`; Nickel's field is one character.
    // The converted document was published only to fail its own load check.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name;amount\nada;5\n");
    for (name, separator) in [("semicolon", ';'), ("comma", ','), ("pipe", '|')] {
        let pipeline = serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv",
                    "output_format": "csv", "delimiter": name },
            "pipeline": [],
        })
        .to_string();
        write_text(
            &dir.path().join("named.json"),
            &pipeline,
            "write a pipeline with a delimiter name",
        );
        std::fs::remove_file(dir.path().join("named.ncl")).ok();
        let converted = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["convert", "named.json", "named.ncl"])
            .output_or_abort("convert a pipeline with a delimiter name");
        assert!(
            converted.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&converted.stderr)
        );

        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "named.ncl"])
            .output_or_abort("validate the converted Nickel pipeline");
        assert!(
            validated.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&validated.stderr)
        );

        // The converted document still reads and writes with that delimiter.
        let rows = format!("name{separator}amount\nada{separator}5\n");
        create_csv(dir.path(), "in.csv", &rows);
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "named.ncl", "--overwrite"])
            .output_or_abort("run the converted Nickel pipeline");
        assert!(
            ran.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&ran.stderr)
        );
        assert_eq!(
            read_text(&dir.path().join("out.csv"), "read the converted output"),
            format!("name{separator}amount\nada{separator}5\n"),
            "{name}"
        );
    }
}

#[test]
fn convert_extensionless_format_names_honor_explicit_formats() {
    let dir = temp_dir();
    write_text(
        &dir.path().join("json"),
        r#"{ pipeline = [{ id = "authored", name = "Extensionless pipeline" }] }"#,
        "write extensionless Nickel input",
    );

    let output = cli()
        .current_dir(dir.path())
        .args(["convert", "json", "ncl", "--from", "ncl", "--to", "json"])
        .output_or_abort("convert extensionless paths with explicit formats");
    assert!(
        output.status.success(),
        "conversion failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let content = read_text(&dir.path().join("ncl"), "read extensionless JSON output");
    let pipeline: serde_json::Value =
        serde_json::from_str(&content).expect("explicit --to json must produce JSON");
    assert_eq!(pipeline["pipeline"][0]["id"], "authored");
    assert_eq!(pipeline["pipeline"][0]["name"], "Extensionless pipeline");
}

#[test]
fn convert_nickel_imports_resolve_against_source_not_working_directory() {
    let dir = temp_dir();
    must_ok(
        std::fs::create_dir_all(dir.path().join("pipelines/nested")),
        "create imported pipeline directories",
    );
    write_text(
        &dir.path().join("pipelines/main.ncl"),
        r#"let Shared = import "shared.ncl" in {
            version = "0.1.0",
            io = { input_files = ["data.csv"], output_file = "result.csv" },
            pipeline = [Shared.node],
        }"#,
        "write importing pipeline",
    );
    write_text(
        &dir.path().join("pipelines/shared.ncl"),
        r#"{ node = { id = "n1", name = import "nested/name.ncl" } }"#,
        "write sibling module",
    );
    write_text(
        &dir.path().join("pipelines/nested/name.ncl"),
        r#""Sibling node""#,
        "write nested module",
    );
    write_text(
        &dir.path().join("shared.ncl"),
        r#"{ node = { id = "n1", name = "Wrong cwd node" } }"#,
        "write conflicting cwd module",
    );

    let output = cli()
        .current_dir(dir.path())
        .args(["convert", "pipelines/main.ncl", "result.json"])
        .output_or_abort("convert Nickel pipeline with sibling and nested imports");
    assert!(
        output.status.success(),
        "conversion failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let content = read_text(
        &dir.path().join("result.json"),
        "read imported pipeline JSON",
    );
    let pipeline: serde_json::Value =
        serde_json::from_str(&content).expect("converted pipeline is JSON");
    assert_eq!(pipeline["pipeline"][0]["name"], "Sibling node");
    assert_eq!(
        pipeline["io"]["input_files"],
        serde_json::json!(["data.csv"])
    );
    assert_eq!(pipeline["io"]["output_file"], "result.csv");
}

#[test]
fn convert_resolves_nickel_imports_through_lib_path() {
    // Sibling imports resolve next to the pipeline; `--lib-path` covers helpers kept
    // elsewhere, which conversion must read just like a run does.
    let dir = temp_dir();
    must_ok(
        std::fs::create_dir_all(dir.path().join("lib")),
        "create helper directory",
    );
    write_text(
        &dir.path().join("lib/helpers.ncl"),
        r#"{ suffix = "_x" }"#,
        "write lib helper",
    );
    write_text(
        &dir.path().join("main.ncl"),
        r#"let Helpers = import "helpers.ncl" in {
            version = "0.1.0",
            io = { input_files = ["data.csv"], output_file = "result.csv" },
            pipeline = [{ id = "n1", name = "N" ++ Helpers.suffix }],
        }"#,
        "write pipeline importing a lib helper",
    );

    let without = cli()
        .current_dir(dir.path())
        .args(["convert", "main.ncl", "without.json"])
        .output_or_abort("convert without --lib-path");
    assert_eq!(without.status.code(), Some(3), "{without:?}");

    let with = cli()
        .current_dir(dir.path())
        .args(["convert", "main.ncl", "with.json", "--lib-path", "lib"])
        .output_or_abort("convert with --lib-path");
    assert!(
        with.status.success(),
        "conversion failed: {}",
        String::from_utf8_lossy(&with.stderr)
    );
    let content = read_text(&dir.path().join("with.json"), "read lib-path pipeline JSON");
    let pipeline: serde_json::Value =
        serde_json::from_str(&content).expect("converted pipeline is JSON");
    assert_eq!(pipeline["pipeline"][0]["name"], "N_x");
}

fn assert_nickel_name_roundtrip(name: &str) {
    let dir = temp_dir();
    let input = serde_json::json!({ "pipeline": [{ "id": "n1", "name": name }] });
    write_text(
        &dir.path().join("input.json"),
        &input.to_string(),
        "write literal string pipeline",
    );
    for (source, destination) in [
        ("input.json", "export.ncl"),
        ("export.ncl", "roundtrip.json"),
    ] {
        let output = cli()
            .current_dir(dir.path())
            .args(["convert", source, destination])
            .output_or_abort("roundtrip a literal string through Nickel");
        assert!(
            output.status.success(),
            "{source} conversion failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let content = read_text(&dir.path().join("roundtrip.json"), "read literal roundtrip");
    let result: serde_json::Value =
        must_ok(serde_json::from_str(&content), "parse literal roundtrip");
    assert_eq!(result["pipeline"][0]["name"], name);
}

#[test]
fn convert_nickel_preserves_literal_interpolation() {
    assert_nickel_name_roundtrip(
        r#"Literal %{std.to_string (40 + 2)}; \%{std.to_string (1 + 1)}; "東京""#,
    );
}

#[test]
fn convert_nickel_preserves_string_line_controls() {
    assert_nickel_name_roundtrip("line\rreturn\r\nnew\nline\ttab\u{0000}\u{001b} \"quoted\" \\");
}

#[cfg(unix)]
#[test]
fn convert_nickel_does_not_follow_preexisting_stdlib_symlinks() {
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_dir();
    let host_temp = dir.path().join("host-temp");
    must_ok(
        std::fs::create_dir(&host_temp),
        "create isolated host temp root",
    );
    let protected = dir.path().join("keep.txt");
    let original = "caller-owned content must remain unchanged";
    write_text(&protected, original, "write protected caller-owned file");
    let mut child = must_ok(
        cli()
            .current_dir(dir.path())
            .env("TMPDIR", &host_temp)
            .args(["convert", "-", "converted.json", "--from", "ncl"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn(),
        "spawn conversion before stdlib extraction",
    );
    let preexisting = host_temp.join(format!("seaglass-config-nickel-stdlib-{}", child.id()));
    must_ok(
        std::fs::create_dir(&preexisting),
        "create predictable stdlib directory",
    );
    must_ok(
        std::os::unix::fs::symlink(&protected, preexisting.join("common.ncl")),
        "point predictable stdlib file at caller-owned content",
    );
    let mut input = must_some(child.stdin.take(), "take conversion input pipe");
    must_ok(
        input.write_all(
            br#"let P = import "patterns.ncl" in
                P.pipeline "0.1.0" "Private stdlib" [P.node "n1" "Private stdlib" []]"#,
        ),
        "release conversion after preparing the symlink",
    );
    drop(input);
    let output = must_ok(
        child.wait_with_output(),
        "collect isolated stdlib conversion",
    );
    assert!(
        output.status.success(),
        "conversion failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        read_text(&protected, "read protected caller-owned file") == original,
        "stdlib extraction overwrote caller-owned content through a symlink"
    );
    let content = read_text(&dir.path().join("converted.json"), "read stdlib conversion");
    let pipeline: serde_json::Value =
        must_ok(serde_json::from_str(&content), "parse stdlib conversion");
    assert_eq!(pipeline["pipeline"][0]["name"], "Private stdlib");
    for entry in must_ok(std::fs::read_dir(&host_temp), "list stdlib directories") {
        let entry = must_ok(entry, "read stdlib directory entry");
        if entry.path() != preexisting {
            let metadata = must_ok(entry.metadata(), "read stdlib directory permissions");
            assert_eq!(
                metadata.permissions().mode() & 0o077,
                0,
                "stdlib directory must not grant group or other users access"
            );
        }
    }
}

#[cfg(unix)]
fn replace_fifo_source_before_eof(
    source: std::path::PathBuf,
    cancellation: std::sync::mpsc::Receiver<()>,
) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::mpsc::RecvTimeoutError;
    use std::time::Duration;

    // Cancellation keeps an early CLI failure from stranding the FIFO producer.
    let fd = loop {
        match rustix::fs::openat(
            rustix::fs::CWD,
            &source,
            rustix::fs::OFlags::WRONLY | rustix::fs::OFlags::NONBLOCK,
            rustix::fs::Mode::empty(),
        ) {
            Ok(fd) => break fd,
            Err(rustix::io::Errno::NXIO) => {
                match cancellation.recv_timeout(Duration::from_millis(10)) {
                    Err(RecvTimeoutError::Timeout) => {}
                    _ => {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::Interrupted,
                            "conversion exited before opening the FIFO",
                        ));
                    }
                }
            }
            Err(error) => return Err(error.into()),
        }
    };
    let mut writer = std::fs::File::from(fd);
    writer.write_all(
        br#"let Shared = import "shared.ncl" in {
            pipeline = [{ id = "admitted", name = Shared.name }],
        }"#,
    )?;
    std::fs::remove_file(&source)?;
    std::fs::write(
        &source,
        r#"{ pipeline = [{ id = "replacement", name = "Replacement node" }] }"#,
    )?;
    // The admitted read cannot observe EOF until the replacement is complete.
    drop(writer);
    Ok(())
}

#[cfg(unix)]
#[test]
fn convert_nickel_uses_admitted_fifo_source_after_path_replacement() {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    let dir = temp_dir();
    let pipelines = dir.path().join("pipelines");
    must_ok(
        std::fs::create_dir(&pipelines),
        "create FIFO source directory",
    );
    write_text(
        &pipelines.join("shared.ncl"),
        r#"{ name = "Original sibling node" }"#,
        "write source-relative module",
    );
    write_text(
        &dir.path().join("shared.ncl"),
        r#"{ name = "Wrong cwd node" }"#,
        "write conflicting cwd module",
    );
    let source = pipelines.join("input.ncl");
    must_ok(
        rustix::fs::mkfifoat(
            rustix::fs::CWD,
            &source,
            rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
        ),
        "create Nickel input FIFO",
    );
    let mut child = must_ok(
        cli()
            .current_dir(dir.path())
            .args(["convert", "pipelines/input.ncl", "result.json"])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn(),
        "spawn FIFO conversion",
    );
    let (cancel_producer, cancellation) = mpsc::channel::<()>();
    let producer = std::thread::spawn(move || replace_fifo_source_before_eof(source, cancellation));

    let deadline = Instant::now() + Duration::from_secs(60);
    let finished = loop {
        if must_ok(child.try_wait(), "poll FIFO conversion").is_some() {
            break true;
        }
        if Instant::now() >= deadline {
            must_ok(child.kill(), "stop stalled FIFO conversion");
            break false;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    drop(cancel_producer);
    let output = must_ok(child.wait_with_output(), "collect FIFO conversion output");
    let produced = producer.join().expect("FIFO producer must not panic");
    assert!(finished, "FIFO conversion exceeded its deadline");
    assert!(
        output.status.success(),
        "FIFO conversion failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    must_ok(produced, "publish replacement before FIFO EOF");
    let content = read_text(&dir.path().join("result.json"), "read FIFO conversion JSON");
    let pipeline: serde_json::Value =
        must_ok(serde_json::from_str(&content), "parse FIFO conversion JSON");
    assert_eq!(pipeline["pipeline"][0]["id"], "admitted");
    assert_eq!(pipeline["pipeline"][0]["name"], "Original sibling node");
}

#[test]
fn convert_nickel_file_and_stdin_use_cli_library_paths_before_environment() {
    let dir = temp_dir();
    for library in ["first", "second", "environment"] {
        must_ok(
            std::fs::create_dir(dir.path().join(library)),
            "create Nickel library directory",
        );
    }
    for (library, name) in [
        ("first", "First CLI node"),
        ("second", "Second CLI node"),
        ("environment", "Environment node"),
    ] {
        write_text(
            &dir.path().join(library).join("shared.ncl"),
            &format!(r#"{{ id = "shared", name = "{name}" }}"#),
            "write competing library module",
        );
    }
    write_text(
        &dir.path().join("second/other.ncl"),
        r#"{ id = "other", name = "Second directory node" }"#,
        "write module available only in second CLI directory",
    );
    write_text(
        &dir.path().join("environment/ambient.ncl"),
        r#"{ id = "ambient", name = "Environment fallback node" }"#,
        "write module available only in environment directory",
    );
    let source = dir.path().join("pipeline.ncl");
    write_text(
        &source,
        r#"{ pipeline = [import "shared.ncl", import "other.ncl", import "ambient.ncl"] }"#,
        "write library-importing pipeline",
    );

    for input in ["pipeline.ncl", "-"] {
        let destination = if input == "-" {
            "stdin.json"
        } else {
            "file.json"
        };
        let mut command = cli();
        command
            .current_dir(dir.path())
            .env("SEAGLASS_LIB_PATH", dir.path().join("environment"))
            .args([
                "convert",
                input,
                destination,
                "--from",
                "ncl",
                "--lib-path",
                "first",
                "--lib-path",
                "second",
            ]);
        if input == "-" {
            command.stdin(std::process::Stdio::from(must_ok(
                std::fs::File::open(&source),
                "open library-importing stdin pipeline",
            )));
        }
        let output = command.output_or_abort("convert with ordered CLI libraries");
        assert!(
            output.status.success(),
            "{input} conversion failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let content = read_text(&dir.path().join(destination), "read CLI library conversion");
        let pipeline: serde_json::Value = must_ok(
            serde_json::from_str(&content),
            "parse CLI library conversion",
        );
        assert_eq!(pipeline["pipeline"][0]["name"], "First CLI node", "{input}");
        assert_eq!(
            pipeline["pipeline"][1]["name"], "Second directory node",
            "{input}"
        );
        assert_eq!(
            pipeline["pipeline"][2]["name"], "Environment fallback node",
            "{input}"
        );
    }
}

#[test]
fn convert_nickel_file_and_stdin_use_ordered_environment_library_paths() {
    let dir = temp_dir();
    for (library, name) in [
        ("first", "First environment node"),
        ("second", "Second environment node"),
    ] {
        must_ok(
            std::fs::create_dir(dir.path().join(library)),
            "create environment library directory",
        );
        write_text(
            &dir.path().join(library).join("shared.ncl"),
            &format!(r#"{{ id = "shared", name = "{name}" }}"#),
            "write competing environment module",
        );
    }
    write_text(
        &dir.path().join("second/other.ncl"),
        r#"{ id = "other", name = "Environment fallback node" }"#,
        "write module available only in second environment directory",
    );
    let source = dir.path().join("pipeline.ncl");
    write_text(
        &source,
        r#"{ pipeline = [import "shared.ncl", import "other.ncl"] }"#,
        "write environment-importing pipeline",
    );
    let environment_paths = must_ok(
        std::env::join_paths([dir.path().join("first"), dir.path().join("second")]),
        "join environment library paths",
    );

    for input in ["pipeline.ncl", "-"] {
        let destination = if input == "-" {
            "stdin.json"
        } else {
            "file.json"
        };
        let mut command = cli();
        command
            .current_dir(dir.path())
            .env("SEAGLASS_LIB_PATH", &environment_paths)
            .args(["convert", input, destination, "--from", "ncl"]);
        if input == "-" {
            command.stdin(std::process::Stdio::from(must_ok(
                std::fs::File::open(&source),
                "open environment-importing stdin pipeline",
            )));
        }
        let output = command.output_or_abort("convert with ordered environment libraries");
        assert!(
            output.status.success(),
            "{input} conversion failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let content = read_text(
            &dir.path().join(destination),
            "read environment library conversion",
        );
        let pipeline: serde_json::Value = must_ok(
            serde_json::from_str(&content),
            "parse environment library conversion",
        );
        assert_eq!(
            pipeline["pipeline"][0]["name"], "First environment node",
            "{input}"
        );
        assert_eq!(
            pipeline["pipeline"][1]["name"], "Environment fallback node",
            "{input}"
        );
    }
}

#[test]
fn convert_rejects_invalid_library_directory_before_publication() {
    let dir = temp_dir();
    write_text(
        &dir.path().join("pipeline.ncl"),
        "{ pipeline = [] }",
        "write valid Nickel conversion input",
    );
    let destination = dir.path().join("result.json");
    write_text(
        &destination,
        "existing output",
        "write existing destination",
    );

    let output = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "convert",
            "pipeline.ncl",
            "result.json",
            "--lib-path",
            "missing",
        ])
        .output_or_abort("convert with invalid library directory");

    assert_eq!(output.status.code(), Some(3));
    assert_eq!(
        read_text(&destination, "read untouched destination"),
        "existing output"
    );
}

#[test]
fn convert_nickel_metadata_labels_survive_json_and_document_roundtrips() {
    let dir = temp_dir();
    let source = dir.path().join("authored.ncl");
    let json = dir.path().join("authored.json");
    let document = dir.path().join("authored.sg");
    let restored = dir.path().join("restored.json");
    let nickel = dir.path().join("restored.ncl");
    std::fs::write(
        &source,
        r#"{
            version = "0.1.0",
            metadata = { name = "Authored title", version = "9.8.7" },
            pipeline = [{ id = "node-a", name = "A" }],
        }"#,
    )
    .expect("write authored Nickel pipeline");

    for (from, to) in [
        (&source, &json),
        (&source, &document),
        (&document, &restored),
        (&source, &nickel),
    ] {
        let output = cli()
            .args([
                "convert",
                from.utf8_or_abort("conversion input path"),
                to.utf8_or_abort("conversion output path"),
            ])
            .output_or_abort("convert authored pipeline");
        assert!(
            output.status.success(),
            "conversion {} -> {} failed: {}",
            from.display(),
            to.display(),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    for path in [&json, &restored] {
        let content = read_text(path, "read converted pipeline");
        let pipeline: serde_json::Value =
            serde_json::from_str(&content).expect("converted pipeline is JSON");
        assert_eq!(pipeline["version"], "0.1.0", "{}", path.display());
        assert_eq!(
            pipeline["metadata"]["name"],
            "Authored title",
            "{}",
            path.display()
        );
        assert_eq!(
            pipeline["metadata"]["version"],
            "9.8.7",
            "{}",
            path.display()
        );
    }
    let nickel_roundtrip = cli()
        .args([
            "convert",
            nickel.utf8_or_abort("Nickel roundtrip input"),
            restored.utf8_or_abort("Nickel roundtrip output"),
            "--overwrite",
        ])
        .output_or_abort("convert exported Nickel back to JSON");
    assert!(
        nickel_roundtrip.status.success(),
        "Nickel export should reimport: {}",
        String::from_utf8_lossy(&nickel_roundtrip.stderr)
    );
    let content = read_text(&restored, "read Nickel roundtrip JSON");
    let pipeline: serde_json::Value =
        serde_json::from_str(&content).expect("Nickel roundtrip JSON");
    assert_eq!(pipeline["metadata"]["name"], "Authored title");
    assert_eq!(pipeline["metadata"]["version"], "9.8.7");
}

#[test]
fn convert_refuses_an_existing_output_without_overwrite() {
    // Every other artifact writer refuses an existing file, but `convert` replaced it, so a
    // mistyped destination lost the file it named.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "id\n1\n");
    let source = dir.path().join("pipeline.ncl");
    write_text(
        &source,
        &format!(
            r#"{{ version = "0.1.0", io = {{ input_files = ["{input}"], output_file = "out.csv" }},
  pipeline = [{{ id = "n1", name = "N", input_source = "original", transformations = [] }}] }}"#,
            input = csv.utf8_or_abort("convert test path to UTF-8"),
        ),
        "write authored Nickel pipeline",
    );
    let target = dir.path().join("existing.json");
    write_text(&target, "PRECIOUS", "write an existing destination");

    let refused = cli()
        .args([
            "convert",
            source.utf8_or_abort("convert input path"),
            target.utf8_or_abort("convert output path"),
        ])
        .output_or_abort("convert onto an existing file");
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("already exists"), "{stderr}");
    assert_eq!(
        read_text(&target, "read the refused destination"),
        "PRECIOUS"
    );

    let replaced = cli()
        .args([
            "convert",
            source.utf8_or_abort("convert input path"),
            target.utf8_or_abort("convert output path"),
            "--overwrite",
        ])
        .output_or_abort("convert with --overwrite");
    assert!(
        replaced.status.success(),
        "{}",
        String::from_utf8_lossy(&replaced.stderr)
    );
    let pipeline: serde_json::Value =
        serde_json::from_str(&read_text(&target, "read the replaced destination"))
            .expect("converted pipeline is JSON");
    assert_eq!(pipeline["version"], "0.1.0");
}

fn convert_or_abort(from: &std::path::Path, to: &std::path::Path) {
    let output = cli()
        .args([
            "convert",
            from.utf8_or_abort("conversion input path"),
            to.utf8_or_abort("conversion output path"),
        ])
        .output_or_abort("convert a pipeline");
    assert!(
        output.status.success(),
        "conversion {} -> {} failed: {}",
        from.display(),
        to.display(),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn first_node_validations(json_path: &std::path::Path) -> serde_json::Value {
    let pipeline: serde_json::Value =
        serde_json::from_str(&read_text(json_path, "read converted pipeline"))
            .expect("converted pipeline is JSON");
    pipeline["pipeline"][0]["validations"].clone()
}

#[test]
fn convert_to_nickel_keeps_every_rule_of_a_multi_validation_node() {
    let dir = temp_dir();
    let source = dir.path().join("rules.ncl");
    std::fs::write(
        &source,
        r#"{
            version = "0.1.0",
            pipeline = [{
                id = "node-a", name = "A",
                validations = [
                    { name = "first", expression = "age >= 0", error_message = "first failed" },
                    { name = "second", expression = "age >= 18", error_message = "second failed" },
                    { name = "third", expression = "age < 150", error_message = "third failed" },
                ],
            }],
        }"#,
    )
    .expect("write authored Nickel pipeline with several rules");
    let baseline = dir.path().join("baseline.json");
    convert_or_abort(&source, &baseline);
    let expected = first_node_validations(&baseline);
    assert_eq!(
        expected.as_array().map(Vec::len),
        Some(3),
        "the authored node has three rules"
    );

    for intermediate in ["rules.json", "rules.sg"] {
        let middle = dir.path().join(intermediate);
        let regenerated = dir.path().join(format!("regenerated-{intermediate}.ncl"));
        let restored = dir.path().join(format!("restored-{intermediate}.json"));
        convert_or_abort(&source, &middle);
        convert_or_abort(&middle, &regenerated);
        convert_or_abort(&regenerated, &restored);

        assert_eq!(
            first_node_validations(&restored),
            expected,
            "rules changed on the way through {intermediate}"
        );
    }
}

#[test]
fn headless_runner_rejects_ignored_authored_node_fields() {
    let dir = temp_dir();
    let path = dir.path().join("legacy-field.ncl");
    std::fs::write(
        &path,
        r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", legacy_field = 42 }] }"#,
    )
    .expect("write invalid authored pipeline");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"))
        .current_dir(project_root())
        .args(["-p", path.utf8_or_abort("runner pipeline path")])
        .output_or_abort("run authored pipeline");
    assert!(
        !output.status.success(),
        "runner silently accepted legacy_field"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("legacy_field"), "{stderr}");
}

#[test]
fn convert_unsupported_format() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);
    debug_assert!(
        ncl.exists(),
        "pipeline fixture should exist before convert run"
    );

    let out = cli()
        .args([
            "convert",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            dir.path()
                .join("out.yaml")
                .utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_contains_any(
        &stderr,
        &["Unsupported", "format"],
        "should mention unsupported format",
    );
}

#[test]
fn convert_missing_input() {
    let dir = temp_dir();

    let out = cli()
        .args([
            "convert",
            "/tmp/nonexistent_sg_pipeline.ncl",
            dir.path()
                .join("out.sg")
                .utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(!out.status.success());
}

#[test]
fn convert_refuses_to_replace_its_own_input() {
    let dir = temp_dir();
    let authored = "# authored source with a comment\n{ pipeline = [] }\n";
    let input = dir.path().join("authored.ncl");
    write_text(&input, authored, "write authored Nickel source");
    let directory_entries = || -> Vec<std::ffi::OsString> {
        must_ok(std::fs::read_dir(dir.path()), "list conversion directory")
            .map(|entry| must_ok(entry, "read conversion directory entry").file_name())
            .collect()
    };
    let before = directory_entries();

    let output = cli()
        .current_dir(dir.path())
        .args(["convert", "authored.ncl", "./authored.ncl"])
        .output_or_abort("convert a file onto itself");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(3),
        "converting a file onto itself must be rejected: {stderr}"
    );
    assert!(
        stderr.contains("the output file") && stderr.contains("authored.ncl"),
        "the diagnostic must name the file that would be replaced: {stderr}"
    );
    assert_eq!(
        read_text(&input, "read authored source"),
        authored,
        "conversion replaced the authored source"
    );
    assert_eq!(
        directory_entries(),
        before,
        "a rejected conversion must not create anything"
    );
}

#[test]
fn convert_reports_file_output_failure() {
    let dir = temp_dir();
    let input = dir.path().join("input.ncl");
    write_text(&input, "{ pipeline = [] }", "write valid conversion input");
    let destination = dir.path().join("missing").join("output.json");

    let output = cli()
        .args([
            "convert",
            input.utf8_or_abort("conversion input path"),
            destination.utf8_or_abort("conversion output path"),
        ])
        .output_or_abort("convert to missing output directory");

    assert_eq!(
        output.status.code(),
        Some(1),
        "output I/O failure must use the output-error exit code: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!destination.exists(), "failed output must not be published");
}

#[cfg(unix)]
#[test]
fn convert_reports_buffered_stdout_failure() {
    let dir = temp_dir();
    let input = dir.path().join("input.ncl");
    write_text(&input, "{ pipeline = [] }", "write valid conversion input");
    let (reader, writer) = must_ok(
        std::os::unix::net::UnixStream::pair(),
        "create stdout stream",
    );
    drop(reader);
    let writer: std::os::fd::OwnedFd = writer.into();

    // A small, newline-free Preserves export can stay buffered until flush.
    let output = cli()
        .args([
            "convert",
            input.utf8_or_abort("conversion input path"),
            "-",
            "--to",
            "pr",
        ])
        .stdout(std::process::Stdio::from(writer))
        .output_or_abort("convert to disconnected stdout");

    assert_eq!(
        output.status.code(),
        Some(1),
        "buffered output failure must not report success: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[cfg(unix)]
#[test]
fn convert_reports_summary_stdout_failure_after_publication() {
    let dir = temp_dir();
    write_text(
        &dir.path().join("input.json"),
        r#"{"pipeline":[{"id":"published","name":"Published before summary"}]}"#,
        "write summary conversion input",
    );
    let (reader, writer) = must_ok(
        std::os::unix::net::UnixStream::pair(),
        "create summary stdout stream",
    );
    drop(reader);
    let writer: std::os::fd::OwnedFd = writer.into();

    let output = cli()
        .current_dir(dir.path())
        .args(["convert", "input.json", "output.json"])
        .stdout(std::process::Stdio::from(writer))
        .output_or_abort("convert with disconnected summary stdout");

    assert_eq!(
        output.status.code(),
        Some(1),
        "summary I/O failure must use the output-error exit code: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let content = read_text(&dir.path().join("output.json"), "read published pipeline");
    let pipeline: serde_json::Value =
        must_ok(serde_json::from_str(&content), "parse published pipeline");
    assert_eq!(pipeline["pipeline"][0]["id"], "published");
    assert_eq!(pipeline["pipeline"][0]["name"], "Published before summary");
}

// ---------------------------------------------------------------------------
// Main pipeline execution
// ---------------------------------------------------------------------------

#[test]
fn run_pipeline_dry_run() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\nBob,25\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);

    let out = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
            "--dry-run",
        ])
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "dry-run should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("DRY RUN"),
        "should indicate dry-run: {stdout}"
    );
    assert!(!out_csv.exists(), "dry-run should NOT write output file");
}

#[test]
fn run_pipeline_produces_output() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\nBob,25\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);

    let out = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "pipeline should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out_csv.exists(), "output file should be written");

    let result = read_text(&out_csv, "read pipeline output CSV");
    assert!(
        result.contains("ALICE"),
        "UpperCase should transform names: {result}"
    );
    assert!(
        result.contains("BOB"),
        "UpperCase should transform names: {result}"
    );
}

#[test]
fn nickel_evaluation_leaves_no_stdlib_directory_behind() {
    let dir = temp_dir();
    let scratch = dir.path().join("private-tmp");
    must_ok(
        std::fs::create_dir(&scratch),
        "create private temp directory",
    );
    let input = dir.path().join("pipeline.ncl");
    write_text(&input, "{ pipeline = [] }", "write Nickel pipeline");

    let output = cli()
        .env("TMPDIR", &scratch)
        .args([
            "convert",
            input.utf8_or_abort("conversion input path"),
            dir.path()
                .join("pipeline.json")
                .utf8_or_abort("conversion output path"),
        ])
        .output_or_abort("convert with a private temp directory");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let leftovers: Vec<_> = must_ok(std::fs::read_dir(&scratch), "list private temp directory")
        .map(|entry| must_ok(entry, "read private temp entry").file_name())
        .collect();
    assert_eq!(
        leftovers.len(),
        0,
        "evaluating Nickel must not leave its stdlib extraction behind: {leftovers:?}"
    );
}

const DATA_CLEANING_PRESET_PIPELINE: &str = r#"(import "presets/data_cleaning.ncl") & {
  columns = ["name", "email"],
  io = {
    input_files = ["raw.csv"],
    output_file = "clean.csv",
    input_format = "csv",
    output_format = "csv",
  },
}
"#;

#[test]
fn preset_pipeline_validates_and_runs_with_its_own_io() {
    let dir = temp_dir();
    write_text(
        &dir.path().join("raw.csv"),
        "name,email\n  Ada   Lovelace  ,ada@example.com\nBob,bob@example.com\n",
        "write preset input",
    );
    write_text(
        &dir.path().join("preset.ncl"),
        DATA_CLEANING_PRESET_PIPELINE,
        "write preset pipeline",
    );

    let validate = cli()
        .current_dir(dir.path())
        .args(["validate", "-p", "preset.ncl"])
        .output_or_abort("validate preset pipeline");
    assert!(
        validate.status.success(),
        "preset parameters are helpers, not extra pipeline fields: {}",
        String::from_utf8_lossy(&validate.stderr)
    );

    let run = cli()
        .current_dir(dir.path())
        .args(["-p", "preset.ncl"])
        .output_or_abort("run preset pipeline");
    assert!(
        run.status.success(),
        "preset pipeline should run: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("clean.csv"), "read preset output"),
        "name,email\nADA LOVELACE,ADA@EXAMPLE.COM\nBOB,BOB@EXAMPLE.COM\n",
        "the io the user passed to the preset must reach the pipeline"
    );
}

#[test]
fn preset_pipeline_without_io_uses_the_preset_default_io() {
    let dir = temp_dir();
    write_text(
        &dir.path().join("input.csv"),
        "name\n  Ada   Lovelace  \n",
        "write default preset input",
    );
    write_text(
        &dir.path().join("preset.ncl"),
        r#"(import "presets/data_cleaning.ncl") & { columns = ["name"] }"#,
        "write preset pipeline",
    );

    let run = cli()
        .current_dir(dir.path())
        .args(["-p", "preset.ncl"])
        .output_or_abort("run preset pipeline with default io");

    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("output.csv"), "read default preset output"),
        "name\nADA LOVELACE\n"
    );
}

#[test]
fn preset_pipeline_still_rejects_unknown_exported_fields() {
    let dir = temp_dir();
    write_text(
        &dir.path().join("preset.ncl"),
        r#"(import "presets/data_cleaning.ncl") & { columns = ["name"], colunms = ["oops"] }"#,
        "write preset pipeline with a typo",
    );

    let validate = cli()
        .current_dir(dir.path())
        .args(["validate", "-p", "preset.ncl"])
        .output_or_abort("validate preset pipeline with a typo");

    assert_eq!(validate.status.code(), Some(3), "typos must stay invalid");
    let stderr = String::from_utf8_lossy(&validate.stderr);
    assert!(stderr.contains("colunms"), "the typo is named: {stderr}");
    assert!(
        !stderr.contains("extra field `columns`"),
        "the preset parameter is not blamed: {stderr}"
    );
}

#[test]
fn preset_pipeline_missing_its_parameter_names_the_parameter() {
    let dir = temp_dir();
    write_text(
        &dir.path().join("preset.ncl"),
        r#"(import "presets/data_cleaning.ncl") & { }"#,
        "write preset pipeline without parameters",
    );

    let validate = cli()
        .current_dir(dir.path())
        .args(["validate", "-p", "preset.ncl"])
        .output_or_abort("validate preset pipeline without parameters");

    assert_eq!(validate.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&validate.stderr);
    assert!(
        stderr.contains("missing definition for `columns`"),
        "the missing parameter is reported, not a spurious extra field: {stderr}"
    );
}

#[test]
fn output_sample_log_redacts_sensitive_columns_on_console_and_in_the_log_file() {
    let dir = temp_dir();
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "name,password,api_key,score\nAlice,hunter2,sk_live_ABC123,30\nBob,swordfish,sk_live_DEF456,25\n",
    );
    let out_csv = dir.path().join("out.csv");
    let log_file = dir.path().join("run.log");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);

    let out = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
            "--log-file",
            log_file.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run pipeline over credential columns");

    assert!(
        out.status.success(),
        "pipeline should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let console = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let log = read_text(&log_file, "read CLI log file");
    for (surface, text) in [("console", console.as_str()), ("log file", log.as_str())] {
        assert!(
            !text.contains("hunter2") && !text.contains("sk_live_ABC123"),
            "the {surface} leaked a credential column: {text}"
        );
        assert!(
            text.contains("password=[REDACTED]") && text.contains("api_key=[REDACTED]"),
            "the {surface} should mark redacted cells: {text}"
        );
        assert!(
            text.contains("name=ALICE"),
            "the {surface} sample should still show safe columns: {text}"
        );
    }
    assert!(
        read_text(&out_csv, "read pipeline output CSV").contains("hunter2"),
        "redaction applies to console surfaces, never to the data itself"
    );
}

#[test]
fn profile_redacts_numeric_credential_columns() {
    // `docs/debug_mode.md`: the profile's Min, Max, and Top Value print `[REDACTED]` for a
    // credential-like column while its Nulls and Uniq counts stay visible. The preview test
    // only covered string columns.
    let dir = temp_dir();
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "name,id,card_number,cvv\nada,1,4111111111111111,123\nbob,2,5500000000000004,456\n",
    );
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);

    let out = cli()
        .env_remove("RUST_LOG")
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
            "--profile",
        ])
        .output_or_abort("profile a pipeline over numeric credential columns");
    assert!(
        out.status.success(),
        "pipeline should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let console = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    // Log lines start with an RFC3339 timestamp, whose digits can contain any short value
    // ("123" appeared inside `...59.871237Z` in 1 of 20 runs), so strip timestamps before the
    // substring check or the assertion tests the wall clock instead of redaction.
    let content = console
        .lines()
        .map(|line| {
            let mut out = String::with_capacity(line.len());
            let mut rest = line;
            while let Some(start) = rest.find('T') {
                let Some(end) = rest[start + 1..].find('Z') else {
                    break;
                };
                out.push_str(&rest[..start]);
                rest = &rest[start + 1 + end + 1..];
            }
            out.push_str(rest);
            out
        })
        .collect::<Vec<_>>()
        .join("\n");
    for leaked in ["4111111111111111", "5500000000000004", "123", "456"] {
        assert!(
            !content.contains(leaked),
            "the profile leaked {leaked}: {console}"
        );
    }
    for column in ["card_number", "cvv"] {
        let profile_line = console
            .lines()
            .find(|line| line.contains(column) && line.matches("[REDACTED]").count() >= 3);
        let profile_line = profile_line
            .unwrap_or_else(|| panic!("{column} should redact Min, Max, and Top Value: {console}"));
        // The Mean cell is withheld too (`-`), because a one-row mean is the value itself.
        assert_eq!(
            profile_line.split_whitespace().nth(8),
            Some("-"),
            "{column} should withhold Mean: {console}"
        );
    }
    assert!(
        read_text(&out_csv, "read pipeline output CSV").contains("4111111111111111"),
        "redaction applies to console surfaces, never to the data itself"
    );
}

#[test]
fn renaming_a_column_to_a_credential_name_redacts_it() {
    // Redaction keys on the final column name: a `RenameColumn` to `password` must mask the
    // preview, the profile, and the info sample mirrored into `--log-file`, while the data file
    // keeps the value.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,s\n1,secret_value\n");
    write_text(
        &dir.path().join("rename.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original",
                "transformations": [{
                    "type": "RenameColumn", "column": "s", "description": "",
                    "enabled": true, "params": { "new_name": "password" }, "order": 0,
                }],
            }],
        })
        .to_string(),
        "write a rename-to-credential pipeline",
    );

    let run = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args([
            "-p",
            "rename.json",
            "--overwrite",
            "--show-data-preview",
            "--profile",
            "--log-file",
            "run.log",
        ])
        .output_or_abort("run a rename-to-credential pipeline");
    let console = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{console}");
    let log = read_text(&dir.path().join("run.log"), "read the redacted log");
    for (surface, text) in [("console", console.as_str()), ("log file", log.as_str())] {
        assert!(
            !text.contains("secret_value"),
            "the {surface} leaked the renamed credential: {text}"
        );
        assert!(
            text.contains("password=[REDACTED]"),
            "the {surface} should redact the renamed column"
        );
    }
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the data output"),
        "id,password\n1,secret_value\n",
        "redaction never changes the data"
    );
}

#[test]
fn console_surfaces_neutralize_control_characters_from_data() {
    let dir = temp_dir();
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "name,\"note\nCOLMARKER\"\nAlice,\"x\u{1b}[2J\u{1b}]0;pwned\u{7}\nFORGED-LINE-MARKER rest\"\nBob,plain\n",
    );
    let out_csv = dir.path().join("out.csv");
    let log_file = dir.path().join("run.log");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);

    let out = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
            "--show-data-preview",
            "--profile",
            "--log-file",
            log_file.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run pipeline over cells with control characters");

    assert!(
        out.status.success(),
        "pipeline should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let console = String::from_utf8_lossy(&out.stdout).into_owned();
    let log = read_text(&log_file, "read CLI log file");
    for (surface, text) in [("console", console.as_str()), ("log file", log.as_str())] {
        assert!(
            !text.contains("\u{1b}[2J") && !text.contains("\u{1b}]0;pwned"),
            "the {surface} passed an escape sequence from the data through: {text:?}"
        );
        assert!(
            !text
                .lines()
                .any(|line| line.starts_with("FORGED-LINE-MARKER")),
            "the {surface} lets a cell start its own line: {text:?}"
        );
    }
    assert!(
        console.contains("\\nFORGED-LINE-MARKER rest"),
        "the data should stay visible as an escape: {console:?}"
    );
    assert!(
        read_text(&out_csv, "read pipeline output CSV").contains("FORGED-LINE-MARKER rest"),
        "escaping applies to console surfaces, never to the data itself"
    );
    assert!(
        console.contains("note\\nCOLMARKER"),
        "column names should stay visible as escapes: {console:?}"
    );
    assert!(
        !console.lines().any(|line| line.starts_with("COLMARKER")),
        "a column name must not start its own console line: {console:?}"
    );
}

#[test]
fn the_preview_cuts_long_cells_at_a_character_boundary() {
    // `docs/debug_mode.md`: a preview cell longer than 120 characters is cut and ends with `…`.
    // A byte-sliced cut would split a multibyte character (or panic) on non-ASCII data.
    let dir = temp_dir();
    let long = "é".repeat(130);
    let csv = create_csv(dir.path(), "in.csv", &format!("name\n{long}\n"));
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);

    let out = cli()
        .env_remove("RUST_LOG")
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
            "--show-data-preview",
        ])
        .output_or_abort("preview a long multibyte cell");
    assert!(
        out.status.success(),
        "pipeline should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let console = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        !console.contains('\u{FFFD}'),
        "the cut split a character: {console:?}"
    );
    let line = console
        .lines()
        .find(|line| line.contains("name="))
        .unwrap_or_else(|| panic!("the preview should show the cell: {console:?}"));
    assert!(
        line.ends_with('…'),
        "the cut should end with an ellipsis: {line:?}"
    );
    let value = line
        .split_once("name=")
        .map(|(_, rest)| rest.trim_end_matches('…'))
        .unwrap_or_default();
    let characters = value.chars().count();
    assert!(
        (100..=120).contains(&characters),
        "a 120-character cut keeps at most 120 characters, got {characters}: {line:?}"
    );
    assert!(
        read_text(&out_csv, "read the published output").contains(&"É".repeat(130)),
        "the published data keeps the whole cell"
    );
}

/// Cell positions in a `--profile` row: `Column  Type  Rows  Nulls  Uniq  Min  Max ...`.
const PROFILE_UNIQ_CELL: usize = 4;
const PROFILE_MIN_CELL: usize = 5;
const PROFILE_MAX_CELL: usize = 6;
const PROFILE_MEAN_CELL: usize = 7;

/// Run the fixture pipeline over `csv_text` with `--profile` and return the console text.
fn profile_console(csv_text: &str) -> String {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", csv_text);
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);

    let out = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
            "--profile",
        ])
        .output_or_abort("run pipeline with --profile");

    assert!(
        out.status.success(),
        "pipeline should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// One cell of a `--profile` row; cells are two spaces apart.
fn profile_cell(console: &str, column: &str, index: usize) -> Option<String> {
    let line = console.lines().find(|line| line.starts_with(column))?;
    line.split("  ")
        .map(str::trim)
        .filter(|cell| !cell.is_empty())
        .nth(index)
        .map(str::to_string)
}

#[test]
fn profile_counts_distinct_values_without_the_missing_ones() {
    let console =
        profile_console("id,name,score,note\n1,ada,10,\n2,ben,,\n3,,20,\n4,ada,10,\n5,,,\n");

    for (column, expected) in [("id", "5"), ("name", "2"), ("score", "2"), ("note", "0")] {
        assert_eq!(
            profile_cell(&console, column, PROFILE_UNIQ_CELL).as_deref(),
            Some(expected),
            "Uniq for {column} counts distinct values, not missing ones: {console}"
        );
    }
}

#[test]
fn profile_keeps_64_bit_integer_extrema_exact() {
    let console = profile_console(
        "id,name,edge\n1700000000000000003,a,9223372036854775807\n1700000000000000001,b,0\n1700000000000000002,c,-9223372036854775808\n",
    );

    for (column, min, max) in [
        ("id", "1700000000000000001", "1700000000000000003"),
        ("edge", "-9223372036854775808", "9223372036854775807"),
    ] {
        assert_eq!(
            profile_cell(&console, column, PROFILE_MIN_CELL).as_deref(),
            Some(min),
            "Min of {column} must not round through f64: {console}"
        );
        assert_eq!(
            profile_cell(&console, column, PROFILE_MAX_CELL).as_deref(),
            Some(max),
            "Max of {column} must not round through f64: {console}"
        );
    }
}

#[test]
fn profile_keeps_large_float_extrema_exact_and_renders_huge_means_compactly() {
    // `Min`/`Max` of an integer-valued float print exact digits; the mean (and a 1e308
    // extreme, which exceeds i64::MAX) switch to scientific notation instead of a
    // hundreds-of-digits integer part.
    let console = profile_console("id,name,big,huge\n1,a,1e15,1e308\n2,b,-1.7e18,1e308\n");

    assert_eq!(
        profile_cell(&console, "big", PROFILE_MIN_CELL).as_deref(),
        Some("-1700000000000000000"),
        "an integer-valued float keeps its exact digits: {console}"
    );
    assert_eq!(
        profile_cell(&console, "big", PROFILE_MAX_CELL).as_deref(),
        Some("1000000000000000"),
        "an integer-valued float keeps its exact digits: {console}"
    );
    assert_eq!(
        profile_cell(&console, "huge", PROFILE_MAX_CELL).as_deref(),
        Some("1.00e308"),
        "a value beyond i64::MAX renders compactly: {console}"
    );
    let mean = profile_cell(&console, "huge", PROFILE_MEAN_CELL).expect("mean cell");
    assert!(
        mean == "inf" || mean.contains('e'),
        "the mean of huge values is scientific or the documented non-finite `inf`, \
         never hundreds of digits: {console}"
    );
}

#[test]
fn profile_shows_tiny_float_statistics_instead_of_zero() {
    let console = profile_console("name,rate\na,0.0001\nb,0.0002\nc,0.0004\n");

    for (cell, label, expected) in [
        (PROFILE_MIN_CELL, "Min", "1.00e-4"),
        (PROFILE_MAX_CELL, "Max", "4.00e-4"),
        (PROFILE_MEAN_CELL, "Mean", "2.33e-4"),
    ] {
        assert_eq!(
            profile_cell(&console, "rate", cell).as_deref(),
            Some(expected),
            "{label} of a column near 0.0002 must not print as 0.00: {console}"
        );
    }
}
