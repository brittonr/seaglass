use super::*;
use polars::df;
use polars::prelude::DataFrame;

const GENERATED_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<dataset>
  <metadata><column_count>2</column_count><row_count>2</row_count></metadata>
  <data>
    <row><name>Alice</name><age>30</age></row>
    <row><name>Bob</name><age null="true"/></row>
  </data>
</dataset>"#;
const EMPTY_METADATA_WITH_ROWS_XML: &str = r#"<dataset><metadata/><data><row><name>Alice</name><age>30</age></row><row><name>Bob</name><age>25</age></row></data></dataset>"#;
const MISSING_METADATA_XML: &str =
    r#"<dataset><data><row><name>Alice</name></row></data></dataset>"#;
const EMPTY_COLUMNS_XML: &str = r#"<dataset><metadata/><data/></dataset>"#;
const DUPLICATE_COLUMN_XML: &str =
    r#"<dataset><metadata/><data><row><name>Alice</name><name>Ada</name></row></data></dataset>"#;
const INVALID_NULL_MARKER_XML: &str =
    r#"<dataset><metadata/><data><row><name null="false"/></row></data></dataset>"#;
const MALFORMED_XML: &str = r#"<dataset><metadata/><data><row><name>Alice</data></dataset>"#;
const WRONG_ROOT_XML: &str = r#"<root><metadata/><data/></root>"#;
const NAME_COLUMN: &str = "name";
const AGE_COLUMN: &str = "age";
const ALICE: &str = "Alice";
const BOB: &str = "Bob";
const AGE_THIRTY: &str = "30";
const AGE_TWENTY_FIVE: &str = "25";
const EXPECTED_ROW_COUNT: usize = 2;
const EXPECTED_COLUMN_COUNT: usize = 2;
const FIRST_ROW_INDEX: usize = 0;
const SECOND_ROW_INDEX: usize = 1;
const NAME_COLUMN_INDEX: usize = 0;
const AGE_COLUMN_INDEX: usize = 1;

#[test]
fn generated_table_parser_returns_ordered_facts() {
    let table = parse_generated_xml_table(GENERATED_XML).expect("generated XML should parse");
    let expected_columns = vec![NAME_COLUMN.to_string(), AGE_COLUMN.to_string()];

    assert_eq!(table.columns(), expected_columns.as_slice());
    assert_eq!(table.rows().len(), EXPECTED_ROW_COUNT);
    assert_eq!(
        table.rows()[FIRST_ROW_INDEX].cells().len(),
        EXPECTED_COLUMN_COUNT
    );
    assert_eq!(
        table.rows()[FIRST_ROW_INDEX].cells()[NAME_COLUMN_INDEX].column(),
        NAME_COLUMN
    );
    assert_eq!(
        table.rows()[FIRST_ROW_INDEX].cells()[NAME_COLUMN_INDEX].value(),
        Some(ALICE)
    );
    assert_eq!(
        table.rows()[SECOND_ROW_INDEX].cells()[AGE_COLUMN_INDEX].column(),
        AGE_COLUMN
    );
    assert_eq!(
        table.rows()[SECOND_ROW_INDEX].cells()[AGE_COLUMN_INDEX].value(),
        None
    );
}

#[test]
fn empty_metadata_with_rows_is_schema_compatible() {
    let table = parse_generated_xml_table(EMPTY_METADATA_WITH_ROWS_XML)
        .expect("empty metadata sentinel with generated rows should parse");

    assert_eq!(table.rows().len(), EXPECTED_ROW_COUNT);
    assert_eq!(table.columns().len(), EXPECTED_COLUMN_COUNT);
}

#[test]
fn generated_table_renderer_is_deterministic_and_round_trips_facts() {
    let table = table_fixture();

    let first_xml = render_generated_xml_table(&table).expect("table facts should render");
    let second_xml = render_generated_xml_table(&table).expect("table facts should render again");
    let parsed = parse_generated_xml_table(&first_xml).expect("rendered XML should parse");

    assert_eq!(first_xml, second_xml);
    assert_eq!(parsed, table);
}

#[test]
fn generated_xml_retains_owned_structural_named_cells_across_rows() {
    let columns = ["dataset", "metadata", "data", "row", "schema", "column", "empty", "missing"];
    let schema = columns.iter().fold(String::new(), |mut schema, column| {
        std::fmt::Write::write_fmt(&mut schema, format_args!("<column name='{column}' type='String'/>")).expect("writing to a String cannot fail");
        schema
    });
    let rows = "<row><dataset>é&amp;&#13;🦀</dataset ><metadata></metadata><data>42</data><row>inner</row ><schema>schema value</schema><column>column value</column><empty></empty><missing null='true'/></row><row><dataset null='true'/><metadata>M&amp;B</metadata><data></data><row>again</row><schema null='true'/><column>tail</column><empty null='true'/><missing>present</missing></row>";
    for metadata in ["<metadata/>".to_string(), format!("<metadata><schema>{schema}</schema></metadata>")] {
        let table = {
            let xml = format!("<dataset>{metadata}<data>{rows}</data></dataset>");
            parse_generated_xml_table(&xml).expect("structural names are also valid owned cell names")
        };
        assert_eq!(table.columns().iter().map(String::as_str).collect::<Vec<_>>(), columns);
        let expected = [
            [Some("é&\r🦀"), Some(""), Some("42"), Some("inner"), Some("schema value"), Some("column value"), Some(""), None],
            [None, Some("M&B"), Some(""), Some("again"), None, Some("tail"), None, Some("present")],
        ];
        assert_eq!(table.rows().len(), expected.len());
        for (row, values) in table.rows().iter().zip(expected) {
            assert_eq!(row.cells().iter().map(GeneratedXmlCell::column).collect::<Vec<_>>(), columns);
            assert_eq!(row.cells().iter().map(GeneratedXmlCell::value).collect::<Vec<_>>(), values);
        }
    }
}

