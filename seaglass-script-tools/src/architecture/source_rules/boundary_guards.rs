//! Table-driven crate boundary guards. Each guard forbids shapes in named files (production
//! lines of Rust sources, every line of manifests and test files) and requires the symbols
//! that prove the replacement boundary still exists. A guarded path that matches no tracked
//! file is a finding, so a rename cannot make a guard pass vacuously.

#[derive(Clone, Copy, Debug)]
pub(super) enum Pattern {
    /// Substring.
    Text(&'static str),
    /// `first`, then one or more whitespace characters, then `second`.
    Spaced(&'static str, &'static str),
    /// `first`, then `second` later on the same line.
    Ordered(&'static str, &'static str),
    /// `key =` at the start of a manifest line.
    ManifestKey(&'static str),
    /// `#` followed by six hex digits.
    HexColor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lines {
    /// [`super::production_lines`]: Rust source before the test module, without comments.
    Production,
    /// Every line, for manifests and test-only files.
    All,
}

/// Paths are exact repo-relative files, or directory prefixes ending in `/`.
pub(super) struct Forbidden {
    pub paths: &'static [&'static str],
    pub lines: Lines,
    pub patterns: &'static [Pattern],
    /// Lines containing any of these are exempt.
    pub exempt: &'static [&'static str],
    pub reason: &'static str,
}

/// Every pattern must occur somewhere in the files under `path`.
pub(super) struct Required {
    pub path: &'static str,
    pub patterns: &'static [Pattern],
}

pub(super) struct Guard {
    pub label: &'static str,
    pub forbidden: &'static [Forbidden],
    pub required: &'static [Required],
}

const NO_EXEMPTIONS: &[&str] = &[];
const HOST_IO: &[Pattern] = &[
    Pattern::Text("std::fs"),
    Pattern::Text("File::open"),
    Pattern::Text("OpenOptions"),
    Pattern::Text("BufReader"),
    Pattern::Text("BufWriter"),
    Pattern::Text("std::process"),
    Pattern::Text("Command::new"),
];

pub(super) const GUARDS: &[Guard] = &[
    Guard {
        label: "cli-runtime-display-boundary",
        forbidden: &[Forbidden {
            paths: &[
                "seaglass-cli/src/main.rs",
                "seaglass-cli/src/cli/results/mod.rs",
            ],
            lines: Lines::Production,
            patterns: &[
                Pattern::Text("polars::"),
                Pattern::Text("seaglass_pipeline::"),
            ],
            exempt: NO_EXEMPTIONS,
            reason: "selected CLI result path exposes Polars or pipeline internals",
        }],
        required: &[
            Required {
                path: "seaglass-cli/src/cli/results/mod.rs",
                patterns: &[
                    Pattern::Text("seaglass_runtime::RuntimeTable"),
                    Pattern::Text("seaglass_runtime::save_runtime_table_output"),
                ],
            },
            Required {
                path: "seaglass-runtime/src/export.rs",
                patterns: &[Pattern::Text("pub fn runtime_table_to_dataframe")],
            },
            Required {
                path: "seaglass-dataframe-display-adapter/src/dataframe/profile.rs",
                patterns: &[Pattern::Text("pub fn column_profiles_from_runtime_table")],
            },
        ],
    },
    Guard {
        label: "e2e-reset-isolation-scope",
        forbidden: &[Forbidden {
            paths: &[
                "seaglass-test-harness/tests/testpipelinepersistence.rs",
                "seaglass-test-harness/tests/interactionfile.rs",
                "seaglass-test-harness/tests/visualregression.rs",
            ],
            lines: Lines::All,
            patterns: &[Pattern::Text("TestIsolationMode::ResetAppState")],
            exempt: NO_EXEMPTIONS,
            reason: "storage, file-picker, and visual E2E tests must keep fresh/storage isolation",
        }],
        required: &[],
    },
    Guard {
        label: "pipeline-browser-download-boundary",
        forbidden: &[
            Forbidden {
                paths: &["seaglass-pipeline/src/"],
                lines: Lines::Production,
                patterns: &[
                    Pattern::Text("use wasm_bindgen"),
                    Pattern::Text("use web_sys"),
                    Pattern::Text("use js_sys"),
                    Pattern::Text("BlobPropertyBag"),
                    Pattern::Text("HtmlAnchorElement"),
                    Pattern::Text("trigger_text_download"),
                ],
                exempt: NO_EXEMPTIONS,
                reason: "pipeline source contains browser adapter imports",
            },
            Forbidden {
                paths: &["seaglass-pipeline/Cargo.toml"],
                lines: Lines::All,
                patterns: &[
                    Pattern::ManifestKey("wasm-bindgen"),
                    Pattern::ManifestKey("web-sys"),
                    Pattern::ManifestKey("js-sys"),
                ],
                exempt: NO_EXEMPTIONS,
                reason: "pipeline manifest owns browser download dependencies",
            },
        ],
        required: &[Required {
            path: "seaglass-pipeline/Cargo.toml",
            patterns: &[Pattern::ManifestKey("seaglass-platform")],
        }],
    },
    Guard {
        label: "pipeline-mapping-source-boundary",
        forbidden: &[Forbidden {
            paths: &[
                "seaglass-pipeline/src/transformation_bridge.rs",
                "seaglass-pipeline/src/mapping/source/mod.rs",
            ],
            lines: Lines::Production,
            patterns: &[
                Pattern::Text("std::fs"),
                Pattern::Text("File::open"),
                Pattern::Text("read_to_string"),
                Pattern::Text("read_to_end"),
            ],
            exempt: NO_EXEMPTIONS,
            reason: "reusable mapping preparation performs filesystem I/O",
        }],
        required: &[
            Required {
                path: "seaglass-pipeline/src/mapping/source/mod.rs",
                patterns: &[
                    Pattern::Text("pub trait Port"),
                    Pattern::Text("pub fn prepare_params"),
                ],
            },
            Required {
                path: "seaglass-pipeline/src/mapping/source/native.rs",
                patterns: &[Pattern::Text("impl super::Port for Adapter")],
            },
        ],
    },
    Guard {
        label: "pipeline-runtime-state-owner",
        forbidden: &[Forbidden {
            paths: &["seaglass-pipeline-runtime-state/src/lib.rs"],
            lines: Lines::Production,
            patterns: &[
                Pattern::Text("polars"),
                Pattern::Text("seaglass_ui"),
                Pattern::Text("seaglass_document"),
                Pattern::Text("tracing::"),
                Pattern::Text("std::fs"),
                Pattern::Text("web_sys"),
            ],
            exempt: NO_EXEMPTIONS,
            reason: "pipeline runtime state owner contains backend, UI, document, or shell effects",
        }],
        required: &[
            Required {
                path: "seaglass-types/src/pipeline/mod.rs",
                patterns: &[Pattern::Text("pub use seaglass_pipeline_runtime_state")],
            },
            Required {
                path: "seaglass-pipeline/src/schema.rs",
                patterns: &[Pattern::Text("pub use seaglass_pipeline_runtime_state")],
            },
            Required {
                path: "seaglass-pipeline-runtime-state/src/lib.rs",
                patterns: &[
                    Pattern::Text("pub struct NodeRuntimeCacheState"),
                    Pattern::Text("pub enum NodeRuntimeStateError"),
                ],
            },
        ],
    },
    Guard {
        label: "pipeline-streaming-io-boundary",
        forbidden: &[Forbidden {
            paths: &[
                "seaglass-pipeline/src/streaming/data_source.rs",
                "seaglass-pipeline/src/streaming/writer.rs",
            ],
            lines: Lines::Production,
            patterns: HOST_IO,
            exempt: NO_EXEMPTIONS,
            reason: "streaming source/writer core imports direct host I/O",
        }],
        required: &[
            Required {
                path: "seaglass-pipeline/src/streaming/io/mod.rs",
                patterns: &[
                    Pattern::Text("pub trait SourcePort"),
                    Pattern::Text("pub trait SinkPort"),
                ],
            },
            Required {
                path: "seaglass-pipeline/src/streaming/io/native.rs",
                patterns: &[Pattern::Text("impl super::SourcePort for SourceAdapter")],
            },
            Required {
                path: "seaglass-pipeline/src/streaming/writer/native.rs",
                patterns: &[Pattern::Text(
                    "impl super::super::io::SinkPort for HostStreamingSinkIoAdapter",
                )],
            },
        ],
    },
    Guard {
        label: "regex-cache-ownership",
        forbidden: &[Forbidden {
            paths: &["seaglass-types/src/", "seaglass-transform-polars/src/"],
            lines: Lines::Production,
            patterns: &[
                Pattern::Text("GLOBAL_REGEX_CACHE"),
                Pattern::Text("global_regex_cache"),
                Pattern::Text("get_cached_regex"),
                Pattern::Text("OnceLock<RegexCache>"),
            ],
            exempt: NO_EXEMPTIONS,
            reason: "production source contains hidden global regex cache access",
        }],
        required: &[],
    },
    Guard {
        label: "types-debug-shell-boundary",
        forbidden: &[
            Forbidden {
                paths: &["seaglass-types/src/debug.rs"],
                lines: Lines::Production,
                patterns: &[
                    Pattern::Text("tracing::"),
                    Pattern::Text("AtomicU64"),
                    Pattern::Spaced("static", "DEBUG"),
                    Pattern::Text("OnceLock"),
                    Pattern::Text("lazy_static!"),
                ],
                exempt: NO_EXEMPTIONS,
                reason: "shared debug compatibility path owns shell state or effects",
            },
            Forbidden {
                paths: &["seaglass-types/src/debug.rs"],
                lines: Lines::Production,
                patterns: &[
                    Pattern::Text("debug_command_execution"),
                    Pattern::Text("debug_component_render"),
                    Pattern::Text("debug_transformation_action"),
                    Pattern::Text("set_debug_enabled"),
                    Pattern::Text("init_debug_system"),
                ],
                exempt: NO_EXEMPTIONS,
                reason: "shared debug compatibility path exposes shell operations",
            },
        ],
        required: &[
            Required {
                path: "seaglass-platform/src/diagnostics.rs",
                patterns: &[
                    Pattern::Text("pub struct TracingDiagnosticSink"),
                    Pattern::Text("impl DiagnosticSink for TracingDiagnosticSink"),
                ],
            },
            Required {
                path: "seaglass-platform-core/src/diagnostics.rs",
                patterns: &[Pattern::Text("sequence: u64")],
            },
        ],
    },
    Guard {
        label: "validation-report-effect-boundary",
        forbidden: &[Forbidden {
            paths: &["seaglass-pipeline/src/validation/report.rs"],
            lines: Lines::Production,
            patterns: &[
                Pattern::Text("std::fs"),
                Pattern::Text("File::create"),
                Pattern::Text("CsvWriter"),
                Pattern::Text("tracing::"),
            ],
            exempt: NO_EXEMPTIONS,
            reason: "pipeline report adapter owns publication or logging",
        }],
        required: &[Required {
            path: "seaglass-cli/src/cli/results/mod.rs",
            patterns: &[Pattern::Text("seaglass_validation_io::report_owner")],
        }],
    },
    Guard {
        label: "validation-tag-color-ownership",
        forbidden: &[
            Forbidden {
                paths: &["seaglass-types/src/pipeline/validation/tags.rs"],
                lines: Lines::Production,
                patterns: &[
                    Pattern::Text("OnceLock"),
                    Pattern::Text("TAG_COLORS"),
                    Pattern::HexColor,
                    Pattern::Text("with_defaults"),
                    Pattern::Text("get_tag_color"),
                ],
                exempt: NO_EXEMPTIONS,
                reason: "shared types contain UI color policy",
            },
            Forbidden {
                paths: &["seaglass-types/src/pipeline/validation/"],
                lines: Lines::Production,
                patterns: &[
                    Pattern::Text("crate::pipeline::validation_tags"),
                    Pattern::Text("validation_tags::tags"),
                ],
                exempt: NO_EXEMPTIONS,
                reason: "validation domain queries UI color policy",
            },
        ],
        required: &[],
    },
    Guard {
        label: "viewmodel-document-adapter-boundary",
        forbidden: &[Forbidden {
            paths: &["seaglass-viewmodel/src/document_state_access.rs"],
            lines: Lines::Production,
            patterns: &[
                Pattern::Text("seaglass_document::"),
                Pattern::Text("ProjectDocument"),
                Pattern::Text("tracing::"),
                Pattern::Text("automerge"),
            ],
            exempt: NO_EXEMPTIONS,
            reason: "viewmodel compatibility path owns document adapter behavior",
        }],
        required: &[
            Required {
                path: "seaglass-viewmodel/src/document_state_access.rs",
                patterns: &[Pattern::Text("pub use seaglass_document_state_adapter")],
            },
            Required {
                path: "seaglass-document-state-adapter/src/adapter/mod.rs",
                patterns: &[Pattern::Text("pub struct DocumentStateAccess")],
            },
            Required {
                path: "seaglass-document-state-adapter/src/failure.rs",
                patterns: &[Pattern::Text("pub enum DocumentStateAccessError")],
            },
            Required {
                path: "seaglass-document-state-adapter/src/lib.rs",
                patterns: &[Pattern::Text("pub use failure::DocumentStateAccessError")],
            },
            Required {
                path: "seaglass-command-model/src/model/gateway.rs",
                patterns: &[
                    Pattern::Ordered("fn checkpoint", "Result"),
                    Pattern::Ordered("fn undo", "Result"),
                    Pattern::Ordered("fn redo", "Result"),
                ],
            },
        ],
    },
    Guard {
        label: "viewmodel-execution-port-boundary",
        forbidden: &[Forbidden {
            paths: &[
                "seaglass-viewmodel/src/commands/run_pipeline_command.rs",
                "seaglass-viewmodel/src/commands/transformation_application_command.rs",
            ],
            lines: Lines::Production,
            patterns: &[
                Pattern::Text("seaglass_runtime"),
                Pattern::Text("tracing::"),
            ],
            exempt: &["TRUE_E2E", "with_true_e2e_demo_data"],
            reason: "selected execution command owns runtime or tracing effects",
        }],
        required: &[
            Required {
                path: "seaglass-command-model/src/execution/mod.rs",
                patterns: &[
                    Pattern::Text("pub trait Port"),
                    Pattern::Text("pub fn prepare_run"),
                    Pattern::Text("pub fn prepare_node"),
                ],
            },
            Required {
                path: "seaglass-viewmodel/src/adapters/execution.rs",
                patterns: &[Pattern::Text(
                    "impl seaglass_command_model::execution::Port for RuntimeAdapter",
                )],
            },
            Required {
                path: "seaglass-web/src/",
                patterns: &[Pattern::Text("adapters::execution::RuntimeAdapter")],
            },
        ],
    },
];

pub(super) fn findings(files: &[super::SourceFile]) -> Vec<super::Finding> {
    let mut findings = Vec::new();
    for guard in GUARDS {
        let rule = super::Rule::BoundaryGuard(guard.label);
        for forbidden in guard.forbidden {
            forbidden_findings(rule, forbidden, files, &mut findings);
        }
        for required in guard.required {
            required_findings(rule, required, files, &mut findings);
        }
    }
    findings
}

fn forbidden_findings(
    rule: super::Rule,
    forbidden: &Forbidden,
    files: &[super::SourceFile],
    findings: &mut Vec<super::Finding>,
) {
    for path in forbidden.paths {
        let mut matched = false;
        for file in files.iter().filter(|file| path_matches(path, &file.path)) {
            matched = true;
            for (line_number, line) in guarded_lines(file, forbidden.lines) {
                if forbidden.exempt.iter().any(|exempt| line.contains(exempt)) {
                    continue;
                }
                for pattern in forbidden
                    .patterns
                    .iter()
                    .filter(|pattern| pattern.matches(line))
                {
                    findings.push(super::finding(
                        rule,
                        &file.path,
                        Some(line_number),
                        format!("{}: {}", forbidden.reason, pattern.describe()),
                    ));
                }
            }
        }
        if !matched {
            findings.push(missing_path(rule, path));
        }
    }
}

fn required_findings(
    rule: super::Rule,
    required: &Required,
    files: &[super::SourceFile],
    findings: &mut Vec<super::Finding>,
) {
    let scoped: Vec<&super::SourceFile> = files
        .iter()
        .filter(|file| path_matches(required.path, &file.path))
        .collect();
    if scoped.is_empty() {
        findings.push(missing_path(rule, required.path));
        return;
    }
    for pattern in required.patterns {
        let present = scoped
            .iter()
            .any(|file| file.text.lines().any(|line| pattern.matches(line)));
        if !present {
            findings.push(super::finding(
                rule,
                required.path,
                None,
                format!(
                    "required boundary symbol is missing: {}",
                    pattern.describe()
                ),
            ));
        }
    }
}

fn missing_path(rule: super::Rule, path: &str) -> super::Finding {
    super::finding(
        rule,
        path,
        None,
        "guarded path matches no tracked file; update the guard if it moved",
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for the str/slice/iterator operations this helper uses"
    )
)]
fn path_matches(guarded: &str, path: &str) -> bool {
    if guarded.ends_with('/') {
        path.starts_with(guarded)
    } else {
        path == guarded
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "line selection calls non-const helpers, and each line mode needs its own arm"
    )
)]
fn guarded_lines(file: &super::SourceFile, lines: Lines) -> Vec<(usize, &str)> {
    match lines {
        Lines::Production => super::production_lines(file),
        Lines::All => file
            .text
            .lines()
            .enumerate()
            .map(|(index, line)| (super::line_number(index), line))
            .collect(),
    }
}

