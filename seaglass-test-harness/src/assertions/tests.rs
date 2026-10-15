    use super::*;

    const REGION_REPORT_DIFF_PIXELS: u32 = 7;
    const REGION_REPORT_TOTAL_PIXELS: u32 = 64;
    const REGION_CROP_X: u32 = 4;
    const REGION_CROP_Y: u32 = 8;
    const REGION_CROP_WIDTH: u32 = 32;
    const REGION_CROP_HEIGHT: u32 = 16;
    const EMPTY_REGION_WIDTH: u32 = 0;
    const TEST_PIXEL_THRESHOLD: u32 = 100;
    const OVERSIZED_PIXEL_THRESHOLD: u32 = MAX_REVIEWABLE_PIXEL_THRESHOLD.saturating_add(1);

    #[test]
    fn find_panic_indicator_detects_panic() {
        let text = "error: thread 'main' panicked at 'index out of bounds'";
        assert_eq!(find_panic_indicator(text), Some("panicked at"));
    }

    #[test]
    fn find_panic_indicator_detects_wasm_bindgen() {
        let text = "Error: wasm-bindgen: imported JS function threw";
        assert_eq!(find_panic_indicator(text), Some("wasm-bindgen"));
    }

    #[test]
    fn find_panic_indicator_detects_runtime_error() {
        let text = "Uncaught RuntimeError: unreachable";
        // "unreachable" comes before "RuntimeError" in the list
        assert_eq!(find_panic_indicator(text), Some("unreachable"));
    }

    #[test]
    fn find_panic_indicator_returns_none_for_clean_text() {
        let text = "Seaglass Pipeline Editor — 50 rows, 8 cols";
        assert_eq!(find_panic_indicator(text), None);
    }

    #[test]
    fn find_panic_indicator_returns_none_for_empty() {
        assert_eq!(find_panic_indicator(""), None);
    }

    #[test]
    fn pixel_diff_identical_images() {
        // Create a small 2x2 red PNG
        let png = make_test_png(TestImageSpec {
            width: 2,
            height: 2,
            rgba: [255, 0, 0, 255],
        });
        let result = pixel_diff(ImageComparison {
            baseline_png: &png,
            capture_png: &png,
        })
        .unwrap();
        assert_eq!(result.differing_pixels, 0);
        assert_eq!(result.total_pixels, 4);
    }

    #[test]
    fn pixel_diff_different_images() {
        let red = make_test_png(TestImageSpec {
            width: 2,
            height: 2,
            rgba: [255, 0, 0, 255],
        });
        let blue = make_test_png(TestImageSpec {
            width: 2,
            height: 2,
            rgba: [0, 0, 255, 255],
        });
        let result = pixel_diff(ImageComparison {
            baseline_png: &red,
            capture_png: &blue,
        })
        .unwrap();
        assert_eq!(result.differing_pixels, 4);
        assert_eq!(result.total_pixels, 4);
        assert!(!result.diff_image.is_empty());
    }

    #[test]
    fn pixel_diff_dimension_mismatch() {
        let small = make_test_png(TestImageSpec {
            width: 2,
            height: 2,
            rgba: [0, 0, 0, 255],
        });
        let big = make_test_png(TestImageSpec {
            width: 4,
            height: 4,
            rgba: [0, 0, 0, 255],
        });
        let err = pixel_diff(ImageComparison {
            baseline_png: &small,
            capture_png: &big,
        })
        .unwrap_err();
        assert!(matches!(err, AssertionError::DimensionMismatch { .. }));
    }

    #[test]
    fn pixel_diff_within_tolerance() {
        // Two colors that differ by 1 per channel — within tolerance
        let a = make_test_png(TestImageSpec {
            width: 1,
            height: 1,
            rgba: [100, 100, 100, 255],
        });
        let b = make_test_png(TestImageSpec {
            width: 1,
            height: 1,
            rgba: [101, 101, 101, 255],
        });
        let result = pixel_diff(ImageComparison {
            baseline_png: &a,
            capture_png: &b,
        })
        .unwrap();
        assert_eq!(result.differing_pixels, 0);
    }

    #[test]
    fn visual_metadata_accepts_region_report() {
        let metadata = region_metadata();

        let result = validate_visual_metadata(&metadata);

        assert!(result.is_ok());
    }

    #[test]
    fn visual_metadata_accepts_whole_page_rationale() {
        let metadata = VisualComparisonMetadata {
            capture_kind: VisualCaptureKind::WholePage {
                rationale: "the whole editor shell is the oracle",
            },
            ..region_metadata()
        };

        let result = validate_visual_metadata(&metadata);

        assert!(result.is_ok());
    }

    #[test]
    fn visual_diff_report_includes_review_metadata() {
        let report = VisualDiffReport {
            metadata: region_metadata(),
            differing_pixels: REGION_REPORT_DIFF_PIXELS,
            total_pixels: REGION_REPORT_TOTAL_PIXELS,
        };

        let rendered = render_visual_diff_report(&report).expect("metadata valid");

        assert!(rendered.contains("`region_data_table`"));
        assert!(rendered.contains("`visual_data_table_region`"));
        assert!(rendered.contains("data-testid=data-table"));
        assert!(rendered.contains("tests/visual/baselines/region_data_table.png"));
        assert!(rendered.contains("tests/visual/diffs/region_data_table_diff.png"));
    }

    #[test]
    fn visual_metadata_rejects_missing_source_test() {
        let metadata = VisualComparisonMetadata {
            source_test: "",
            ..region_metadata()
        };

        let diagnostics = validate_visual_metadata(&metadata).expect_err("source test required");

        assert!(diagnostics.iter().any(|diagnostic| matches!(
            diagnostic,
            VisualMetadataDiagnostic::MissingField {
                field: "source_test"
            }
        )));
    }

    #[test]
    fn visual_metadata_rejects_whole_page_without_rationale() {
        let metadata = VisualComparisonMetadata {
            capture_kind: VisualCaptureKind::WholePage { rationale: "" },
            ..region_metadata()
        };

        let diagnostics = validate_visual_metadata(&metadata).expect_err("rationale required");

        assert!(matches!(
            diagnostics.as_slice(),
            [VisualMetadataDiagnostic::MissingWholePageRationale]
        ));
    }

    #[test]
    fn visual_metadata_rejects_absent_diff_artifact() {
        let metadata = VisualComparisonMetadata {
            artifacts: VisualArtifactPaths {
                diff_path: "",
                ..region_metadata().artifacts
            },
            ..region_metadata()
        };

        let diagnostics = validate_visual_metadata(&metadata).expect_err("diff path required");

        assert!(matches!(
            diagnostics.as_slice(),
            [VisualMetadataDiagnostic::MissingDiffArtifact]
        ));
    }

    #[test]
    fn visual_metadata_rejects_invalid_threshold() {
        let metadata = VisualComparisonMetadata {
            pixel_threshold: OVERSIZED_PIXEL_THRESHOLD,
            ..region_metadata()
        };

        let diagnostics = validate_visual_metadata(&metadata).expect_err("threshold bounded");

        assert!(matches!(
            diagnostics.as_slice(),
            [VisualMetadataDiagnostic::InvalidThreshold { .. }]
        ));
    }

    #[test]
    fn visual_metadata_rejects_empty_region() {
        let metadata = VisualComparisonMetadata {
            capture_kind: VisualCaptureKind::Region {
                test_id: "data-table",
                rect: CropRect {
                    x: REGION_CROP_X,
                    y: REGION_CROP_Y,
                    width: EMPTY_REGION_WIDTH,
                    height: REGION_CROP_HEIGHT,
                },
            },
            ..region_metadata()
        };

        let diagnostics = validate_visual_metadata(&metadata).expect_err("region must have area");

        assert!(matches!(
            diagnostics.as_slice(),
            [VisualMetadataDiagnostic::EmptyRegion]
        ));
    }

    fn region_metadata() -> VisualComparisonMetadata<'static> {
        VisualComparisonMetadata {
            target_name: "region_data_table",
            source_test: "visual_data_table_region",
            capture_kind: VisualCaptureKind::Region {
                test_id: "data-table",
                rect: CropRect {
                    x: REGION_CROP_X,
                    y: REGION_CROP_Y,
                    width: REGION_CROP_WIDTH,
                    height: REGION_CROP_HEIGHT,
                },
            },
            viewport_config: "OMP browser viewport screenshot with e2e defaults",
            pixel_threshold: TEST_PIXEL_THRESHOLD,
            artifacts: VisualArtifactPaths {
                baseline_path: "tests/visual/baselines/region_data_table.png",
                capture_path: "tests/visual/captures/region_data_table.png",
                diff_path: "tests/visual/diffs/region_data_table_diff.png",
            },
        }
    }

    /// Helper: create a solid-color PNG in memory.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct TestImageSpec {
        width: u32,
        height: u32,
        rgba: [u8; 4],
    }

    fn make_test_png(spec: TestImageSpec) -> Vec<u8> {
        let mut img = image::RgbaImage::new(spec.width, spec.height);
        for pixel in img.pixels_mut() {
            *pixel = image::Rgba(spec.rgba);
        }
        let mut buf = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .unwrap();
        buf
    }