#[test]
fn generated_loads_tabular_rows() {
    let dataframe =
        read_generated_xml_to_dataframe(GENERATED_XML).expect("generated XML should import");

    assert_eq!(dataframe.height(), EXPECTED_ROW_COUNT);
    assert_eq!(dataframe.width(), EXPECTED_COLUMN_COUNT);
    assert!(dataframe.column(NAME_COLUMN).is_ok());
    assert!(dataframe.column(AGE_COLUMN).is_ok());
}

#[test]
fn dataframe_exports_round_trip_shape() {
    let dataframe = df!(NAME_COLUMN => [ALICE, BOB], AGE_COLUMN => [AGE_THIRTY, AGE_TWENTY_FIVE])
        .expect("dataframe");

    let xml = dataframe_to_generated_xml(&dataframe).expect("XML should export");
    let round_tripped = read_generated_xml_to_dataframe(&xml).expect("exported XML should import");

    assert_eq!(round_tripped.height(), EXPECTED_ROW_COUNT);
    assert_eq!(round_tripped.width(), EXPECTED_COLUMN_COUNT);
    assert!(round_tripped.column(NAME_COLUMN).is_ok());
    assert!(round_tripped.column(AGE_COLUMN).is_ok());
}

#[test]
fn single_row_xml_export_preserves_string_values() {
    let source = r#"<dataset><metadata/><data><row><name> Ada &amp; &quot;Eve&quot; </name><empty></empty><multiline>line&#10;next&#9;cell</multiline></row></data></dataset>"#;
    let dataframe = read_generated_xml_to_dataframe(source).expect("single-row XML should import");

    let xml = dataframe_to_generated_xml(&dataframe).expect("single-row XML should export");
    let round_tripped = read_generated_xml_to_dataframe(&xml).expect("exported XML should import");

    assert!(round_tripped.equals_missing(&dataframe));
}

#[test]
fn xml_export_preserves_carriage_returns_after_line_ending_normalization() {
    let dataframe = df!(NAME_COLUMN => ["\r Ada\r\n & \"Eve\" <🦀>\t\r\r"])
        .expect("dataframe should build");
    let xml = dataframe_to_generated_xml(&dataframe).expect("XML should export");

    // XML 1.0 section 2.11 normalizes raw CRLF and CR before parsing.
    let normalized_xml = xml.replace("\r\n", "\n").replace('\r', "\n");
    let round_tripped = read_generated_xml_to_dataframe(&normalized_xml)
        .expect("normalized XML should import");

    assert!(round_tripped.equals_missing(&dataframe));
}

#[test]
fn generated_xml_rejects_forbidden_text_characters() {
    for character in [
        '\0', '\u{8}', '\u{b}', '\u{c}', '\u{e}', '\u{1f}', '\u{fffe}', '\u{ffff}',
    ] {
        let value = format!("é<&\r{character}after");
        let dataframe = df!(NAME_COLUMN => [value]).expect("dataframe should build");

        let error = dataframe_to_generated_xml(&dataframe)
            .expect_err("XML 1.0 must reject forbidden text characters");

        assert!(matches!(
            error,
            GeneratedXmlError::InvalidCharacter { character: rejected } if rejected == character
        ));
    }
}

#[test]
fn generated_xml_preserves_legal_character_boundaries() {
    let value = "\t\n\r \u{7f}\u{85}\u{d7ff}\u{e000}\u{fdd0}\u{fffd}\u{10000}\u{1fffe}\u{10ffff}";
    let dataframe = df!(NAME_COLUMN => [value]).expect("dataframe should build");

    let xml = dataframe_to_generated_xml(&dataframe).expect("legal XML text should export");
    let round_tripped = read_generated_xml_to_dataframe(&xml).expect("legal XML text should import");

    assert!(round_tripped.equals_missing(&dataframe));
}

#[test]
fn generated_metadata_schema_columns_round_trip_without_other_attributes() {
    let xml = r#"<dataset><metadata><schema><column name="value" type="Int64"/></schema></metadata><data><row><value>42</value></row></data></dataset>"#;
    let frame = read_generated_xml_to_dataframe(xml).expect("native generated XML schema");
    assert_eq!(frame.height(), 1);
    assert_eq!(frame.column("value").unwrap().str().unwrap().get(0), Some("42"));
    let with_unapproved_attribute = xml.replace(
        r#"name="value" type="Int64""#,
        r#"name="value" type="Int64" href="file:///etc/passwd""#,
    );
    assert!(read_generated_xml_to_dataframe(&with_unapproved_attribute).is_err());
}

