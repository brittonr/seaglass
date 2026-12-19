#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Overlapping checks against existing Polars execution, the Polars extraction
//! adapter, and the report adapter to existing validation records.
//!
//! Frames are generated at test time from a seeded generator.

#[cfg(test)]
mod comparison {
    use polars::prelude::*;
    use seaglass_dataframe_model::polars_engine::InMemoryCollect;
    use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;
    use seaglass_datalog_analysis as analysis;
    use seaglass_pipeline::executor::validation as row_validation;
    use seaglass_types::pipeline::validation_error::{
        AggregateLevelErrorParams, RowLevelErrorParams, ValidationErrorRecord,
    };
    use std::collections::{BTreeSet, HashMap};

    const VERSION: u32 = 1;
    const ROWS: &str = "rows";
    const NODE_ID: &str = "generated-node";
    const NODE_NAME: &str = "Generated node";
    const SEEDS: [u64; 4] = [3, 17, 4_242, 90_001];
    const ROW_COUNT: usize = 400;
    const ROW_COLUMNS: [(&str, analysis::ValueType); 3] = [
        ("id", analysis::ValueType::Int),
        ("parent", analysis::ValueType::Int),
        ("flag", analysis::ValueType::Bool),
    ];

    /// Deterministic generator (SplitMix64).
    struct Generator(u64);

    impl Generator {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut mixed = self.0;
            mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            mixed ^ (mixed >> 31)
        }