impl Pattern {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "every pattern kind needs its own matcher; a fallback arm would let a new kind ship unmatched"
        )
    )]
    pub(super) fn matches(self, line: &str) -> bool {
        match self {
            Self::Text(text) => line.contains(text),
            Self::Spaced(first, second) => line.match_indices(first).any(|(index, _)| {
                let rest = &line[index.saturating_add(first.len())..];
                let trimmed = rest.trim_start();
                trimmed.len() < rest.len() && trimmed.starts_with(second)
            }),
            Self::Ordered(first, second) => line
                .find(first)
                .is_some_and(|index| line[index.saturating_add(first.len())..].contains(second)),
            Self::ManifestKey(key) => line
                .strip_prefix(key)
                .is_some_and(|rest| rest.trim_start().starts_with('=')),
            Self::HexColor => line.match_indices('#').any(|(index, _)| {
                line[index.saturating_add(1)..]
                    .chars()
                    .take(HEX_COLOR_DIGITS)
                    .filter(char::is_ascii_hexdigit)
                    .count()
                    == HEX_COLOR_DIGITS
            }),
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "every pattern kind needs its own description; a fallback arm would hide a new kind"
        )
    )]
    fn describe(self) -> String {
        match self {
            Self::Text(text) => format!("`{text}`"),
            Self::Spaced(first, second) => format!("`{first} {second}`"),
            Self::Ordered(first, second) => format!("`{first}` ... `{second}`"),
            Self::ManifestKey(key) => format!("`{key} =`"),
            Self::HexColor => "hex color literal".to_string(),
        }
    }

    /// A line this pattern matches, for building passing and violating fixtures.
    #[cfg(test)]
    pub(super) fn example(self) -> String {
        match self {
            Self::Text(text) => text.to_string(),
            Self::Spaced(first, second) => format!("{first} {second}"),
            Self::Ordered(first, second) => format!("{first}() -> {second}<()>"),
            Self::ManifestKey(key) => format!("{key} = \"1\""),
            Self::HexColor => "\"#a1b2c3\"".to_string(),
        }
    }
}

const HEX_COLOR_DIGITS: usize = 6;