#[test]
fn generated_schema_rejects_missing_attribute_separators() {
    for attributes in [
        " name=\"name\"type=\"String\"", " type='String'name='name'",
        " name = 'na&#109;e'type = 'String'", " name='name'&#32;type='String'",
        " name='name'\u{a0}type='String'", " name='name'\u{b}type='String'",
        " name='name'\u{c}type='String'", " name='name'\u{85}type='String'",
    ] {
        let xml = format!("<dataset><metadata><schema><column{attributes}/></schema></metadata><data><row><name>Ada</name></row></data></dataset>");
        assert!(matches!(parse_generated_xml_table(&xml), Err(GeneratedXmlError::Parse(_))), "accepted attribute boundary {attributes:?}");
    }
}

#[test]
fn generated_schema_rejects_duplicate_attributes() {
    for attributes in [
        " name='name' name='name' type='String'", " type='String' name='name' type='String'",
        " name='name' type='String' name='other'", " type='String' type='Int64' name='name'",
    ] {
        let xml = format!("<dataset><metadata><schema><column{attributes}/></schema></metadata><data/></dataset>");
        assert!(matches!(parse_generated_xml_table(&xml), Err(GeneratedXmlError::Parse(_))), "accepted duplicate attribute {attributes:?}");
    }
}

#[test]
fn generated_schema_preserves_attribute_whitespace_and_order() {
    for whitespace in [" ", "\t", "\r", "\n", "\r\n", " \t\r\n"] {
        for (name_quote, type_quote) in [('\'', '"'), ('"', '\'')] {
            let name = format!("name{whitespace}={whitespace}{name_quote}na&#109;e{name_quote}");
            let dtype = format!("type{whitespace}={whitespace}{type_quote}&lt;&gt;&amp;&quot;&apos; ]]>{type_quote}");
            for attributes in [format!("{name}{whitespace}{dtype}"), format!("{dtype}{whitespace}{name}")] {
                let xml = format!("<dataset><metadata><schema><column{whitespace}{attributes}{whitespace}/><column name='empty' type='String'/><column name='missing' type='String'/></schema></metadata><data><row><name>é&amp;&#13;🦀</name><empty></empty></row></data></dataset>");
                let frame = read_generated_xml_to_dataframe(&xml).expect("XML whitespace and either attribute order should import");
                assert_eq!(frame.columns().iter().map(|column| column.name().as_str()).collect::<Vec<_>>(), ["name", "empty", "missing"]);
                assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some("é&\r🦀"));
                assert_eq!(frame.column("empty").unwrap().str().unwrap().get(0), Some(""));
                assert_eq!(frame.column("missing").unwrap().str().unwrap().get(0), None);
            }
        }
    }
}

#[test]
fn generated_schema_rejects_forbidden_type_characters() {
    for character in ['\0', '\u{8}', '\u{b}', '\u{c}', '\u{e}', '\u{1f}', '\u{fffe}', '\u{ffff}'] {
        for value in [character.to_string(), format!("&#{};", u32::from(character)), format!("&#x{:x};", u32::from(character))] {
            let xml = format!("<dataset><metadata><schema><column name=\"name\" type=\"Str{value}ing\"/></schema></metadata><data><row><name>Ada</name></row></data></dataset>");
            assert!(matches!(
                parse_generated_xml_table(&xml),
                Err(GeneratedXmlError::InvalidCharacter { character: rejected }) if rejected == character
            ));
        }
    }
}

#[test]
fn generated_schema_rejects_malformed_type_attributes() {
    for value in ["Str<ing", "Str&ing", "&", "&amp", "&unknown;", "&#;", "&#x;", "&#X20;", "&#-1;", "&#+32;", "&#x+20;", "&# 32;", "&#x 20;", "&#xD800;", "&#55296;", "&#x110000;", "&#1114112;", "&#999999999999999999999999999999999999;", "a&&amp;b"] {
        let xml = format!("<dataset><metadata><schema><column name=\"name\" type=\"{value}\"/></schema></metadata><data/></dataset>");
        assert!(matches!(parse_generated_xml_table(&xml), Err(GeneratedXmlError::Parse(_))), "accepted type attribute {value:?}");
    }
}

#[test]
fn generated_schema_preserves_legal_informational_type_attributes() {
    for value in ["String", "Int64", "not-a-known-dtype", "]]>", "&lt;&gt;&amp;&quot;&apos;", "&amp;#0; &amp;unknown;", "&#9;&#10;&#13;&#32;&#x85;&#xD7FF;&#xE000;&#xFDD0;&#xFFFD;&#x10000;&#x1FFFE;&#x10FFFF;", "\t\r\n\u{7f}\u{85} \u{d7ff}\u{e000}\u{fdd0}\u{fffd}\u{10000}\u{10ffff}"] {
        let xml = format!("<dataset><metadata><schema><column name=\"na&#109;e\" type=\"{value}\"/><column name=\"empty\" type=\"String\"/><column name=\"missing\" type=\"String\"/></schema></metadata><data><row><name>é&amp;&#13;🦀</name><empty></empty></row></data></dataset>");
        let frame = read_generated_xml_to_dataframe(&xml).expect("legal type labels remain informational");
        assert_eq!(frame.columns().iter().map(|column| column.name().as_str()).collect::<Vec<_>>(), ["name", "empty", "missing"]);
        assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some("é&\r🦀"));
        assert_eq!(frame.column("empty").unwrap().str().unwrap().get(0), Some(""));
        assert_eq!(frame.column("missing").unwrap().str().unwrap().get(0), None);
    }
}

