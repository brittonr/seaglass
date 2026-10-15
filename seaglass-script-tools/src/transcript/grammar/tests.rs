const FIRST_INDEX: usize = 0;
const FIRST_LINE: usize = 1;
const FIRST_STANZA_COMMANDS: usize = 9;
const SECOND_INDEX: usize = 1;
const SECOND_LINE: usize = 2;
const SINGLE_STANZA_COUNT: usize = 1;
const TWO_STANZA_COUNT: usize = 2;
const VALIDATION_COMMAND_INDEX: usize = 3;
const ASSERT_CONTAINS_INDEX: usize = 7;
const ASSERT_PROVENANCE_INDEX: usize = 8;

#[test]
fn parses_ordered_stanzas_with_supported_commands_and_modifiers() -> super::Result<()> {
    let markdown = r#"# Example

```seaglass
pipeline.new demo
input.csv customers data/customers.csv
transform.add normalize ToString column=name
validation.add normalize non_empty column=name
run
assert.output-schema normalize name:string
assert.rows normalize 3
assert.contains stdout finished
assert.provenance schema.fingerprint blake3:demo
```

```seaglass:error:bug:hide
transform.add bad MissingTransform
assert.error unsupported-command
```
"#;

    let stanzas = super::parse(markdown)?;

    assert_eq!(stanzas.len(), TWO_STANZA_COUNT);
    assert_eq!(stanzas[FIRST_INDEX].commands.len(), FIRST_STANZA_COMMANDS);
    assert_eq!(
        stanzas[FIRST_INDEX].commands[FIRST_INDEX].kind,
        super::CommandKind::PipelineNew
    );
    assert_eq!(
        stanzas[FIRST_INDEX].commands[VALIDATION_COMMAND_INDEX].kind,
        super::CommandKind::ValidationAdd
    );
    assert_eq!(
        stanzas[FIRST_INDEX].commands[ASSERT_CONTAINS_INDEX].kind,
        super::CommandKind::AssertContains
    );
    assert_eq!(
        stanzas[FIRST_INDEX].commands[ASSERT_PROVENANCE_INDEX].kind,
        super::CommandKind::AssertProvenance
    );
    assert_eq!(
        stanzas[SECOND_INDEX].modifiers,
        vec![
            super::Modifier::Error,
            super::Modifier::Bug,
            super::Modifier::Hide
        ]
    );
    assert_eq!(
        stanzas[SECOND_INDEX].commands[SECOND_INDEX].kind,
        super::CommandKind::AssertError
    );
    Ok(())
}

#[test]
fn supported_command_table_matches_parser() -> super::Result<()> {
    let markdown = format!(
        "```seaglass\n{}\n```\n",
        super::SUPPORTED_COMMANDS.join("\n")
    );
    let stanzas = super::parse(&markdown)?;

    assert_eq!(stanzas.len(), SINGLE_STANZA_COUNT);
    assert_eq!(
        stanzas[FIRST_INDEX].commands.len(),
        super::SUPPORTED_COMMANDS.len()
    );
    Ok(())
}

#[test]
fn rejects_unsupported_modifier() {
    let error = super::parse("```seaglass:flaky\nrun\n```\n")
        .expect_err("unsupported modifier should fail");

    assert_eq!(
        error,
        super::Error::UnsupportedModifier {
            line: FIRST_LINE,
            modifier: "flaky".to_string()
        }
    );
}

#[test]
fn rejects_empty_and_duplicate_modifiers() {
    let empty = super::parse("```seaglass:error:\nrun\n```\n").expect_err("empty modifier");
    let duplicate =
        super::parse("```seaglass:hide:hide\nrun\n```\n").expect_err("duplicate modifier");

    assert_eq!(empty, super::Error::EmptyModifier { line: FIRST_LINE });
    assert_eq!(
        duplicate,
        super::Error::DuplicateModifier {
            line: FIRST_LINE,
            modifier: "hide".to_string()
        }
    );
}

#[test]
fn rejects_unsupported_command() {
    let error = super::parse("```seaglass\nshell echo nope\n```\n")
        .expect_err("unsupported command should fail");

    assert_eq!(
        error,
        super::Error::UnsupportedCommand {
            line: SECOND_LINE,
            command: "shell".to_string()
        }
    );
}

#[test]
fn rejects_empty_and_unterminated_stanzas() {
    let empty =
        super::parse("```seaglass\n# comments only\n```\n").expect_err("empty stanza should fail");
    let unterminated =
        super::parse("```seaglass\nrun\n").expect_err("unterminated stanza should fail");

    assert_eq!(empty, super::Error::EmptyStanza { line: FIRST_LINE });
    assert_eq!(
        unterminated,
        super::Error::UnterminatedStanza { line: FIRST_LINE }
    );
}

#[test]
fn ignores_nested_seaglass_text_inside_foreign_fences() -> super::Result<()> {
    let markdown = r#"````markdown
```seaglass
shell echo documented but not executable
```
````

```seaglass
run
```
"#;

    let stanzas = super::parse(markdown)?;

    assert_eq!(stanzas.len(), SINGLE_STANZA_COUNT);
    assert_eq!(
        stanzas[FIRST_INDEX].commands[FIRST_INDEX].kind,
        super::CommandKind::Run
    );
    Ok(())
}
