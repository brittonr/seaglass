//! Explicit direct-child XML table mapping, not XPath or arbitrary flattening.

use std::collections::{BTreeMap, BTreeSet};
use polars::prelude::*;
use quick_xml::events::Event;

use super::GeneratedXmlError;

const MAX_XML_BYTES: usize = 16 * 1_048_576;
const MAX_ROWS: usize = 100_000;
const MAX_COLUMNS: usize = 256;
const MAX_CELLS: usize = 1_000_000;
const MAX_CELL_BYTES: usize = 1_048_576;
const MAX_DEPTH: usize = 32;

fn invalid(reason: impl Into<String>) -> GeneratedXmlError {
    GeneratedXmlError::Mapped(reason.into())
}

fn selector_segments(path: &str) -> Result<Vec<&str>, GeneratedXmlError> {
    if !path.starts_with('/') || path.len() > 1024 {
        return Err(invalid("XML row selector must be an absolute slash-separated element path"));
    }
    let segments: Vec<_> = path[1..].split('/').collect();
    if segments.len() < 2 || segments.len() > MAX_DEPTH || segments.iter().any(|segment| {
        let mut bytes = segment.bytes();
        !bytes.next().is_some_and(|first| first.is_ascii_alphabetic() || first == b'_')
            || !bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    }) {
        return Err(invalid("XML row selector only allows simple element names and requires root/row"));
    }
    Ok(segments)
}

/// Import simple XML rows by absolute `/root/.../row` path and explicit
/// `output_column -> direct_child_element` mappings. No namespaces, attributes,
/// DTDs, external entities, mixed content or nested cell elements are accepted.
/// Missing mapped children become null; duplicate children fail closed.
/// Empty element names are rejected as import errors.
/// Element depth is limited to 32, counting the root as one, for paired and self-closing elements.
/// The same limit applies to ignored metadata outside selected rows.
/// Nullable-string iterators borrow parsed cell buffers directly while Polars builds owned columns.
/// Completed row keys reuse validated opening names moved from the parser stack.
/// Mapping validation, empty selected rows and ignored empty elements borrow names without allocating.
/// Closing tags match validated opening names byte-for-byte without allocating name strings.
/// Within selected rows and outside the root, formatting whitespace is limited
/// to XML 1.0 space, tab, CR, and LF; cell contents are not trimmed.
/// Outside the root it must be literal whitespace; character references are rejected.
/// Literal CR and CRLF normalize to LF before references are decoded; referenced CRs remain data.
/// Cell and ignored external text must contain only XML 1.0 characters, including decoded references.
/// Comments containing `--` or ending in `-` return [`GeneratedXmlError::Parse`].
/// Comment text must contain only XML 1.0 characters; references in comments remain literal.
/// XML declarations are allowed only at document start, after an optional UTF-8 BOM.
/// Declarations require a quoted `1.<digits>` version, then optional encoding and standalone fields.
/// Encoding names follow XML syntax; standalone is `yes` or `no`. Duplicate/unknown fields are rejected.
/// Literal `]]>` in character data, including metadata, returns [`GeneratedXmlError::Parse`].
/// References and comment-separated text can still yield `]]>` cell values.
pub fn read_mapped_xml_to_dataframe(
    xml: &str,
    row_path: &str,
    column_paths: &BTreeMap<String, String>,
) -> Result<DataFrame, GeneratedXmlError> {
    // The shared XML helpers report `UnsupportedShape`, whose text claims only generated
    // datasets are supported. A mapped read is supported, so restate every shape failure as a
    // mapping failure instead of sending the caller after a generated file.
    read_mapped_xml_to_dataframe_inner(xml, row_path, column_paths).map_err(|error| match error {
        GeneratedXmlError::UnsupportedShape(reason) => GeneratedXmlError::Mapped(reason),
        other => other,
    })
}

struct MappedXmlSelectors<'r, 'c> {
    row_segments: Vec<&'r str>,
    names: BTreeSet<&'c str>,
}