#[test]
fn generated_schema_retains_unpopulated_columns_in_order() {
    let xml = r#"<dataset><metadata><schema><column name="n&#97;me" type="String"/><column name="age" type="Int64"/></schema></metadata><data><row><age>30</age></row></data></dataset>"#;
    let frame = read_generated_xml_to_dataframe(xml).expect("sparse generated XML should import");

    let column_names = frame
        .columns()
        .iter()
        .map(|column| column.name().as_str())
        .collect::<Vec<_>>();
    assert_eq!(column_names, [NAME_COLUMN, AGE_COLUMN]);
    assert_eq!(frame.height(), 1);
    assert_eq!(frame.column(NAME_COLUMN).unwrap().str().unwrap().get(0), None);
    assert_eq!(
        frame.column(AGE_COLUMN).unwrap().str().unwrap().get(0),
        Some(AGE_THIRTY)
    );
}

#[test]
fn generated_schema_rejects_invalid_or_duplicate_column_names() {
    for schema in [
        r#"<column name="not a tag" type="String"/>"#,
        r#"<column name="name" type="String"/><column name="na&#109;e" type="String"/>"#,
    ] {
        let xml = format!(
            "<dataset><metadata><schema>{schema}</schema></metadata><data><row><name>Alice</name></row></data></dataset>"
        );
        assert!(matches!(
            parse_generated_xml_table(&xml),
            Err(GeneratedXmlError::UnsupportedShape(_))
        ));
    }
}

#[test]
fn generated_xml_rejects_declarations_after_the_first_event() {
    for xml in [
        r#"<?xml version="1.0"?><?xml version="1.0"?><dataset><metadata/><data><row><name>Ada</name></row></data></dataset>"#,
        r#" <?xml version="1.0"?><dataset><metadata/><data><row><name>Ada</name></row></data></dataset>"#,
        r#"<!--header--><?xml version="1.0"?><dataset><metadata/><data><row><name>Ada</name></row></data></dataset>"#,
        r#"<dataset><metadata/><data><row><name>A<?xml version="1.0"?>da</name></row></data></dataset>"#,
    ] {
        let error = parse_generated_xml_table(xml)
            .expect_err("XML declarations are only allowed at the document start");
        assert!(matches!(error, GeneratedXmlError::Parse(_)));
    }
}

#[test]
fn generated_xml_rejects_malformed_leading_declarations() {
    for declaration in [
        "<?xml?>", "<?xml version=\"\"?>", "<?xml encoding=\"UTF-8\"?>",
        "<?xml version=\"1\"?>", "<?xml version=\"2.0\"?>", "<?xml version=\"1.a\"?>",
        "<?xml version=\"&#49;.0\"?>", "<?xml version=\"1.0\" version=\"1.0\"?>",
        "<?xml version=\"1.0\" bogus=\"yes\"?>", "<?xml version=\"1.0\" standalone=\"perhaps\"?>",
        "<?xml version=\"1.0\" standalone=\"yes\" encoding=\"UTF-8\"?>",
        "<?xml version=\"1.0\" encoding=\"8UTF\"?>", "<?xml version=\"1.0\" encoding=\"UTF&8\"?>",
        "<?xml version=\"1.0\"encoding=\"UTF-8\"?>", "<?xml version=\"1.0\"\u{a0}standalone=\"yes\"?>",
    ] {
        let xml = format!("{declaration}<dataset><metadata/><data><row><name>Ada</name></row></data></dataset>");
        assert!(matches!(parse_generated_xml_table(&xml), Err(GeneratedXmlError::Parse(_))), "accepted declaration {declaration:?}");
    }
}

#[test]
fn generated_xml_preserves_valid_declaration_fields() {
    for declaration in ["", "<?xml version='1.0'?>", "<?xml version=\"1.0\" standalone='yes'?>", "<?xml version='1.0' encoding=\"uTf-8\"?>", "<?xml\tversion \r\n= '1.0'\nencoding = \"UTF-8\"\tstandalone = 'no' \r\n?>"] {
        let xml = format!("\u{feff}{declaration}<dataset><metadata/><data><row><name>é&amp;&#13;🦀</name><empty></empty><null null=\"true\"/></row></data></dataset>");
        let frame = read_generated_xml_to_dataframe(&xml).expect("valid declarations should import");
        assert_eq!(frame.columns().iter().map(|column| column.name().as_str()).collect::<Vec<_>>(), ["name", "empty", "null"]);
        assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some("é&\r🦀"));
        assert_eq!(frame.column("empty").unwrap().str().unwrap().get(0), Some(""));
        assert_eq!(frame.column("null").unwrap().str().unwrap().get(0), None);
    }
}

