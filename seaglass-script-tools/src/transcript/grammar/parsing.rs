const LINE_NUMBER_OFFSET: usize = 1;
const MIN_FENCE_TICKS: usize = 3;
const SUPPORTED_MODIFIER_COUNT: usize = 3;

pub(super) fn parse(markdown: &str) -> super::Result<Vec<super::Stanza>> {
    let line_count = markdown.lines().count();
    let mut parser = Parser::new(line_count);

    for (line_index, text) in markdown.lines().enumerate() {
        parser.push_line(Line {
            number: line_index.saturating_add(LINE_NUMBER_OFFSET),
            text,
        })?;
    }

    parser.finish()
}

struct Parser {
    line_count: usize,
    stanzas: Vec<super::Stanza>,
    open_stanza: Option<OpenStanza>,
    foreign_fence_closer: Option<String>,
}

impl Parser {
    fn new(line_count: usize) -> Self {
        Self {
            line_count,
            stanzas: Vec::with_capacity(line_count),
            open_stanza: None,
            foreign_fence_closer: None,
        }
    }

    fn push_line(&mut self, line: Line<'_>) -> super::Result<()> {
        if self.try_push_body_line(line)? {
            return Ok(());
        }
        if self.try_close_foreign_fence(line) {
            return Ok(());
        }
        self.try_open_fence(line)
    }

    fn try_push_body_line(&mut self, line: Line<'_>) -> super::Result<bool> {
        let Some(open_stanza) = self.open_stanza.as_mut() else {
            return Ok(false);
        };
        if is_fence(line.text) {
            self.close_stanza()?;
            return Ok(true);
        }

        open_stanza.body.push(BodyLine {
            number: line.number,
            text: line.text.to_string(),
        });
        Ok(true)
    }

    fn try_close_foreign_fence(&mut self, line: Line<'_>) -> bool {
        let Some(closer) = self.foreign_fence_closer.as_ref() else {
            return false;
        };
        if line.text.trim() == closer {
            self.foreign_fence_closer = None;
        }
        true
    }

    fn try_open_fence(&mut self, line: Line<'_>) -> super::Result<()> {
        if let Some(info) = opening_seaglass_info(line.text) {
            self.open_stanza = Some(OpenStanza {
                start_line: line.number,
                modifiers: parse_modifiers(line.number, info)?,
                body: Vec::with_capacity(self.body_capacity_after(line.number)),
            });
        } else if let Some(closer) = foreign_fence_closer(line.text) {
            self.foreign_fence_closer = Some(closer);
        }

        Ok(())
    }

    fn body_capacity_after(&self, line_number: usize) -> usize {
        self.line_count.saturating_sub(line_number)
    }

    fn close_stanza(&mut self) -> super::Result<()> {
        let Some(open_stanza) = self.open_stanza.take() else {
            return Ok(());
        };
        let commands = parse_commands(&open_stanza)?;
        self.stanzas.push(super::Stanza {
            start_line: open_stanza.start_line,
            modifiers: open_stanza.modifiers,
            commands,
        });
        Ok(())
    }

    fn finish(self) -> super::Result<Vec<super::Stanza>> {
        if let Some(open_stanza) = self.open_stanza {
            return Err(super::Error::UnterminatedStanza {
                line: open_stanza.start_line,
            });
        }

        Ok(self.stanzas)
    }
}

#[derive(Clone, Copy)]
struct Line<'a> {
    number: usize,
    text: &'a str,
}

struct OpenStanza {
    start_line: usize,
    modifiers: Vec<super::Modifier>,
    body: Vec<BodyLine>,
}

struct BodyLine {
    number: usize,
    text: String,
}

fn opening_seaglass_info(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    let info = trimmed.strip_prefix("```")?.trim();
    if info == "seaglass" {
        return Some("");
    }

    info.strip_prefix("seaglass:")
}

fn is_fence(line: &str) -> bool {
    line.trim() == "```"
}

fn foreign_fence_closer(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    let tick_count = trimmed.chars().take_while(|char| *char == '`').count();
    if tick_count >= MIN_FENCE_TICKS {
        return Some("`".repeat(tick_count));
    }

    None
}

fn parse_modifiers(line: usize, info: &str) -> super::Result<Vec<super::Modifier>> {
    if info.is_empty() {
        return Ok(Vec::new());
    }
    debug_assert!(line > 0);
    debug_assert!(!info.is_empty());

    let mut modifiers = Vec::with_capacity(SUPPORTED_MODIFIER_COUNT);
    for raw_modifier in info.split(':') {
        let parsed_modifier = parse_modifier(line, raw_modifier)?;
        if modifiers.contains(&parsed_modifier) {
            return Err(super::Error::DuplicateModifier {
                line,
                modifier: raw_modifier.to_string(),
            });
        }
        modifiers.push(parsed_modifier);
    }

    Ok(modifiers)
}

fn parse_modifier(line: usize, raw_modifier: &str) -> super::Result<super::Modifier> {
    if raw_modifier.is_empty() {
        return Err(super::Error::EmptyModifier { line });
    }

    match raw_modifier {
        "error" => Ok(super::Modifier::Error),
        "bug" => Ok(super::Modifier::Bug),
        "hide" => Ok(super::Modifier::Hide),
        unknown => Err(super::Error::UnsupportedModifier {
            line,
            modifier: unknown.to_string(),
        }),
    }
}

fn parse_commands(open_stanza: &OpenStanza) -> super::Result<Vec<super::Command>> {
    debug_assert!(open_stanza.start_line > 0);
    debug_assert!(open_stanza.body.len() <= open_stanza.body.capacity());

    let mut commands = Vec::with_capacity(open_stanza.body.len());
    for body_line in &open_stanza.body {
        if let Some(command) = parse_body_line(body_line)? {
            commands.push(command);
        }
    }

    if commands.is_empty() {
        return Err(super::Error::EmptyStanza {
            line: open_stanza.start_line,
        });
    }

    Ok(commands)
}

fn parse_body_line(body_line: &BodyLine) -> super::Result<Option<super::Command>> {
    let command_source = body_line.text.trim();
    if command_source.is_empty() || command_source.starts_with('#') {
        return Ok(None);
    }

    let Some(command_name) = command_source.split_whitespace().next() else {
        return Ok(None);
    };
    Ok(Some(super::Command {
        line: body_line.number,
        kind: parse_command_kind(body_line.number, command_name)?,
        source: command_source.to_string(),
    }))
}

fn parse_command_kind(line: usize, command: &str) -> super::Result<super::CommandKind> {
    debug_assert!(line > 0);
    debug_assert!(!command.is_empty());

    let kind = match command {
        "pipeline.new" => super::CommandKind::PipelineNew,
        "input.csv" => super::CommandKind::InputCsv,
        "transform.add" => super::CommandKind::TransformAdd,
        "validation.add" => super::CommandKind::ValidationAdd,
        "run" => super::CommandKind::Run,
        "assert.output-schema" => super::CommandKind::AssertOutputSchema,
        "assert.rows" => super::CommandKind::AssertRows,
        "assert.contains" => super::CommandKind::AssertContains,
        "assert.provenance" => super::CommandKind::AssertProvenance,
        "assert.error" => super::CommandKind::AssertError,
        unsupported => {
            return Err(super::Error::UnsupportedCommand {
                line,
                command: unsupported.to_string(),
            });
        }
    };

    Ok(kind)
}
