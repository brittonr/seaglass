impl<D: crate::driver::BrowserDriver> WebTestHarness<D> {
    /// Capture a screenshot and diff against `config.baselines_dir/{name}.png`.
    ///
    /// Fails if pixel difference exceeds the supplied pixel threshold. Use this
    /// only for intentionally high-frequency canvases where anti-aliasing drift
    /// is known to exceed the suite default without changing user-visible state.
    pub async fn assert_visual_match_with_threshold(
        &self,
        name: &str,
        pixel_threshold: u32,
    ) -> Result<(), HarnessError> {
        let capture_path = self.capture_screenshot(name).await?;
        let capture_bytes = std::fs::read(&capture_path)?;

        let baseline_path = std::path::Path::new(&self.config.baselines_dir).join(format!("{name}.png"));
        if !baseline_path.exists() {
            return Err(HarnessError::BaselineNotFound(baseline_path));
        }
        let baseline_bytes = std::fs::read(&baseline_path)?;

        let result = crate::assertions::pixel_diff(crate::assertions::ImageComparison {
            baseline_png: &baseline_bytes,
            capture_png: &capture_bytes,
        })?;

        if result.differing_pixels > pixel_threshold {
            let diffs_dir = std::path::Path::new(&self.config.diffs_dir);
            std::fs::create_dir_all(diffs_dir)?;
            let diff_path = diffs_dir.join(format!("{name}{VISUAL_DIFF_SUFFIX}"));
            let report_path = diffs_dir.join(format!("{name}{VISUAL_REPORT_SUFFIX}"));
            std::fs::write(&diff_path, &result.diff_image)?;

            let viewport_config = self.visual_config_summary();
            let baseline_path_text = baseline_path.display().to_string();
            let capture_path_text = capture_path.display().to_string();
            let diff_path_text = diff_path.display().to_string();
            self.write_visual_diff_report(
                &report_path,
                crate::assertions::VisualComparisonMetadata {
                    target_name: name,
                    source_test: visual_source_test_name(name),
                    capture_kind: crate::assertions::VisualCaptureKind::WholePage {
                        rationale: visual_whole_page_rationale(name),
                    },
                    viewport_config: &viewport_config,
                    pixel_threshold,
                    artifacts: crate::assertions::VisualArtifactPaths {
                        baseline_path: &baseline_path_text,
                        capture_path: &capture_path_text,
                        diff_path: &diff_path_text,
                    },
                },
                &result,
            )?;

            tracing::info!(path = %diff_path.display(), report = %report_path.display(), diff_pixels = result.differing_pixels, threshold = pixel_threshold, "visual diff saved");
            return Err(HarnessError::VisualMismatch {
                name: name.to_owned(),
                diff_pixels: result.differing_pixels,
                threshold: pixel_threshold,
            });
        }

        Ok(())
    }

    // ── Visual capture normalization ─────────────────────────

    /// Prepare the page for a deterministic visual capture.
    ///
    /// 1. Waits for `document.fonts.ready` when available
    /// 2. Disables CSS animations, transitions, and caret blinking
    /// 3. Waits for an idle callback to let the page settle
    ///
    /// Replaces hand-tuned `tokio::time::sleep` calls before screenshots.
    pub async fn prepare_visual_capture(&self) -> Result<(), HarnessError> {
        // Wait for fonts to load
        let font_script = r#"(async () => {
            if (document.fonts && document.fonts.ready) {
                await document.fonts.ready;
            }
            return 'fonts_ready';
        })()"#;
        if let Err(error) = self.driver.exec_js(&self.tab, font_script).await {
            tracing::debug!(error = %error, "visual capture font wait skipped");
        }

        // Inject style to disable animations and caret
        let style_script = r#"(() => {
            if (!document.getElementById('__sg_visual_norm__')) {
                const style = document.createElement('style');
                style.id = '__sg_visual_norm__';
                style.textContent = `
                    *, *::before, *::after {
                        animation-duration: 0s !important;
                        animation-delay: 0s !important;
                        transition-duration: 0s !important;
                        transition-delay: 0s !important;
                    }
                    * { caret-color: transparent !important; }
                `;
                document.head.appendChild(style);
            }
            return 'injected';
        })()"#;
        self.driver.exec_js(&self.tab, style_script).await?;

        // Wait for idle
        if let Err(error) = self.wait_for_idle(crate::wait_profiles::VISUAL_CAPTURE_IDLE).await {
            tracing::debug!(error = %error, "visual capture idle wait skipped");
        }

        Ok(())
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    /// Capture a screenshot, crop to the bounding rect of a `data-testid` element,
    /// and diff against a region-specific baseline.
    ///
    /// The baseline file is `{baselines_dir}/{name}.png`.
    pub async fn assert_visual_region(
        &self,
        name: &str,
        test_id: &str,
    ) -> Result<(), HarnessError> {
        let rect = self.element_rect_by_test_id(test_id).await?;
        let full_png = self.driver.screenshot(&self.tab).await?;
        let crop_rect = crate::assertions::CropRect {
            x: rect.x.max(0) as u32,
            y: rect.y.max(0) as u32,
            width: rect.width,
            height: rect.height,
        };

        // Decode, crop, re-encode
        let cropped_png = crate::assertions::crop_png(&full_png, crop_rect)?;

        // Save capture
        let dir = std::path::Path::new(&self.config.captures_dir);
        std::fs::create_dir_all(dir)?;
        let capture_path = dir.join(format!("{name}.png"));
        std::fs::write(&capture_path, &cropped_png)?;

        // Diff against baseline
        let baseline_path = std::path::Path::new(&self.config.baselines_dir).join(format!("{name}.png"));
        if !baseline_path.exists() {
            return Err(HarnessError::BaselineNotFound(baseline_path));
        }
        let baseline_bytes = std::fs::read(&baseline_path)?;

        let result = crate::assertions::pixel_diff(crate::assertions::ImageComparison {
            baseline_png: &baseline_bytes,
            capture_png: &cropped_png,
        })?;

        if result.differing_pixels > self.config.pixel_threshold {
            let diffs_dir = std::path::Path::new(&self.config.diffs_dir);
            std::fs::create_dir_all(diffs_dir)?;
            let diff_path = diffs_dir.join(format!("{name}{VISUAL_DIFF_SUFFIX}"));
            let report_path = diffs_dir.join(format!("{name}{VISUAL_REPORT_SUFFIX}"));
            std::fs::write(&diff_path, &result.diff_image)?;

            let viewport_config = self.visual_config_summary();
            let baseline_path_text = baseline_path.display().to_string();
            let capture_path_text = capture_path.display().to_string();
            let diff_path_text = diff_path.display().to_string();
            self.write_visual_diff_report(
                &report_path,
                crate::assertions::VisualComparisonMetadata {
                    target_name: name,
                    source_test: visual_source_test_name(name),
                    capture_kind: crate::assertions::VisualCaptureKind::Region {
                        test_id,
                        rect: crop_rect,
                    },
                    viewport_config: &viewport_config,
                    pixel_threshold: self.config.pixel_threshold,
                    artifacts: crate::assertions::VisualArtifactPaths {
                        baseline_path: &baseline_path_text,
                        capture_path: &capture_path_text,
                        diff_path: &diff_path_text,
                    },
                },
                &result,
            )?;

            return Err(HarnessError::VisualMismatch {
                name: name.to_owned(),
                diff_pixels: result.differing_pixels,
                threshold: self.config.pixel_threshold,
            });
        }

        Ok(())
    }

    // ── Lifecycle + accessors ───────────────────────────────────

    /// Close the browser tab and consume the harness.
    ///
    /// Call this at the end of each test to prevent tab leaks.
    pub async fn teardown(mut self) -> Result<(), HarnessError> {
        self.teardown_called = true;
        self.driver.close_tab(&self.tab).await?;
        Ok(())
    }

    }