#[test]
fn generated_xml_preserves_bom_declarations_and_literal_declaration_text() {
    let xml = "\u{feff}<?xml version=\"1.0\"?><!--<?xml version=\"1.0\"?>--><dataset><metadata/><data><row><name>&lt;?xml version=\"1.0\"?&gt;</name></row></data></dataset>";
    let frame = read_generated_xml_to_dataframe(xml)
        .expect("leading declarations and UTF-8 BOMs should import");

    assert_eq!(frame.column(NAME_COLUMN).unwrap().str().unwrap().get(0), Some("<?xml version=\"1.0\"?>"));
}

#[test]
fn generated_xml_rejects_literal_cdata_terminators_in_character_data() {
    for xml in [
        "<dataset><metadata><description>é]]>🦀</description></metadata><data><row><name>Ada</name></row></data></dataset>",
        "<dataset><metadata/><data><row><name>A&amp;]]>B</name></row></data></dataset>",
    ] {
        let error = parse_generated_xml_table(xml)
            .expect_err("literal CDATA terminators must fail before character data is discarded or decoded");
        assert!(matches!(error, GeneratedXmlError::Parse(_)));
    }
}

#[test]
fn generated_xml_preserves_escaped_and_comment_separated_cdata_terminators() {
    for (cell, expected) in [
        ("]]&gt;", "]]>"),
        ("]&#93;>", "]]>"),
        ("&#x5D;]>", "]]>"),
        ("]]<!--]]>-->>", "]]>"),
        ("]<!--gap-->]>", "]]>"),
        ("x]>y", "x]>y"),
    ] {
        let xml = format!("<dataset><metadata><!--]]>--></metadata><data><row><name>{cell}</name><empty></empty><null null=\"true\"/></row></data></dataset>");
        let frame = read_generated_xml_to_dataframe(&xml)
            .expect("escaped and comment-separated terminators are valid XML character data");
        assert_eq!(frame.column(NAME_COLUMN).unwrap().str().unwrap().get(0), Some(expected));
        assert_eq!(frame.column("empty").unwrap().str().unwrap().get(0), Some(""));
        assert_eq!(frame.column("null").unwrap().str().unwrap().get(0), None);
    }
}

#[test]
fn generated_xml_rejects_invalid_metadata_text() {
    for (text, character) in [
        ("\0", '\0'),
        ("\u{b}", '\u{b}'),
        ("\u{ffff}", '\u{ffff}'),
        ("&#8;", '\u{8}'),
        ("&#xC;", '\u{c}'),
        ("&#65534;", '\u{fffe}'),
    ] {
        let xml = format!("<dataset><metadata><description>é&amp;\r{text}after</description></metadata><data><row><name>Ada</name></row></data></dataset>");
        let error = parse_generated_xml_table(&xml)
            .expect_err("ignored metadata must still contain only XML characters");
        assert!(matches!(error, GeneratedXmlError::InvalidCharacter { character: rejected } if rejected == character));
    }
    for text in ["&unknown;", "&#x;", "&#x110000;", "before&after"] {
        let xml = format!("<dataset><metadata><description>{text}</description></metadata><data><row><name>Ada</name></row></data></dataset>");
        assert!(matches!(parse_generated_xml_table(&xml), Err(GeneratedXmlError::Parse(_))));
    }
}

#[test]
fn generated_xml_ignores_legal_metadata_without_changing_cells() {
    let metadata = "\t\r\n\u{7f}\u{85}\u{a0}\u{d7ff}\u{e000}\u{fdd0}\u{fffd}\u{10000}\u{1fffe}\u{10ffff} &amp;#0; &#13; &#x85;";
    let xml = format!("<dataset><metadata><description>{metadata}</description><schema><column name=\"name\" type=\"String\"/><column name=\"empty\" type=\"String\"/><column name=\"null\" type=\"String\"/></schema></metadata><data><row><name> é&amp;&#13;🦀 </name><empty></empty><null null=\"true\"/></row></data></dataset>");
    let frame = read_generated_xml_to_dataframe(&xml)
        .expect("legal metadata must remain ignorable");
    assert_eq!(frame.columns().iter().map(|column| column.name().as_str()).collect::<Vec<_>>(), ["name", "empty", "null"]);
    assert_eq!(frame.column(NAME_COLUMN).unwrap().str().unwrap().get(0), Some(" é&\r🦀 "));
    assert_eq!(frame.column("empty").unwrap().str().unwrap().get(0), Some(""));
    assert_eq!(frame.column("null").unwrap().str().unwrap().get(0), None);
}

#[test]
fn generated_xml_rejects_malformed_comments_in_metadata_and_cells() {
    for xml in [
        "<dataset><metadata><!--bad--comment--></metadata><data><row><name>Ada</name></row></data></dataset>",
        "<dataset><metadata/><data><row><name>A<!--bad--->da</name></row></data></dataset>",
    ] {
        let error = parse_generated_xml_table(xml)
            .expect_err("malformed comments must not be silently discarded");
        assert!(matches!(error, GeneratedXmlError::Parse(_)));
    }
}

