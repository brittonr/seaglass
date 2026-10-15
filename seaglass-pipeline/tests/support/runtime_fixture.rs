use std::path::PathBuf;
use tempfile::TempDir;

pub fn generated_names() -> Vec<String> {
    (0_u8..5)
        .map(|index| {
            let lower = char::from(b'a' + index * 3);
            let upper = char::from(b'Z' - index * 2);
            format!("runtime_{index}_{lower}{upper}{lower}")
        })
        .collect()
}

pub struct UppercaseFixture {
    _dir: TempDir,
    pub pipeline_path: PathBuf,
    pub input_names: Vec<String>,
    pub output_path: PathBuf,
}

impl UppercaseFixture {
    pub fn new(format: &str) -> Self {
        let current_dir = std::env::current_dir().expect("resolve runtime fixture working directory");
        let scratch_root = current_dir.join("target/tmp");
        std::fs::create_dir_all(&scratch_root).expect("create runtime fixture scratch directory");
        let dir = tempfile::Builder::new()
            .prefix("uppercase-runtime-")
            .tempdir_in(&scratch_root)
            .expect("create isolated runtime fixture directory");
        let input_path = dir.path().join("input.csv");
        let output_path = dir.path().join("output.csv")
            .strip_prefix(&current_dir)
            .expect("runtime output stays inside the working directory")
            .to_path_buf();
        let input_names = generated_names();
        let mut csv = String::from("name\n");
        for name in &input_names {
            csv.push_str(name);
            csv.push('\n');
        }
        std::fs::write(&input_path, csv).expect("write generated runtime input");

        let pipeline_path = dir.path().join(format!("pipeline.{format}"));
        let source = match format {
            "ncl" => {
                let template = include_str!("../fixtures/runtime/basic_uppercase_pipeline.ncl");
                let input = serde_json::to_string(&input_path).expect("encode runtime input path");
                let output = serde_json::to_string(&output_path).expect("encode runtime output path");
                format!(
                    "({template}) & {{ io = {{ input_files | force = [{input}], output_file | force = {output}, }}, }}\n"
                )
            }
            "json" => {
                let mut template: serde_json::Value = serde_json::from_str(include_str!(
                    "../fixtures/runtime/basic_uppercase_pipeline.json"
                ))
                .expect("decode runtime JSON template");
                template["io"]["input_files"] = serde_json::json!([input_path]);
                template["io"]["output_file"] = serde_json::json!(output_path);
                serde_json::to_string(&template).expect("encode runtime JSON fixture")
            }
            _ => panic!("unsupported runtime fixture format: {format}"),
        };
        std::fs::write(&pipeline_path, source).expect("write generated runtime pipeline");
        Self {
            _dir: dir,
            pipeline_path,
            input_names,
            output_path,
        }
    }

    pub fn expected_names(&self) -> Vec<String> {
        self.input_names
            .iter()
            .map(|name| name.to_ascii_uppercase())
            .collect()
    }
}