        fn below(&mut self, bound: u64) -> u64 {
            self.next() % bound
        }
    }

    /// `rows` frame: ids with duplicates, nullable parents (some self loops),
    /// flags, and an original row index column.
    pub(crate) fn generated_frame(seed: u64, rows: usize) -> DataFrame {
        let mut generator = Generator(seed);
        let domain = (rows as u64 / 2).max(1);
        let ids: Vec<i64> = (0..rows).map(|_| generator.below(domain) as i64).collect();
        let parents: Vec<Option<i64>> = ids
            .iter()
            .map(|id| match generator.below(10) {
                0 => None,
                1 => Some(*id),
                _ => Some(generator.below(domain) as i64),
            })
            .collect();
        let flags: Vec<bool> = (0..rows).map(|_| generator.below(7) == 0).collect();
        let original: Vec<u32> = (0..rows as u32).collect();
        df!["id" => ids, "parent" => parents, "flag" => flags, "row_index" => original]
            .expect("generated frame")
    }

    fn extract(frame: &DataFrame) -> analysis::Relation {
        analysis::frames::extract(
            frame,
            &analysis::frames::FrameColumns {
                columns: &ROW_COLUMNS,
                original_row_column: Some("row_index"),
                schema_version: VERSION,
            },
        )
        .expect("generated frame extracts")
    }

    fn var(name: &str) -> analysis::Term {
        analysis::Term::var(name)
    }

    fn rows_atom(terms: Vec<analysis::Term>, record: Option<&str>) -> analysis::Literal {
        let atom = match record {
            Some(record) => analysis::Atom::new(ROWS, terms).with_record(record),
            None => analysis::Atom::new(ROWS, terms),
        };
        analysis::Literal::Atom(atom)
    }

    fn rows_decl() -> analysis::RelationDecl {
        analysis::RelationDecl::new(ROWS, ROW_COLUMNS.iter().map(|(_, ty)| *ty).collect())
    }

    /// Row-local self reference and one-hop flagged parent, both per occurrence.
    fn local_program() -> analysis::Program {
        let record = vec![analysis::ValueType::Record];
        analysis::Program {
            schema_version: VERSION,
            inputs: vec![rows_decl()],
            derived: vec![
                analysis::RelationDecl::new("self_parent", record.clone()),
                analysis::RelationDecl::new("flagged_parent", record),
            ],
            rules: vec![
                analysis::Rule {
                    id: "self-parent".to_string(),
                    head: analysis::Atom::new("self_parent", vec![var("r")]),
                    body: vec![
                        rows_atom(vec![var("i"), var("p"), analysis::Term::Ignore], Some("r")),
                        analysis::Literal::Equal(var("i"), var("p")),
                    ],
                },
                analysis::Rule {
                    id: "flagged-parent".to_string(),
                    head: analysis::Atom::new("flagged_parent", vec![var("r")]),
                    body: vec![
                        rows_atom(
                            vec![analysis::Term::Ignore, var("p"), analysis::Term::Ignore],
                            Some("r"),
                        ),
                        rows_atom(
                            vec![
                                var("p"),
                                analysis::Term::Ignore,
                                analysis::Term::Const(analysis::Value::Bool(true)),
                            ],
                            None,
                        ),
                    ],
                },
            ],
            violations: vec!["self_parent".to_string(), "flagged_parent".to_string()],
        }
    }

    /// Recursive ancestor closure over parent links.
    pub(crate) fn closure_program() -> analysis::Program {
        let int = analysis::ValueType::Int;
        analysis::Program {
            schema_version: VERSION,
            inputs: vec![rows_decl()],
            derived: vec![analysis::RelationDecl::new("ancestor", vec![int, int])],
            rules: vec![
                analysis::Rule {
                    id: "ancestor-base".to_string(),
                    head: analysis::Atom::new("ancestor", vec![var("c"), var("p")]),
                    body: vec![rows_atom(
                        vec![var("c"), var("p"), analysis::Term::Ignore],
                        None,
                    )],
                },
                analysis::Rule {
                    id: "ancestor-step".to_string(),
                    head: analysis::Atom::new("ancestor", vec![var("c"), var("a")]),
                    body: vec![
                        analysis::Literal::Atom(analysis::Atom::new(
                            "ancestor",
                            vec![var("c"), var("p")],
                        )),
                        rows_atom(vec![var("p"), var("a"), analysis::Term::Ignore], None),
                    ],
                },
            ],
            violations: vec!["ancestor".to_string()],
        }
    }

    fn analyze(
        program: &analysis::Program,
        relation: analysis::Relation,
        disclosure: analysis::Disclosure,
    ) -> analysis::AnalysisReport {
        let slots = vec![analysis::InputSlot::complete(
            analysis::SlotTarget {
                relation: ROWS,
                node_id: NODE_ID,
            },
            relation,
        )];
        let revisions = analysis::Revisions {
            pipeline: "generated".to_string(),
            rules: "generated".to_string(),
        };
        let mut limits = analysis::Limits::standard();
        limits.max_listed_violations = u32::MAX;
        analysis::analyze(analysis::Request {
            program,
            revisions: &revisions,
            inputs: &slots,
            limits,
            disclosure,
        })
    }

    fn original_rows(report: &analysis::AnalysisReport, relation: &str) -> BTreeSet<u64> {
        report
            .violations
            .iter()
            .filter(|violation| violation.relation == relation)
            .flat_map(|violation| {
                violation
                    .records
                    .iter()
                    .filter_map(|record| record.original_row)
            })
            .collect()
    }

    fn polars_failed_rows(frame: &DataFrame, expression: &str) -> BTreeSet<u64> {
        let validation = seaglass_types::pipeline::validation_item::Validation::new(
            "generated",
            expression,
            "generated",
        )
        .with_mode(seaglass_types::validation::ValidationMode::Collect);
        let policy = row_validation::ValidationExecutionPolicy {
            enabled: true,
            stop_on_error: false,
            max_errors_count: usize::MAX,
            max_warnings_count: usize::MAX,
        };
        let context = row_validation::NodeValidationContext {
            node_id: NODE_ID,
            node_name: NODE_NAME,
        };
        let (_, report) = row_validation::apply_node_validation_with_policy(
            &frame.clone().into_shared(),
            &[validation],
            context,
            policy,
        )
        .expect("row validation runs");
        report
            .errors
            .iter()
            .filter_map(|error| match error {
                ValidationErrorRecord::RowLevel { original_row, .. } => {
                    original_row.map(|row| row as u64)
                }
                ValidationErrorRecord::AggregateLevel { .. } => None,
            })
            .collect()
    }

    fn null_parent_rows(frame: &DataFrame) -> BTreeSet<u64> {
        let parents = frame
            .column("parent")
            .expect("parent")
            .i64()
            .expect("int")
            .clone();
        parents
            .iter()
            .zip(0_u64..)
            .filter_map(|(parent, row)| parent.is_none().then_some(row))
            .collect()
    }

    #[test]
    fn row_local_check_matches_existing_row_validation() {
        for seed in SEEDS {
            let frame = generated_frame(seed, ROW_COUNT);
            let report = analyze(
                &local_program(),
                extract(&frame),
                analysis::Disclosure::Withheld,
            );
            let datalog = original_rows(&report, "self_parent");
            assert_ne!(datalog.len(), 0);
            let null_aware = polars_failed_rows(&frame, "parent <> id OR parent IS NULL");
            assert_eq!(datalog, null_aware, "seed {seed}");
            let plain = polars_failed_rows(&frame, "parent <> id");
            let nulls = null_parent_rows(&frame);
            assert_ne!(nulls.len(), 0);
            assert_eq!(
                plain,
                datalog.union(&nulls).copied().collect(),
                "a NULL result fails row validation"
            );
        }
    }

    #[test]
    fn one_hop_check_matches_polars_join() {
        for seed in SEEDS {
            let frame = generated_frame(seed, ROW_COUNT);
            let report = analyze(
                &local_program(),
                extract(&frame),
                analysis::Disclosure::Withheld,
            );
            let datalog = original_rows(&report, "flagged_parent");
            let flagged = frame
                .clone()
                .lazy()
                .filter(col("flag"))
                .select([col("id").alias("flagged_id")]);
            let joined = frame
                .clone()
                .lazy()
                .join(
                    flagged,
                    [col("parent")],
                    [col("flagged_id")],
                    JoinArgs::new(JoinType::Inner),
                )
                .select([col("row_index")])
                .collect_in_memory()
                .expect("join runs");
            let polars: BTreeSet<u64> = joined
                .column("row_index")
                .expect("row index")
                .u32()
                .expect("u32")
                .iter()
                .flatten()
                .map(u64::from)
                .collect();
            assert_eq!(datalog, polars, "seed {seed}");
        }
    }

    /// Ancestor closure by iterated Polars self-joins until no new pair appears.
    pub(crate) fn polars_closure(frame: &DataFrame) -> DataFrame {
        let links = frame
            .clone()
            .lazy()
            .select([
                col("id").alias("link_child"),
                col("parent").alias("link_parent"),
            ])
            .drop_nulls(None)
            .unique(None, UniqueKeepStrategy::Any);
        let mut closure = links
            .clone()
            .select([
                col("link_child").alias("child"),
                col("link_parent").alias("ancestor"),
            ])
            .collect_in_memory()
            .expect("base pairs");
        for _ in 0..=frame.height() {
            let step = closure
                .clone()
                .lazy()
                .join(
                    links.clone(),
                    [col("ancestor")],
                    [col("link_child")],
                    JoinArgs::new(JoinType::Inner),
                )
                .select([col("child"), col("link_parent").alias("ancestor")]);
            let next = concat([closure.clone().lazy(), step], UnionArgs::default())
                .expect("concat")
                .unique(None, UniqueKeepStrategy::Any)
                .collect_in_memory()
                .expect("closure step");
            if next.height() == closure.height() {
                return closure;
            }
            closure = next;
        }
        panic!("closure did not converge within the row bound");
    }

    fn pairs(frame: &DataFrame) -> BTreeSet<Vec<i64>> {
        let child = frame
            .column("child")
            .expect("child")
            .i64()
            .expect("int")
            .clone();
        let ancestor = frame
            .column("ancestor")
            .expect("ancestor")
            .i64()
            .expect("int")
            .clone();
        child
            .iter()
            .zip(ancestor.iter())
            .map(|(child, ancestor)| vec![child.expect("non-null"), ancestor.expect("non-null")])
            .collect()
    }

    #[test]
    fn recursive_closure_matches_iterated_polars_joins() {
        for seed in SEEDS {
            let frame = generated_frame(seed, ROW_COUNT);
            let report = analyze(
                &closure_program(),
                extract(&frame),
                analysis::Disclosure::Included,
            );
            assert!(report.outcome.is_complete());
            let datalog: BTreeSet<Vec<i64>> = report
                .violations
                .iter()
                .map(|violation| {
                    violation
                        .values
                        .as_deref()
                        .expect("disclosed")
                        .iter()
                        .map(|value| match value {
                            analysis::Value::Int(number) => *number,
                            other => panic!("unexpected {other:?}"),
                        })
                        .collect()
                })
                .collect();
            assert_eq!(datalog, pairs(&polars_closure(&frame)), "seed {seed}");
        }
    }

    /// The smallest report adapter: one record per violation, row-level when a
    /// single record of this node supports it, aggregate-level otherwise.
    fn to_validation_records(report: &analysis::AnalysisReport) -> Vec<ValidationErrorRecord> {
        report
            .violations
            .iter()
            .map(|violation| {
                let rows: Vec<usize> = violation
                    .explanation
                    .records
                    .iter()
                    .filter(|record| record.node_id == NODE_ID)
                    .filter_map(|record| {
                        record
                            .original_row
                            .and_then(|row| usize::try_from(row).ok())
                    })
                    .collect();
                let condition = format!("datalog:{}", violation.relation);
                let message = "derived by the Datalog analysis prototype".to_string();
                match rows.as_slice() {
                    [row] => ValidationErrorRecord::new_row_level(RowLevelErrorParams {
                        node_id: NODE_ID.to_string(),
                        node_name: NODE_NAME.to_string(),
                        column: String::new(),
                        row: Some(*row),
                        original_row: Some(*row),
                        value: None,
                        condition,
                        message,
                        color: None,
                        tags: vec!["datalog-analysis".to_string()],
                    }),
                    _ => ValidationErrorRecord::new_aggregate_level(AggregateLevelErrorParams {
                        node_id: NODE_ID.to_string(),
                        node_name: NODE_NAME.to_string(),
                        group_by_values: HashMap::new(),
                        affected_rows: rows.clone(),
                        affected_original_rows: rows,
                        aggregate_values: HashMap::new(),
                        condition,
                        message,
                        color: None,
                        tags: vec!["datalog-analysis".to_string()],
                    }),
                }
            })
            .collect()
    }

    #[test]
    fn report_adapter_reproduces_row_findings_without_values() {
        let frame = generated_frame(SEEDS[0], ROW_COUNT);
        let report = analyze(
            &local_program(),
            extract(&frame),
            analysis::Disclosure::Withheld,
        );
        let records = to_validation_records(&report);
        assert_eq!(records.len() as u64, report.violation_count);
        let self_rows: BTreeSet<u64> = records
            .iter()
            .filter_map(|record| match record {
                ValidationErrorRecord::RowLevel {
                    original_row,
                    condition,
                    value,
                    ..
                } if condition == "datalog:self_parent" => {
                    assert!(value.is_none(), "the adapter carries no record values");
                    original_row.map(|row| row as u64)
                }
                ValidationErrorRecord::RowLevel { .. }
                | ValidationErrorRecord::AggregateLevel { .. } => None,
            })
            .collect();
        assert_eq!(
            self_rows,
            polars_failed_rows(&frame, "parent <> id OR parent IS NULL")
        );
        assert!(records
            .iter()
            .any(|record| matches!(record, ValidationErrorRecord::AggregateLevel { affected_original_rows, .. } if affected_original_rows.len() > 1)));
    }

    #[test]
    fn adapter_maps_supported_dtypes_and_refuses_the_rest() {
        let frame = df![
            "small" => [Some(1_i32), None],
            "wide" => [u64::MAX, 7_u64],
            "label" => [Some("a"), None],
            "on" => [true, false],
            "ratio" => [0.5_f64, 1.5],
        ]
        .expect("frame");
        let int = analysis::ValueType::Int;
        let columns = [
            ("small", int),
            ("wide", int),
            ("label", analysis::ValueType::Text),
            ("on", analysis::ValueType::Bool),
        ];
        let spec = analysis::frames::FrameColumns {
            columns: &columns,
            original_row_column: None,
            schema_version: VERSION,
        };
        let relation = analysis::frames::extract(&frame, &spec).expect("supported dtypes");
        let first = &relation.rows()[0];
        assert_eq!(first.values[0], analysis::Value::Int(1));
        assert_eq!(
            first.values[1],
            analysis::Value::Unavailable,
            "u64 above i64::MAX is unavailable"
        );
        let second = &relation.rows()[1];
        assert_eq!(second.values[0], analysis::Value::Null);
        assert_eq!(second.values[1], analysis::Value::Int(7));
        assert_eq!(second.values[2], analysis::Value::Null);
        assert_eq!(second.values[3], analysis::Value::Bool(false));

        let refuse = |columns: &[(&str, analysis::ValueType)], original: Option<&str>| {
            let spec = analysis::frames::FrameColumns {
                columns,
                original_row_column: original,
                schema_version: VERSION,
            };
            analysis::frames::extract(&frame, &spec).expect_err("refused")
        };
        assert!(matches!(
            refuse(&[("ratio", int)], None),
            analysis::frames::ExtractionError::UnsupportedDtype { .. }
        ));
        assert!(matches!(
            refuse(&[("small", analysis::ValueType::Text)], None),
            analysis::frames::ExtractionError::TypeMismatch { .. }
        ));
        assert!(matches!(
            refuse(&[("absent", int)], None),
            analysis::frames::ExtractionError::MissingColumn { .. }
        ));
        assert!(matches!(
            refuse(&[], Some("small")),
            analysis::frames::ExtractionError::OriginalRow { .. }
        ));
    }

    /// Cost measurement. Run explicitly:
    /// `cargo test -p seaglass-datalog-analysis --features polars --release --test polars_comparison -- --ignored --nocapture`
    mod measurement {
        use super::*;
        use std::alloc::{GlobalAlloc, Layout, System};
        use std::sync::atomic::{AtomicU64, Ordering};
        use std::time::Instant;

        static CURRENT: AtomicU64 = AtomicU64::new(0);
        static PEAK: AtomicU64 = AtomicU64::new(0);

        /// Counts live heap bytes so each phase's peak allocation can be measured.
        struct CountingAllocator;

        // SAFETY: every method forwards to `System` with the allocation's own
        // layout and only updates atomic counters, so the allocator contract is
        // preserved exactly.
        unsafe impl GlobalAlloc for CountingAllocator {
            unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
                // SAFETY: the caller upholds `GlobalAlloc::alloc`'s contract and
                // this forwards `layout` unchanged to the system allocator.
                let pointer = unsafe { System.alloc(layout) };
                if !pointer.is_null() {
                    let now = CURRENT.fetch_add(layout.size() as u64, Ordering::Relaxed)
                        + layout.size() as u64;
                    PEAK.fetch_max(now, Ordering::Relaxed);
                }
                pointer
            }

            unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
                // SAFETY: `pointer` came from this allocator with this `layout`,
                // as `GlobalAlloc::dealloc` requires.
                unsafe { System.dealloc(pointer, layout) };
                CURRENT.fetch_sub(layout.size() as u64, Ordering::Relaxed);
            }
        }

        #[global_allocator]
        static ALLOCATOR: CountingAllocator = CountingAllocator;

        /// Run `phase`, returning its result, wall time in milliseconds, and
        /// peak heap growth above the bytes live when it started.
        fn measure<T>(phase: impl FnOnce() -> T) -> (T, f64, u64) {
            let start_bytes = CURRENT.load(Ordering::Relaxed);
            PEAK.store(start_bytes, Ordering::Relaxed);
            let started = Instant::now();
            let result = phase();
            let elapsed = started.elapsed().as_secs_f64() * 1_000.0;
            (
                result,
                elapsed,
                PEAK.load(Ordering::Relaxed).saturating_sub(start_bytes),
            )
        }

        fn mib(bytes: u64) -> f64 {
            bytes as f64 / 1_048_576.0
        }

        /// Unique ids; each non-root row points to a random earlier id (a
        /// forest), or to the previous id (a chain, the worst case for closure).
        fn shaped_frame(seed: u64, rows: usize, is_chain: bool) -> DataFrame {
            let mut generator = Generator(seed);
            let ids: Vec<i64> = (0..rows as i64).collect();
            let parents: Vec<Option<i64>> = ids
                .iter()
                .map(|id| match (*id, is_chain) {
                    (0, _) => None,
                    (id, true) => Some(id - 1),
                    (id, false) => Some(generator.below(id as u64) as i64),
                })
                .collect();
            let flags: Vec<bool> = (0..rows).map(|_| generator.below(7) == 0).collect();
            let original: Vec<u32> = (0..rows as u32).collect();
            df!["id" => ids, "parent" => parents, "flag" => flags, "row_index" => original]
                .expect("shaped frame")
        }

        fn request<'a>(
            program: &'a analysis::Program,
            slots: &'a [analysis::InputSlot],
            revisions: &'a analysis::Revisions,
            limits: analysis::Limits,
        ) -> analysis::Request<'a> {
            analysis::Request {
                program,
                revisions,
                inputs: slots,
                limits,
                disclosure: analysis::Disclosure::Withheld,
            }
        }

        fn closure_scenario(label: &str, frame: &DataFrame, explain_all: bool) {
            let (relation, extract_ms, extract_bytes) = measure(|| extract(frame));
            let slots = vec![analysis::InputSlot::complete(
                analysis::SlotTarget {
                    relation: ROWS,
                    node_id: NODE_ID,
                },
                relation,
            )];
            let program = closure_program();
            let revisions = analysis::Revisions {
                pipeline: "measurement".to_string(),
                rules: "measurement".to_string(),
            };
            let standard = request(&program, &slots, &revisions, analysis::Limits::standard());
            let (evaluation, evaluate_ms, evaluate_bytes) =
                measure(|| analysis::evaluate(standard));
            let (report, report_ms, report_bytes) = measure(|| evaluation.report());
            assert!(
                report.outcome.is_complete(),
                "{label}: {:?}",
                report.outcome
            );
            let json_bytes = serde_json::to_vec(&report)
                .expect("report serializes")
                .len();
            let (polars, polars_ms, polars_bytes) = measure(|| polars_closure(frame));
            assert_eq!(
                polars.height() as u64,
                report.violation_count,
                "{label}: closure sizes agree"
            );
            println!(
                "{label}: rows={} closure={} rounds={} work={} | extract {extract_ms:.1} ms peak {:.2} MiB | \
                 evaluate {evaluate_ms:.1} ms peak {:.2} MiB (estimate {:.2} MiB) | report(100 listed, 64 steps) \
                 {report_ms:.2} ms peak {:.2} MiB json {json_bytes} B | polars iterated joins {polars_ms:.1} ms peak {:.2} MiB",
                frame.height(),
                report.violation_count,
                report.stats.rounds,
                report.stats.work,
                mib(extract_bytes),
                mib(evaluate_bytes),
                mib(report.stats.estimated_peak_bytes),
                mib(report_bytes),
                mib(polars_bytes),
            );
            drop(evaluation);
            if explain_all {
                explain_every_violation(label, &program, &slots, &revisions);
            }
        }

        fn explain_every_violation(
            label: &str,
            program: &analysis::Program,
            slots: &[analysis::InputSlot],
            revisions: &analysis::Revisions,
        ) {
            let mut limits = analysis::Limits::standard();
            limits.max_listed_violations = u32::MAX;
            let evaluation = analysis::evaluate(request(program, slots, revisions, limits));
            let (report, report_ms, report_bytes) = measure(|| evaluation.report());
            let json_bytes = serde_json::to_vec(&report)
                .expect("report serializes")
                .len();
            let steps: Vec<usize> = report
                .violations
                .iter()
                .map(|violation| violation.explanation.steps.len())
                .collect();
            let truncated = report
                .violations
                .iter()
                .filter(|violation| {
                    violation.explanation.completeness
                        != analysis::ExplanationCompleteness::Complete
                })
                .count();
            println!(
                "{label}: explain all {} violations {report_ms:.1} ms ({:.2} us each) peak {:.2} MiB | json {json_bytes} B \
                 ({:.0} B each) | steps max {} mean {:.1} | truncated at 64 steps: {truncated}",
                steps.len(),
                report_ms * 1_000.0 / steps.len().max(1) as f64,
                mib(report_bytes),
                json_bytes as f64 / steps.len().max(1) as f64,
                steps.iter().max().copied().unwrap_or(0),
                steps.iter().sum::<usize>() as f64 / steps.len().max(1) as f64,
            );
        }

        fn local_scenario(label: &str, frame: &DataFrame) {
            let relation = extract(frame);
            let slots = vec![analysis::InputSlot::complete(
                analysis::SlotTarget {
                    relation: ROWS,
                    node_id: NODE_ID,
                },
                relation,
            )];
            let program = local_program();
            let revisions = analysis::Revisions {
                pipeline: "measurement".to_string(),
                rules: "measurement".to_string(),
            };
            let (report, datalog_ms, datalog_bytes) = measure(|| {
                analysis::analyze(request(
                    &program,
                    &slots,
                    &revisions,
                    analysis::Limits::standard(),
                ))
            });
            let (failed, polars_ms, polars_bytes) =
                measure(|| polars_failed_rows(frame, "parent <> id OR parent IS NULL"));
            println!(
                "{label}: row-local + one-hop datalog {datalog_ms:.1} ms peak {:.2} MiB ({} violations) | \
                 row-local Polars validation {polars_ms:.1} ms peak {:.2} MiB ({} failures)",
                mib(datalog_bytes),
                report.violation_count,
                mib(polars_bytes),
                failed.len(),
            );
        }

        #[test]
        #[ignore = "prints cost measurements; run explicitly in release mode"]
        fn print_cost_measurements() {
            for rows in [2_000, 20_000, 100_000] {
                closure_scenario(
                    &format!("forest {rows}"),
                    &shaped_frame(SEEDS[1], rows, false),
                    rows <= 20_000,
                );
            }
            for rows in [1_000, 2_000] {
                closure_scenario(
                    &format!("chain {rows}"),
                    &shaped_frame(SEEDS[2], rows, true),
                    rows <= 1_000,
                );
            }
            for rows in [20_000, 100_000] {
                local_scenario(
                    &format!("generated {rows}"),
                    &generated_frame(SEEDS[3], rows),
                );
            }
        }
    }
}