#[test]
fn generated_xml_rejects_invalid_characters_in_comments() {
    for character in ['\0', '\u{b}', '\u{fffe}', '\u{ffff}'] {
        let comment = format!("<!--é{character}🦀-->");
        for xml in [
            format!("{comment}<dataset><metadata/><data><row><name>Ada</name></row></data></dataset>"),
            format!("<dataset><metadata>{comment}</metadata><data><row><name>Ada</name></row></data></dataset>"),
            format!("<dataset><metadata/>{comment}<data><row><name>Ada</name></row></data></dataset>"),
            format!("<dataset><metadata/><data><row>{comment}<name>Ada</name></row></data></dataset>"),
            format!("<dataset><metadata/><data><row><name>A{comment}da</name></row></data></dataset>"),
            format!("<dataset><metadata/><data><row><name>Ada</name></row></data></dataset>{comment}"),
        ] {
            let error = parse_generated_xml_table(&xml)
                .expect_err("ignored comments must still contain only XML characters");
            assert!(matches!(error, GeneratedXmlError::InvalidCharacter { character: rejected } if rejected == character));
        }
    }
}

#[test]
fn generated_xml_preserves_literal_references_and_unicode_in_comments() {
    let text = "&unknown; &#0; &#xFFFF; & < > ]]> \t\r\n\u{7f}\u{85}\u{d7ff}\u{e000}\u{fdd0}\u{fffd}\u{10000}\u{1fffe}\u{10ffff}";
    let comment = format!("<!--{text}-->");
    let xml = format!("\u{feff}<?xml version='1.0'?>{comment}<dataset><metadata>{comment}</metadata><data><row>{comment}<name>é{comment}&amp;&#13;🦀</name><empty>{comment}</empty><missing null=\"true\"/></row></data></dataset>{comment}");
    let frame = read_generated_xml_to_dataframe(&xml)
        .expect("comments contain literal text, not expanded references");
    assert_eq!(frame.columns().iter().map(|column| column.name().as_str()).collect::<Vec<_>>(), ["name", "empty", "missing"]);
    assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some("é&\r🦀"));
    assert_eq!(frame.column("empty").unwrap().str().unwrap().get(0), Some(""));
    assert_eq!(frame.column("missing").unwrap().str().unwrap().get(0), None);
}

#[test]
fn malformed_xml_fails_closed() {
    parse_generated_xml_table(MALFORMED_XML)
        .expect_err("malformed XML should not produce table facts");
}

#[test]
fn generated_xml_rejects_empty_element_names() {
    for name in ["", " ", "\t", "\r", "\n", " \t\r\n", " label"] {
        for ending in [">", "/>"] {
            let tag = format!("<{name}{ending}");
            for xml in [
                format!("{tag}<dataset><metadata/><data><row><name>Ada</name></row></data></dataset>"),
                format!("<dataset>{tag}<metadata/><data><row><name>Ada</name></row></data></dataset>"),
                format!("<dataset><metadata/><data><row>{tag}<name>Ada</name></row></data></dataset>"),
                format!("<dataset><metadata/><data><row><name>Ada</name></row></data></dataset>{tag}"),
            ] {
                parse_generated_xml_table(&xml)
                    .expect_err("nameless elements must return an import error");
            }
        }
    }
}

#[test]
fn wrong_root_fails_closed() {
    let error = parse_generated_xml_table(WRONG_ROOT_XML)
        .expect_err("wrong root should remain unsupported");

    assert_unsupported_shape(error, "unsupported");
}

#[test]
fn missing_metadata_fails_closed() {
    let error = parse_generated_xml_table(MISSING_METADATA_XML)
        .expect_err("generated XML without metadata should fail");

    assert_unsupported_shape(error, "unsupported");
}

#[test]
fn empty_columns_fail_closed() {
    let error = parse_generated_xml_table(EMPTY_COLUMNS_XML)
        .expect_err("generated XML without columns should fail");

    assert_unsupported_shape(error, "no columns");
}

#[test]
fn duplicate_row_columns_fail_closed() {
    let error = parse_generated_xml_table(DUPLICATE_COLUMN_XML)
        .expect_err("duplicate row columns should fail");

    assert_unsupported_shape(error, "duplicate columns");
}

#[test]
fn invalid_null_marker_fails_closed() {
    let error = parse_generated_xml_table(INVALID_NULL_MARKER_XML)
        .expect_err("invalid null marker should fail");

    assert_unsupported_shape(error, "null");
}

#[test]
fn render_rejects_duplicate_column_facts() {
    let table = GeneratedXmlTable {
        columns: vec![NAME_COLUMN.to_string(), NAME_COLUMN.to_string()],
        rows: Vec::new(),
    };

    let error =
        render_generated_xml_table(&table).expect_err("duplicate column facts should not render");

    assert_unsupported_shape(error, "duplicate columns");
}