fn validate_mapped_xml_selectors_inner<'r, 'c>(
    row_path: &'r str,
    column_paths: &'c BTreeMap<String, String>,
) -> Result<MappedXmlSelectors<'r, 'c>, GeneratedXmlError> {
    if column_paths.is_empty() || column_paths.len() > MAX_COLUMNS {
        return Err(invalid("XML mapping size/column budget exceeded"));
    }
    let row_segments = selector_segments(row_path)?;
    let mut names = BTreeSet::new();
    for (name, path) in column_paths {
        if name.is_empty() || name.len() > 256 || path.is_empty() || path.contains('/') || path.contains(':')
            || !names.insert(path.as_str())
        {
            return Err(invalid("XML columns require unique direct-child element names"));
        }
        super::model::element_name(path.as_bytes())?;
    }
    Ok(MappedXmlSelectors { row_segments, names })
}

/// Validate the static shape of an explicit XML mapping without reading a document:
/// an absolute `/root/.../row` element path and 1..=256 unique direct-child column
/// element names.
pub fn validate_mapped_xml_selectors(
    row_path: &str,
    column_paths: &BTreeMap<String, String>,
) -> Result<(), String> {
    validate_mapped_xml_selectors_inner(row_path, column_paths)
        .map(|_segments| ())
        .map_err(|error| error.to_string())
}

