/// Upload an in-memory text file through a file input identified by `data-testid`.
pub async fn upload_text_file_to_input<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    upload: TextFileUpload<'_>,
) -> Result<(), crate::harness::HarnessError> {
    debug_assert!(!upload.input_test_id.trim().is_empty());
    debug_assert!(!upload.file_name.trim().is_empty());
    debug_assert!(!upload.mime_type.trim().is_empty());

    let input_json = serde_json::to_string(upload.input_test_id).unwrap_or_default();
    let file_json = serde_json::to_string(upload.file_name).unwrap_or_default();
    let mime_json = serde_json::to_string(upload.mime_type).unwrap_or_default();
    let contents_json = serde_json::to_string(upload.contents).unwrap_or_default();
    let script = format!(
        r#"(() => {{
            const input = document.querySelector('[data-testid=' + {input_json} + ']');
            if (!input) return 'missing';
            const transfer = new DataTransfer();
            const file = new File([{contents_json}], {file_json}, {{ type: {mime_json} }});
            transfer.items.add(file);
            input.files = transfer.files;
            input.dispatchEvent(new Event('change', {{ bubbles: true }}));
            return 'ok';
        }})()"#
    );
    let result = harness.driver().exec_js(harness.tab(), &script).await?;
    if result != "ok" {
        return Err(crate::harness::HarnessError::ElementNotFound {
            selector: "[data-testid]".to_owned(),
            text: upload.input_test_id.to_owned(),
        });
    }
    Ok(())
}

/// Connect two flow nodes by DOM order through visible port clicks.
pub async fn connect_flow_nodes<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    target: FlowConnectionTarget,
) -> Result<(), crate::harness::HarnessError> {
    debug_assert_ne!(target.source_index, target.target_index);
    debug_assert!(target.source_index < usize::MAX);
    debug_assert!(target.target_index < usize::MAX);

    let source_index = target.source_index;
    let target_index = target.target_index;
    let script = format!(
        r#"(() => {{
            const nodes = Array.from(document.querySelectorAll('[data-testid^="flow-node-"]'))
                .filter((node) => node.getClientRects().length > 0);
            if (nodes.length < {FLOW_CONNECTION_NODE_COUNT}) {{
                return JSON.stringify({{ found: false, reason: 'not enough nodes' }});
            }}
            if (nodes.length <= Math.max({source_index}, {target_index})) {{
                return JSON.stringify({{ found: false, reason: 'node index out of range' }});
            }}
            const output = nodes[{source_index}].querySelector('[data-testid="output-port-matched"]');
            const input = nodes[{target_index}].querySelector('.port-input');
            if (!output || !input) {{
                return JSON.stringify({{ found: false, reason: 'port missing' }});
            }}
            const CENTER_FACTOR = 0.5;
            const center = (el) => {{
                const rect = el.getBoundingClientRect();
                return {{
                    x: Math.round(rect.x + rect.width * CENTER_FACTOR),
                    y: Math.round(rect.y + rect.height * CENTER_FACTOR),
                }};
            }};
            return JSON.stringify({{ found: true, output: center(output), input: center(input) }});
        }})()"#
    );

    let coords = harness.driver().exec_js(harness.tab(), &script).await?;
    let parsed: serde_json::Value = serde_json::from_str(&coords).map_err(|error| {
        crate::harness::HarnessError::Driver(crate::driver::DriverError::Other(format!(
            "flow connection coord parse failed: {error}"
        )))
    })?;
    if parsed["found"].as_bool() != Some(true) {
        let reason = parsed["reason"].as_str().unwrap_or("unknown");
        return Err(crate::harness::HarnessError::Driver(crate::driver::DriverError::Other(
            format!("flow connection target not found: {reason}"),
        )));
    }

    let (output_x, output_y) = parse_nested_xy_coords(NestedCoordinateParseTarget {
        parsed: &parsed,
        field: "output",
        context: "output coord parse",
    })?;
    let (input_x, input_y) = parse_nested_xy_coords(NestedCoordinateParseTarget {
        parsed: &parsed,
        field: "input",
        context: "input coord parse",
    })?;
    harness
        .driver()
        .click(harness.tab(), output_x, output_y)
        .await?;
    harness
        .driver()
        .click(harness.tab(), input_x, input_y)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests;