#[test]
fn dataframe_export_rejects_unsupported_column_names() {
    let dataframe = df!("not a tag" => [ALICE]).expect("dataframe");

    let error = dataframe_to_generated_xml(&dataframe)
        .expect_err("unsupported XML element names should fail closed");

    assert_unsupported_shape(error, "column names");
}

#[test]
fn dataframe_export_rejects_empty_column_adapter_input() {
    let dataframe = DataFrame::default();

    let error = dataframe_to_generated_xml(&dataframe)
        .expect_err("empty DataFrame columns should fail before rendering");

    assert_unsupported_shape(error, "no columns");
}

#[test]
fn arbitrary_shape_fails_closed() {
    let error = read_generated_xml_to_dataframe("<root><item>Alice</item></root>")
        .expect_err("arbitrary XML should remain unsupported");

    assert_unsupported_shape(error, "unsupported");
}

#[test]
fn generated_xml_rejects_character_references_outside_the_root() {
    let document = "<dataset><metadata/><data><row><name>Ada</name></row></data></dataset>";
    for xml in [
        format!("&#32;{document}"),
        format!("{document}&#x9;"),
        format!("<?xml version=\"1.0\"?> <!--header-->&#13;{document}"),
        format!("{document}<!--footer-->&#xA;"),
    ] {
        let error = parse_generated_xml_table(&xml)
            .expect_err("document formatting must be literal XML whitespace, not decoded references");
        assert!(matches!(error, GeneratedXmlError::UnsupportedShape(_)));
    }
}

#[test]
fn generated_xml_preserves_literal_document_whitespace_and_in_root_references() {
    let xml = "\u{feff}<?xml version=\"1.0\"?> \t\r\n<!--&#32;--><dataset>&#32;<metadata/>&#9;<data>&#10;<row>&#13;<name>&#9;é&amp;&#13;🦀&#32;</name><empty></empty><null null=\"true\"/></row></data></dataset> \t\r\n<!--&#13;-->";
    let frame = read_generated_xml_to_dataframe(xml)
        .expect("literal document whitespace and references inside the root are valid XML");
    assert_eq!(frame.column(NAME_COLUMN).unwrap().str().unwrap().get(0), Some("\té&\r🦀 "));
    assert_eq!(frame.column("empty").unwrap().str().unwrap().get(0), Some(""));
    assert_eq!(frame.column("null").unwrap().str().unwrap().get(0), None);
}

#[test]
fn generated_xml_preserves_cell_whitespace_and_rejects_trailing_documents() {
    let source = "<dataset><metadata/><data><row><name> Ada &amp; Eve </name></row></data></dataset>";
    let frame = read_generated_xml_to_dataframe(source).expect("generated table should parse");
    assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some(" Ada & Eve "));
    let multiple_roots = format!("{source}<other/>");
    assert!(read_generated_xml_to_dataframe(&multiple_roots).is_err());
}

#[test]
fn generated_xml_rejects_doctype_and_hidden_cdata_cells() {
    for xml in [
        "<!DOCTYPE dataset [<!ENTITY x SYSTEM 'file:///etc/passwd'>]><dataset><metadata/><data><row><name>&x;</name></row></data></dataset>",
        "<dataset><metadata/><data><row><name><![CDATA[hidden]]></name></row></data></dataset>",
    ] {
        assert!(read_generated_xml_to_dataframe(xml).is_err());
    }
}

#[test]
fn generated_xml_rejects_malformed_metadata_element_names() {
    for name in [
        "1bad", ".bad", "-bad", "bad?name", "bad=label", "bad\0name", "\u{85}bad",
        "\u{d7}bad", "\u{f7}bad", "\u{300}bad", "\u{37e}bad", "\u{200b}bad",
        "\u{fdd0}bad", "\u{fffe}bad", "\u{f0000}bad", "bad\u{f0000}",
    ] {
        for metadata in [format!("<{name}/>"), format!("<{name}>ignored</{name}>"), format!("<description><{name}/></description>")] {
            let xml = format!("<dataset><metadata>{metadata}</metadata><data><row><name>Ada</name></row></data></dataset>");
            assert!(matches!(parse_generated_xml_table(&xml), Err(GeneratedXmlError::Parse(_))), "accepted metadata name {name:?}");
        }
    }
}

#[test]
fn generated_xml_preserves_unicode_metadata_names_and_sparse_cells() {
    for name in ["description", "_meta", "étiquette", "説明", "🦀", "a\u{301}", "a\u{b7}b", "a-b.c_9", "\u{200c}meta", "\u{effff}"] {
        for populated in [false, true] {
            let rows = if populated { "<row><name>é&amp;&#13;🦀</name><empty></empty></row>" } else { "" };
            let xml = format!("<dataset><metadata><schema><column name='name' type='String'/><column name='empty' type='String'/><column name='missing' type='String'/></schema><{name}><name>ignored</name><{name}/></{name}></metadata><data>{rows}</data></dataset>");
            let frame = read_generated_xml_to_dataframe(&xml).expect("valid Unicode metadata names must stay ignorable");
            assert_eq!(frame.columns().iter().map(|column| column.name().as_str()).collect::<Vec<_>>(), ["name", "empty", "missing"]);
            assert_eq!(frame.height(), usize::from(populated));
            if populated {
                assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some("é&\r🦀"));
                assert_eq!(frame.column("empty").unwrap().str().unwrap().get(0), Some(""));
                assert_eq!(frame.column("missing").unwrap().str().unwrap().get(0), None);
            }
        }
    }
}