fn read_mapped_xml_to_dataframe_inner(
    xml: &str,
    row_path: &str,
    column_paths: &BTreeMap<String, String>,
) -> Result<DataFrame, GeneratedXmlError> {
    if xml.len() > MAX_XML_BYTES {
        return Err(invalid("XML mapping size/column budget exceeded"));
    }
    let MappedXmlSelectors { row_segments, names } =
        validate_mapped_xml_selectors_inner(row_path, column_paths)?;
    let mut reader = quick_xml::Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    reader.config_mut().check_comments = true;
    let mut stack: Vec<String> = Vec::new();
    let mut rows: Vec<BTreeMap<String, Option<String>>> = Vec::new();
    let mut current_row: Option<BTreeMap<String, Option<String>>> = None;
    let mut current_cell: Option<String> = None;
    let mut found_root = false;
    let mut found_row = false;
    let mut event_count = 0usize;
    loop {
        event_count += 1;
        if event_count > xml.len().saturating_add(1) {
            return Err(invalid("XML event budget exceeded"));
        }
        match reader.read_event() {
            Ok(Event::Start(event)) => {
                let qualified_name = event.name();
                let name = super::model::element_name(qualified_name.as_ref())?;
                if event.attributes().with_checks(true).next().is_some() || name.contains(':') {
                    return Err(invalid("XML attributes and namespaces are not supported"));
                }
                if stack.len() >= MAX_DEPTH { return Err(invalid("XML depth budget exceeded")); }
                if stack.is_empty() {
                    if found_root { return Err(invalid("XML must contain exactly one root")); }
                    found_root = true;
                }
                if stack.iter().map(String::as_str).chain(std::iter::once(name)).eq(row_segments.iter().copied()) {
                    found_row = true;
                    current_row = Some(BTreeMap::new());
                } else if let Some(row) = &current_row {
                    if stack.len() != row_segments.len() || current_cell.is_some() || !names.contains(name) || row.contains_key(name) {
                        return Err(invalid("XML row contains nested, duplicate or unmapped content"));
                    }
                    current_cell = Some(String::new());
                }
                stack.push(name.to_string());
            }
            Ok(Event::Empty(event)) => {
                let qualified_name = event.name();
                let name = super::model::element_name(qualified_name.as_ref())?;
                if event.attributes().with_checks(true).next().is_some() || name.contains(':') {
                    return Err(invalid("XML attributes and namespaces are not supported"));
                }
                if stack.len() >= MAX_DEPTH { return Err(invalid("XML depth budget exceeded")); }
                if stack.is_empty() {
                    return Err(invalid("XML must contain one nonempty root"));
                }
                if let Some(row) = &mut current_row {
                    if current_cell.is_some() || stack.len() != row_segments.len() || !names.contains(name) || row.insert(name.to_string(), Some(String::new())).is_some() {
                        return Err(invalid("XML row contains nested, duplicate or unmapped content"));
                    }
                } else if stack.iter().map(String::as_str).chain(std::iter::once(name)).eq(row_segments.iter().copied()) {
                    found_row = true;
                    rows.push(BTreeMap::new());
                }
            }
            Ok(Event::Text(text)) => {
                super::model::reject_raw_cdata_terminator(text.as_ref())?;
                if stack.is_empty() {
                    if !super::model::is_xml_whitespace(text.as_ref()) {
                        return Err(invalid("XML mixed or trailing content is not supported"));
                    }
                } else if let Some(cell) = &mut current_cell {
                    super::model::append_xml_text(cell, text, MAX_CELL_BYTES)?;
                } else {
                    let value = text.unescape().map_err(|error| GeneratedXmlError::Parse(error.to_string()))?;
                    if current_row.is_some() {
                        if !super::model::is_xml_whitespace(value.as_bytes()) {
                            return Err(invalid("XML mixed or trailing content is not supported"));
                        }
                    } else {
                        super::model::validate_xml_text(value.as_ref())?;
                    }
                }
            }
            Ok(Event::End(event)) => {
                // Matching a validated opening name also validates the closing name.
                let name = stack.pop()
                    .filter(|open| open.as_bytes() == event.name().as_ref())
                    .ok_or_else(|| invalid("XML mismatched closing element"))?;
                if stack.len() == row_segments.len() && current_row.is_some() {
                    let value = current_cell.take().ok_or_else(|| invalid("XML cell closure without a cell"))?;
                    current_row.as_mut().ok_or_else(|| invalid("XML cell closure outside row"))?.insert(name, Some(value));
                } else if stack.len() + 1 == row_segments.len() && current_row.is_some() {
                    rows.push(current_row.take().ok_or_else(|| invalid("XML row closure without row"))?);
                }
            }
            Ok(Event::Decl(_)) if event_count != 1 => {
                return Err(GeneratedXmlError::Parse(
                    "XML declaration must be at the start of the document".to_string(),
                ));
            }
            Ok(Event::Decl(declaration)) => super::model::validate_xml_declaration(&declaration)?,
            Ok(Event::Comment(comment)) => super::model::validate_xml_comment(comment.as_ref())?,
            Ok(Event::Eof) => break,
            Ok(Event::DocType(_)) | Ok(Event::PI(_)) | Ok(Event::CData(_)) => {
                return Err(invalid("XML DTDs, entities, PI and CDATA are not supported"));
            }
            Err(error) => return Err(GeneratedXmlError::Parse(error.to_string())),
        }
        if rows.len() > MAX_ROWS || rows.len().saturating_mul(column_paths.len()) > MAX_CELLS {
            return Err(invalid("XML row/cell budget exceeded"));
        }
    }
    if !found_root || !found_row || !stack.is_empty() || current_row.is_some() {
        return Err(invalid("XML row path did not match a complete document"));
    }
    let columns = column_paths.iter().map(|(output, element)| {
        let values = rows.iter().map(|row| row.get(element).and_then(Option::as_deref));
        Column::from(StringChunked::from_iter_options(output.as_str().into(), values).into_series())
    }).collect();
    DataFrame::new(rows.len(), columns).map_err(|error| GeneratedXmlError::DataFrame(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapped_xml_rejects_empty_element_names() {
        let columns = BTreeMap::from([("name".into(), "label".into())]);
        for name in ["", " ", "\t", "\r", "\n", " \t\r\n", " label"] {
            for ending in [">", "/>"] {
                let tag = format!("<{name}{ending}");
                for xml in [
                    format!("{tag}<records><entry><label>Ada</label></entry></records>"),
                    format!("<records><metadata>{tag}</metadata><entry><label>Ada</label></entry></records>"),
                    format!("<records><entry>{tag}<label>Ada</label></entry></records>"),
                    format!("<records><entry><label>Ada</label></entry></records>{tag}"),
                ] {
                    read_mapped_xml_to_dataframe(&xml, "/records/entry", &columns)
                        .expect_err("nameless elements must return an import error");
                }
            }
        }
    }

    #[test]
    fn maps_non_generated_external_rows_without_flattening() {
        let columns = BTreeMap::from([("name".into(), "label".into()), ("amount".into(), "value".into())]);
        let frame = read_mapped_xml_to_dataframe("<records><items><entry><label>Ada</label><value>42</value></entry><entry><label>Grace</label></entry></items></records>", "/records/items/entry", &columns).unwrap();
        assert_eq!(frame.height(), 2);
        assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some("Ada"));
        assert_eq!(frame.column("amount").unwrap().str().unwrap().get(1), None);
    }

    #[test]
    fn mapped_xml_retains_owned_structural_named_cells_across_rows() {
        let columns = BTreeMap::from([
            ("a_row".into(), "entry".into()),
            ("b_root".into(), "records".into()),
            ("c_branch".into(), "items".into()),
            ("d_metadata".into(), "metadata".into()),
        ]);
        let xml = String::from(r#"<records><metadata><entry>not selected</entry></metadata><items><entry><entry>é&amp;&#13;🦀</entry><records></records><items/><metadata>first</metadata></entry><entry/><entry><entry/><records>last</records><metadata></metadata></entry></items></records>"#);
        let frame = read_mapped_xml_to_dataframe(&xml, "/records/items/entry", &columns)
            .expect("column names may match ancestor and row names");
        drop(xml);
        drop(columns);
        assert_eq!(frame.height(), 3);
        assert_eq!(frame.columns().iter().map(|column| column.name().as_str()).collect::<Vec<_>>(), ["a_row", "b_root", "c_branch", "d_metadata"]);
        for (column, expected) in [
            ("a_row", [Some("é&\r🦀"), None, Some("")]),
            ("b_root", [Some(""), None, Some("last")]),
            ("c_branch", [Some(""), None, None]),
            ("d_metadata", [Some("first"), None, Some("")]),
        ] {
            let values = frame.column(column).unwrap().str().unwrap();
            for (row, value) in expected.into_iter().enumerate() {
                assert_eq!(values.get(row), value);
            }
        }
    }

    #[test]
    fn mapped_xml_enforces_depth_limit_for_paired_and_self_closing_cells() {
        let columns = BTreeMap::from([("name".into(), "label".into())]);
        for row_depth in [MAX_DEPTH - 1, MAX_DEPTH] {
            let layers = row_depth - 2;
            let row_path = format!("/records{}/entry", "/level".repeat(layers));
            for cell in ["<label></label>", "<label/>"] {
                let xml = format!("<records>{}<entry>{cell}</entry>{}</records>", "<level>".repeat(layers), "</level>".repeat(layers));
                let result = read_mapped_xml_to_dataframe(&xml, &row_path, &columns);
                if row_depth < MAX_DEPTH {
                    let frame = result.expect("both empty-cell forms fit at the depth limit");
                    assert_eq!(frame.height(), 1);
                    assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some(""));
                } else {
                    assert!(matches!(result, Err(GeneratedXmlError::Mapped(_))), "accepted a cell beyond the depth limit: {cell}");
                }
            }
        }
    }

    #[test]
    fn mapped_xml_enforces_depth_limit_for_ignored_metadata() {
        let columns = BTreeMap::from([
            ("name".into(), "label".into()),
            ("empty".into(), "empty".into()),
            ("null".into(), "missing".into()),
        ]);
        for leaf_depth in [MAX_DEPTH, MAX_DEPTH + 1] {
            let layers = leaf_depth - 2;
            for leaf in ["<leaf></leaf>", "<leaf/>"] {
                let xml = format!("<records>{}{leaf}{}<entry><label>é&amp;&#13;🦀</label><empty/></entry><entry/></records>", "<level>".repeat(layers), "</level>".repeat(layers));
                let result = read_mapped_xml_to_dataframe(&xml, "/records/entry", &columns);
                if leaf_depth <= MAX_DEPTH {
                    let frame = result.expect("ignored metadata can reach the depth limit");
                    assert_eq!(frame.height(), 2);
                    for (column, expected) in [
                        ("name", [Some("é&\r🦀"), None]),
                        ("empty", [Some(""), None]),
                        ("null", [None, None]),
                    ] {
                        let values = frame.column(column).unwrap().str().unwrap();
                        assert_eq!([values.get(0), values.get(1)], expected);
                    }
                } else {
                    assert!(matches!(result, Err(GeneratedXmlError::Mapped(_))), "accepted metadata beyond the depth limit: {leaf}");
                }
            }
        }
    }

    #[test]
    fn explicit_rows_ignore_unrelated_external_metadata_not_row_content() {
        let columns = BTreeMap::from([("name".into(), "label".into())]);
        let frame = read_mapped_xml_to_dataframe(
            "<records><metadata><description>Not a row</description></metadata><items><entry><label>Ada</label></entry></items></records>",
            "/records/items/entry", &columns,
        ).unwrap();
        assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some("Ada"));
        assert!(read_mapped_xml_to_dataframe(
            "<records><items><entry><label>Ada</label><unknown>lost</unknown></entry></items></records>",
            "/records/items/entry", &columns,
        ).is_err());
    }

    #[test]
    fn mapped_xml_rejects_invalid_ignored_text() {
        let columns = BTreeMap::from([("name".into(), "label".into())]);
        for (text, character) in [
            ("\0", '\0'),
            ("\u{b}", '\u{b}'),
            ("\u{ffff}", '\u{ffff}'),
            ("&#8;", '\u{8}'),
            ("&#xC;", '\u{c}'),
            ("&#65534;", '\u{fffe}'),
        ] {
            let xml = format!("<records><metadata><description>é&amp;\r{text}after</description></metadata><entry><label>Ada</label></entry></records>");
            let error = read_mapped_xml_to_dataframe(&xml, "/records/entry", &columns)
                .expect_err("ignored external text must still contain only XML characters");
            assert!(matches!(error, GeneratedXmlError::InvalidCharacter { character: rejected } if rejected == character));
        }
    }

    #[test]
    fn mapped_xml_ignores_legal_metadata_without_changing_cells() {
        let columns = BTreeMap::from([
            ("name".into(), "label".into()),
            ("empty".into(), "empty".into()),
            ("null".into(), "missing".into()),
        ]);
        let metadata = "\t\r\n\u{7f}\u{85}\u{a0}\u{d7ff}\u{e000}\u{fdd0}\u{fffd}\u{10000}\u{1fffe}\u{10ffff} &amp;#0; &#13; &#x85;";
        let xml = format!("<records><metadata><description>{metadata}</description></metadata><entry><label> é&amp;&#13;🦀 </label><empty></empty></entry></records>");
        let frame = read_mapped_xml_to_dataframe(&xml, "/records/entry", &columns)
            .expect("legal metadata must remain ignorable");
        assert_eq!(frame.columns().iter().map(|column| column.name().as_str()).collect::<Vec<_>>(), ["empty", "name", "null"]);
        assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some(" é&\r🦀 "));
        assert_eq!(frame.column("empty").unwrap().str().unwrap().get(0), Some(""));
        assert_eq!(frame.column("null").unwrap().str().unwrap().get(0), None);
    }

    #[test]
    fn rejects_doctype_nested_and_unmapped_content() {
        let columns = BTreeMap::from([("name".into(), "label".into())]);
        for xml in ["<!DOCTYPE records [<!ENTITY x SYSTEM 'file:///etc/passwd'>]><records><entry><label>&x;</label></entry></records>", "<records><entry><label><nested/></label></entry></records>", "<records><entry><label>Ada</label><unknown>lost</unknown></entry></records>"] {
            assert!(read_mapped_xml_to_dataframe(xml, "/records/entry", &columns).is_err());
        }
    }

    #[test]
    fn mapped_xml_rejects_declarations_after_the_first_event() {
        let columns = BTreeMap::from([("name".into(), "label".into())]);
        for xml in [
            r#"<?xml version="1.0"?><?xml version="1.0"?><records><entry><label>Ada</label></entry></records>"#,
            r#" <?xml version="1.0"?><records><entry><label>Ada</label></entry></records>"#,
            r#"<!--header--><?xml version="1.0"?><records><entry><label>Ada</label></entry></records>"#,
            r#"<records><entry><label>A<?xml version="1.0"?>da</label></entry></records>"#,
        ] {
            let error = read_mapped_xml_to_dataframe(xml, "/records/entry", &columns)
                .expect_err("XML declarations are only allowed at the document start");
            assert!(matches!(error, GeneratedXmlError::Parse(_)));
        }
    }

    #[test]
    fn mapped_xml_rejects_malformed_leading_declarations() {
        let columns = BTreeMap::from([("name".into(), "label".into())]);
        for declaration in [
            "<?xml?>", "<?xml version=''?>", "<?xml standalone='yes'?>",
            "<?xml version='1.'?>", "<?xml version='01.0'?>", "<?xml version='1.0x'?>",
            "<?xml version='1.0' encoding='UTF-8' encoding='UTF-8'?>",
            "<?xml version='1.0' standalone='yes' standalone='no'?>",
            "<?xml version='1.0' standalone='YES'?>", "<?xml version='1.0' encoding=''?>",
            "<?xml version='1.0' encoding='UTF 8'?>", "<?xml version='1.0' encoding='UTF/8'?>",
            "<?xml version='1.0'standalone='no'?>", "<?xml version='1.0'\u{b}encoding='UTF-8'?>",
        ] {
            let xml = format!("{declaration}<records><entry><label>Ada</label></entry></records>");
            assert!(matches!(read_mapped_xml_to_dataframe(&xml, "/records/entry", &columns), Err(GeneratedXmlError::Parse(_))), "accepted declaration {declaration:?}");
        }
    }

    #[test]
    fn mapped_xml_preserves_valid_declaration_fields() {
        let columns = BTreeMap::from([("name".into(), "label".into()), ("empty".into(), "empty".into()), ("null".into(), "missing".into())]);
        for declaration in ["", "<?xml version='1.0'?>", "<?xml version=\"1.0\" standalone='no'?>", "<?xml version='1.0' encoding=\"utf-8\"?>", "<?xml\r\nversion \t= \"1.0\"\nencoding = 'UTF-8'\tstandalone = \"yes\" \r\n?>"] {
            let xml = format!("\u{feff}{declaration}<records><entry><label>é&amp;&#13;🦀</label><empty></empty></entry></records>");
            let frame = read_mapped_xml_to_dataframe(&xml, "/records/entry", &columns).expect("valid declarations should import");
            assert_eq!(frame.columns().iter().map(|column| column.name().as_str()).collect::<Vec<_>>(), ["empty", "name", "null"]);
            assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some("é&\r🦀"));
            assert_eq!(frame.column("empty").unwrap().str().unwrap().get(0), Some(""));
            assert_eq!(frame.column("null").unwrap().str().unwrap().get(0), None);
        }
    }

    #[test]
    fn mapped_xml_preserves_bom_declarations_and_literal_declaration_text() {
        let columns = BTreeMap::from([("name".into(), "label".into())]);
        let xml = "\u{feff}<?xml version=\"1.0\"?><!--<?xml version=\"1.0\"?>--><records><entry><label>&lt;?xml version=\"1.0\"?&gt;</label></entry></records>";
        let frame = read_mapped_xml_to_dataframe(xml, "/records/entry", &columns)
            .expect("leading declarations and UTF-8 BOMs should import");

        assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some("<?xml version=\"1.0\"?>"));
    }

    #[test]
    fn mapped_xml_rejects_literal_cdata_terminators_in_character_data() {
        let columns = BTreeMap::from([("name".into(), "label".into())]);
        for xml in [
            "<records><metadata><description>é]]>🦀</description></metadata><entry><label>Ada</label></entry></records>",
            "<records><entry><label>A&amp;]]>B</label></entry></records>",
        ] {
            let error = read_mapped_xml_to_dataframe(xml, "/records/entry", &columns)
                .expect_err("literal CDATA terminators must fail before character data is discarded or decoded");
            assert!(matches!(error, GeneratedXmlError::Parse(_)));
        }
    }

    #[test]
    fn mapped_xml_preserves_escaped_and_comment_separated_cdata_terminators() {
        let columns = BTreeMap::from([
            ("name".into(), "label".into()),
            ("empty".into(), "empty".into()),
            ("null".into(), "missing".into()),
        ]);
        for (cell, expected) in [
            ("]]&gt;", "]]>"),
            ("]&#93;>", "]]>"),
            ("&#x5D;]>", "]]>"),
            ("]]<!--]]>-->>", "]]>"),
            ("]<!--gap-->]>", "]]>"),
            ("x]>y", "x]>y"),
        ] {
            let xml = format!("<records><metadata><!--]]>--></metadata><entry><label>{cell}</label><empty></empty></entry></records>");
            let frame = read_mapped_xml_to_dataframe(&xml, "/records/entry", &columns)
                .expect("escaped and comment-separated terminators are valid XML character data");
            assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some(expected));
            assert_eq!(frame.column("empty").unwrap().str().unwrap().get(0), Some(""));
            assert_eq!(frame.column("null").unwrap().str().unwrap().get(0), None);
        }
    }

    #[test]
    fn mapped_xml_rejects_malformed_comments_in_metadata_and_cells() {
        let columns = BTreeMap::from([("name".into(), "label".into())]);
        for xml in [
            "<records><metadata><!--bad--comment--></metadata><entry><label>Ada</label></entry></records>",
            "<records><entry><label>A<!--bad--->da</label></entry></records>",
        ] {
            let error = read_mapped_xml_to_dataframe(xml, "/records/entry", &columns)
                .expect_err("malformed comments must not be silently discarded");
            assert!(matches!(error, GeneratedXmlError::Parse(_)));
        }
    }

    #[test]
    fn mapped_xml_rejects_invalid_characters_in_comments() {
        let columns = BTreeMap::from([("name".into(), "label".into())]);
        for character in ['\0', '\u{b}', '\u{fffe}', '\u{ffff}'] {
            let comment = format!("<!--é{character}🦀-->");
            for xml in [
                format!("{comment}<records><entry><label>Ada</label></entry></records>"),
                format!("<records><metadata>{comment}</metadata><entry><label>Ada</label></entry></records>"),
                format!("<records>{comment}<entry><label>Ada</label></entry></records>"),
                format!("<records><entry>{comment}<label>Ada</label></entry></records>"),
                format!("<records><entry><label>A{comment}da</label></entry></records>"),
                format!("<records><entry><label>Ada</label></entry></records>{comment}"),
            ] {
                let error = read_mapped_xml_to_dataframe(&xml, "/records/entry", &columns)
                    .expect_err("ignored comments must still contain only XML characters");
                assert!(matches!(error, GeneratedXmlError::InvalidCharacter { character: rejected } if rejected == character));
            }
        }
    }

    #[test]
    fn mapped_xml_preserves_literal_references_and_unicode_in_comments() {
        let columns = BTreeMap::from([
            ("name".into(), "label".into()),
            ("empty".into(), "empty".into()),
            ("null".into(), "missing".into()),
        ]);
        let text = "&unknown; &#0; &#xFFFF; & < > ]]> \t\r\n\u{7f}\u{85}\u{d7ff}\u{e000}\u{fdd0}\u{fffd}\u{10000}\u{1fffe}\u{10ffff}";
        let comment = format!("<!--{text}-->");
        let xml = format!("\u{feff}<?xml version='1.0'?>{comment}<records><metadata>{comment}</metadata><entry>{comment}<label>é{comment}&amp;&#13;🦀</label><empty>{comment}</empty></entry></records>{comment}");
        let frame = read_mapped_xml_to_dataframe(&xml, "/records/entry", &columns)
            .expect("comments contain literal text, not expanded references");
        assert_eq!(frame.columns().iter().map(|column| column.name().as_str()).collect::<Vec<_>>(), ["empty", "name", "null"]);
        assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some("é&\r🦀"));
        assert_eq!(frame.column("empty").unwrap().str().unwrap().get(0), Some(""));
        assert_eq!(frame.column("null").unwrap().str().unwrap().get(0), None);
    }

    #[test]
    fn mapped_xml_rejects_character_references_outside_the_root() {
        let columns = BTreeMap::from([("name".into(), "label".into())]);
        let document = "<records><entry><label>Ada</label></entry></records>";
        for xml in [
            format!("&#32;{document}"),
            format!("{document}&#x9;"),
            format!("<?xml version=\"1.0\"?> <!--header-->&#13;{document}"),
            format!("{document}<!--footer-->&#xA;"),
        ] {
            let error = read_mapped_xml_to_dataframe(&xml, "/records/entry", &columns)
                .expect_err("document formatting must be literal XML whitespace, not decoded references");
            assert!(matches!(error, GeneratedXmlError::Mapped(_)));
        }
    }

    #[test]
    fn mapped_xml_preserves_literal_document_whitespace_and_in_root_references() {
        let columns = BTreeMap::from([
            ("name".into(), "label".into()),
            ("empty".into(), "empty".into()),
            ("null".into(), "missing".into()),
        ]);
        let xml = "\u{feff}<?xml version=\"1.0\"?> \t\r\n<!--&#32;--><records>&#32;<entry>&#9;<label>&#9;é&amp;&#13;🦀&#32;</label><empty></empty></entry>&#10;</records> \t\r\n<!--&#13;-->";
        let frame = read_mapped_xml_to_dataframe(xml, "/records/entry", &columns)
            .expect("literal document whitespace and references inside the root are valid XML");
        assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some("\té&\r🦀 "));
        assert_eq!(frame.column("empty").unwrap().str().unwrap().get(0), Some(""));
        assert_eq!(frame.column("null").unwrap().str().unwrap().get(0), None);
    }

    #[test]
    fn mapped_xml_rejects_non_xml_structural_whitespace() {
        let columns = BTreeMap::from([("name".into(), "label".into())]);
        for xml in [
            "<records><entry>\u{a0}<label>Ada</label></entry></records>",
            "<records><entry><label>Ada</label></entry></records>\u{c}",
        ] {
            let error = read_mapped_xml_to_dataframe(xml, "/records/entry", &columns)
                .expect_err("non-XML whitespace is mixed or trailing content");
            assert!(matches!(error, GeneratedXmlError::Mapped(_)));
        }
    }

    #[test]
    fn mapped_xml_preserves_xml_formatting_and_unicode_cell_whitespace() {
        let columns = BTreeMap::from([("name".into(), "label".into())]);
        let value = "\u{85}\u{a0}\u{2003}\u{2028}";
        let xml = format!(
            " \t\r\n<records>\n<entry>\t<label>{value}</label>\r</entry>\n</records> \t\r\n"
        );

        let frame = read_mapped_xml_to_dataframe(&xml, "/records/entry", &columns)
            .expect("XML formatting whitespace should import");

        assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some(value));
    }

    #[test]
    fn mapped_xml_normalizes_literal_newlines_before_decoding_references() {
        let columns = BTreeMap::from([("name".into(), "label".into())]);
        let xml = "<records><entry><label> \rAda\r\n&amp;&#13;\n&#xD;\r&#10;🦀\r<!--gap-->\nend\r &amp;#13;</label></entry></records>";
        let frame = read_mapped_xml_to_dataframe(xml, "/records/entry", &columns)
            .expect("XML text should import");

        assert_eq!(
            frame.column("name").unwrap().str().unwrap().get(0),
            Some(" \nAda\n&\r\n\r\n\n🦀\n\nend\n &#13;")
        );
    }

    #[test]
    fn mapped_xml_bounds_normalized_cell_bytes_across_text_events() {
        let columns = BTreeMap::from([("name".into(), "label".into())]);
        let prefix = "x".repeat(MAX_CELL_BYTES - 2);
        let xml = format!("<records><entry><label>{prefix}\r\n<!--gap-->&#13;</label></entry></records>");
        let frame = read_mapped_xml_to_dataframe(&xml, "/records/entry", &columns)
            .expect("normalized cell at its byte budget should import");
        let expected = format!("{prefix}\n\r");
        assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some(expected.as_str()));

        let oversized = format!("<records><entry><label>{prefix}\r\n<!--gap-->&#13;&#10;</label></entry></records>");
        assert!(matches!(
            read_mapped_xml_to_dataframe(&oversized, "/records/entry", &columns),
            Err(GeneratedXmlError::Mapped(_))
        ));
    }

    #[test]
    fn mapped_xml_import_rejects_forbidden_cell_characters() {
        let columns = BTreeMap::from([("name".into(), "label".into())]);
        for (cell, character) in [
            ("\0", '\0'),
            ("\u{b}", '\u{b}'),
            ("\u{fffe}", '\u{fffe}'),
            ("&#8;", '\u{8}'),
            ("&#xC;", '\u{c}'),
            ("&#65535;", '\u{ffff}'),
        ] {
            let xml = format!("<records><entry><label>é&amp;\r{cell}after</label></entry></records>");
            let error = read_mapped_xml_to_dataframe(&xml, "/records/entry", &columns)
                .expect_err("forbidden XML cell characters must fail at import");
            assert!(matches!(
                error,
                GeneratedXmlError::InvalidCharacter { character: rejected } if rejected == character
            ));
        }
    }

    #[test]
    fn mapped_xml_preserves_legal_control_and_unicode_boundaries() {
        let columns = BTreeMap::from([("name".into(), "label".into())]);
        let xml = "<records><entry><label>\t\n&#13; \u{7f}\u{85}\u{d7ff}\u{e000}\u{fdd0}\u{fffd}\u{10000}\u{1fffe}\u{10ffff}</label></entry></records>";
        let frame = read_mapped_xml_to_dataframe(xml, "/records/entry", &columns)
            .expect("legal XML control and Unicode boundaries should import");
        assert_eq!(
            frame.column("name").unwrap().str().unwrap().get(0),
            Some("\t\n\r \u{7f}\u{85}\u{d7ff}\u{e000}\u{fdd0}\u{fffd}\u{10000}\u{1fffe}\u{10ffff}")
        );
    }
}
