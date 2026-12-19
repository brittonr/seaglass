// Grouped output order contract (brittonr/seaglass#10): `Aggregate`, `GroupBy`, and SQL
// `GROUP BY` emit one row per group in first-appearance order, and the output digest and
// receipt do not depend on the Polars thread count.
//
// Polars reads `POLARS_MAX_THREADS` once, when its global rayon pool is first built, so a
// thread count cannot be changed inside one process. Each run is therefore its own CLI
// process with its own `POLARS_MAX_THREADS`, and the test also requires first-appearance
// key order, which an unordered hash `group_by` does not provide.

const GROUPED_ROWS: usize = 40_000;
/// Prime, so `(row * GROUPED_STRIDE) % GROUPED_KEYS` visits every key once in the first
/// `GROUPED_KEYS` rows, in an order unrelated to the key text.
const GROUPED_KEYS: usize = 5_003;
const GROUPED_STRIDE: usize = 7_919;
const POLARS_THREAD_COUNTS: [&str; 4] = ["1", "2", "3", "8"];

fn grouped_key(row: usize) -> String {
    format!("k{}", (row * GROUPED_STRIDE + 13) % GROUPED_KEYS)
}

fn grouped_input_csv() -> String {
    let mut csv = String::with_capacity(GROUPED_ROWS * 16);
    csv.push_str("g,v\n");
    for row in 0..GROUPED_ROWS {
        csv.push_str(&format!("{},{}\n", grouped_key(row), row % 97));
    }
    csv
}

fn grouped_pipeline_json(transformation: serde_json::Value) -> String {
    serde_json::json!({
        "version": "0.1.0",
        "io": { "input_files": [INPUT_FILE], "output_file": OUTPUT_FILE },
        "pipeline": [{ "id": "n0", "name": "N0", "input_source": "original",
                       "transformations": [transformation] }],
    })
    .to_string()
}

fn grouped_transformations() -> [(&'static str, serde_json::Value); 3] {
    let aggregations =
        "[{\"column\":\"v\",\"function\":\"sum\",\"alias\":\"total\"},{\"column\":\"*\",\"function\":\"count\",\"alias\":\"n\"}]";
    [
        (
            "Aggregate",
            serde_json::json!({
                "type": "Aggregate", "column": "*", "description": "", "enabled": true,
                "params": { "group_by": "[\"g\"]", "aggregations": aggregations },
                "order": 0,
            }),
        ),
        (
            "GroupBy",
            serde_json::json!({
                "type": "GroupBy", "column": "*", "description": "", "enabled": true,
                "params": { "columns": "g", "aggregations": aggregations },
                "order": 0,
            }),
        ),
        (
            "SqlQuery",
            serde_json::json!({
                "type": "SqlQuery", "column": "*", "description": "", "enabled": true,
                "params": {
                    "query": "SELECT g, SUM(v) AS total, COUNT(*) AS n FROM input GROUP BY g",
                },
                "order": 0,
            }),
        ),
    ]
}

struct GroupedRun {
    output: String,
    receipt: String,
}

fn run_grouped(dir: &std::path::Path, threads: &str, lazy: bool, label: &str) -> GroupedRun {
    let receipt_name = format!("receipt-{label}-{threads}-{lazy}.json");
    let output_path = dir.join(OUTPUT_FILE);
    if output_path.exists() {
        remove_output(&output_path);
    }
    let mut command = cli();
    command
        .current_dir(dir)
        .env("POLARS_MAX_THREADS", threads)
        .args([
            "-p",
            "p.json",
            "--audit-receipt",
            &receipt_name,
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
        ]);
    if !lazy {
        command.arg("--no-lazy");
    }
    let result = command.output_or_abort(&format!("run {label} with {threads} Polars threads"));
    assert_success(&result, &format!("{label} with {threads} Polars threads"));
    GroupedRun {
        output: read_text(&output_path, "read grouped output"),
        receipt: read_text(&dir.join(&receipt_name), "read grouped receipt"),
    }
}

#[test]
fn grouped_output_and_receipts_do_not_depend_on_polars_thread_count() {
    let dir = temp_dir();
    create_csv(dir.path(), INPUT_FILE, &grouped_input_csv());
    let first_appearance: Vec<String> = (0..GROUPED_KEYS).map(grouped_key).collect();

    for (label, transformation) in grouped_transformations() {
        write_text(
            &dir.path().join("p.json"),
            &grouped_pipeline_json(transformation),
            "write grouped pipeline",
        );
        let reference = run_grouped(dir.path(), POLARS_THREAD_COUNTS[0], true, label);
        let keys: Vec<&str> = reference
            .output
            .lines()
            .skip(1)
            .map(|line| line.split(',').next().unwrap_or_default())
            .collect();
        assert_eq!(keys, first_appearance, "{label}: groups must follow first appearance");
        let receipt = parse_json(JsonParseInput {
            content: &reference.receipt,
            context: "parse grouped receipt",
        });
        assert!(receipt["output_digest"]["hex"].is_string(), "{label}: {receipt}");

        for lazy in [true, false] {
            // The receipt records the execution mode, so each mode has its own reference
            // receipt; the output bytes must match across modes.
            let mode_reference = run_grouped(dir.path(), POLARS_THREAD_COUNTS[0], lazy, label);
            assert!(
                mode_reference.output == reference.output,
                "{label}: output differs between lazy and eager execution"
            );
            for threads in POLARS_THREAD_COUNTS {
                // Twice per setting: repeated runs in one configuration must agree too.
                for _ in 0..2 {
                    let run = run_grouped(dir.path(), threads, lazy, label);
                    assert!(
                        run.output == reference.output,
                        "{label}: output differs with {threads} Polars threads (lazy={lazy})"
                    );
                    assert_eq!(
                        run.receipt, mode_reference.receipt,
                        "{label}: receipt differs with {threads} Polars threads (lazy={lazy})"
                    );
                }
            }
        }
    }
}