#[test]
fn generated_xml_rejects_empty_elements_nested_in_cells() {
    for cell in [
        r#"<name><hidden null="true"/></name>"#,
        r#"<name>Ada<hidden null="true"/> Eve</name>"#,
    ] {
        let source = format!("<dataset><metadata/><data><row>{cell}</row></data></dataset>");

        let error = read_generated_xml_to_dataframe(&source)
            .expect_err("nested cells must not become sibling columns");

        assert!(matches!(error, GeneratedXmlError::UnsupportedShape(_)));
    }
}

#[test]
fn generated_xml_preserves_empty_text_null_siblings_and_literal_markup() {
    let source = r#"<dataset><metadata/><data><row><name></name><age null="true"/><literal>&lt;hidden null=&quot;true&quot;/&gt;</literal></row></data></dataset>"#;

    let frame = read_generated_xml_to_dataframe(source).expect("sibling cells should import");

    assert_eq!(frame.column(NAME_COLUMN).unwrap().str().unwrap().get(0), Some(""));
    assert_eq!(frame.column(AGE_COLUMN).unwrap().str().unwrap().get(0), None);
    assert_eq!(
        frame.column("literal").unwrap().str().unwrap().get(0),
        Some("<hidden null=\"true\"/>")
    );
}

#[test]
fn generated_xml_rejects_non_xml_structural_whitespace() {
    for xml in [
        "<dataset><metadata/><data><row>\u{a0}<name>Ada</name></row></data></dataset>",
        "\u{c}<dataset><metadata/><data><row><name>Ada</name></row></data></dataset>",
    ] {
        let error = read_generated_xml_to_dataframe(xml)
            .expect_err("non-XML whitespace is mixed content outside cells");
        assert!(matches!(error, GeneratedXmlError::UnsupportedShape(_)));
    }
}

#[test]
fn generated_xml_preserves_xml_formatting_and_unicode_cell_whitespace() {
    let value = "\u{85}\u{a0}\u{2003}\u{2028}";
    let xml = format!(
        " \t\r\n<dataset>\n<metadata/>\t<data>\r<row>\n<name>{value}</name>\t<age null=\"true\"/>\r</row>\n</data>\t</dataset> \t\r\n"
    );

    let frame = read_generated_xml_to_dataframe(&xml)
        .expect("XML formatting whitespace should import");

    assert_eq!(frame.column(NAME_COLUMN).unwrap().str().unwrap().get(0), Some(value));
    assert_eq!(frame.column(AGE_COLUMN).unwrap().str().unwrap().get(0), None);
}

#[test]
fn generated_xml_normalizes_literal_newlines_before_decoding_references() {
    let xml = "<dataset><metadata/><data><row><name> \rAda\r\n&amp;&#13;\n&#xD;\r&#10;🦀\r<!--gap-->\nend\r &amp;#13;</name></row></data></dataset>";
    let frame = read_generated_xml_to_dataframe(xml).expect("XML text should import");

    assert_eq!(
        frame.column(NAME_COLUMN).unwrap().str().unwrap().get(0),
        Some(" \nAda\n&\r\n\r\n\n🦀\n\nend\n &#13;")
    );
}

#[test]
fn generated_xml_import_rejects_forbidden_cell_characters() {
    for (cell, character) in [
        ("\0", '\0'),
        ("\u{b}", '\u{b}'),
        ("\u{fffe}", '\u{fffe}'),
        ("&#8;", '\u{8}'),
        ("&#xC;", '\u{c}'),
        ("&#65535;", '\u{ffff}'),
    ] {
        let xml = format!("<dataset><metadata/><data><row><name>é&amp;\r{cell}after</name></row></data></dataset>");
        let error = read_generated_xml_to_dataframe(&xml)
            .expect_err("forbidden XML cell characters must fail at import");
        assert!(matches!(
            error,
            GeneratedXmlError::InvalidCharacter { character: rejected } if rejected == character
        ));
    }
}

fn table_fixture() -> GeneratedXmlTable {
    GeneratedXmlTable::new(
        vec![NAME_COLUMN.to_string(), AGE_COLUMN.to_string()],
        vec![
            GeneratedXmlRow::new(vec![
                GeneratedXmlCell::new(NAME_COLUMN, Some(ALICE.to_string())),
                GeneratedXmlCell::new(AGE_COLUMN, Some(AGE_THIRTY.to_string())),
            ]),
            GeneratedXmlRow::new(vec![
                GeneratedXmlCell::new(NAME_COLUMN, Some(BOB.to_string())),
                GeneratedXmlCell::new(AGE_COLUMN, None),
            ]),
        ],
    )
    .expect("fixture facts should be valid")
}

fn assert_unsupported_shape(error: GeneratedXmlError, expected_fragment: &str) {
    assert!(
        matches!(error, GeneratedXmlError::UnsupportedShape(message) if message.contains(expected_fragment))
    );
}
