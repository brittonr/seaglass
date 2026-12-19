//! Rendering exported JSON back into Nickel source without changing its content.

/// Writes JSON as Nickel source: fields become `"key" = value`, strings use
/// Nickel escapes, and every array element and object key starts a new line so
/// diagnostics quote a short line instead of the whole export.
///
/// `radicle_nickel_eval::to_nickel` cannot stand in here. It drops null object
/// fields and rounds integers above `i64::MAX` through `f64`, so validation
/// would no longer see exactly what the export contained.
struct NickelLiteralFormatter;

impl serde_json::ser::Formatter for NickelLiteralFormatter {
    fn begin_array_value<W>(&mut self, writer: &mut W, first: bool) -> std::io::Result<()>
    where
        W: ?Sized + std::io::Write,
    {
        let separator: &[u8] = if first { b"\n" } else { b",\n" };
        writer.write_all(separator)
    }

    fn begin_object_key<W>(&mut self, writer: &mut W, first: bool) -> std::io::Result<()>
    where
        W: ?Sized + std::io::Write,
    {
        let separator: &[u8] = if first { b"\n" } else { b",\n" };
        writer.write_all(separator)
    }

    fn begin_object_value<W>(&mut self, writer: &mut W) -> std::io::Result<()>
    where
        W: ?Sized + std::io::Write,
    {
        writer.write_all(b" = ")
    }

    /// `%{` starts interpolation in Nickel strings, so every `%` is escaped.
    fn write_string_fragment<W>(&mut self, writer: &mut W, fragment: &str) -> std::io::Result<()>
    where
        W: ?Sized + std::io::Write,
    {
        let mut pieces = fragment.split('%');
        if let Some(head) = pieces.next() {
            writer.write_all(head.as_bytes())?;
        }
        for piece in pieces {
            writer.write_all(b"\\%")?;
            writer.write_all(piece.as_bytes())?;
        }
        Ok(())
    }

    fn write_char_escape<W>(
        &mut self,
        writer: &mut W,
        escape: serde_json::ser::CharEscape,
    ) -> std::io::Result<()>
    where
        W: ?Sized + std::io::Write,
    {
        match escape {
            serde_json::ser::CharEscape::Quote => writer.write_all(b"\\\""),
            serde_json::ser::CharEscape::ReverseSolidus => writer.write_all(b"\\\\"),
            serde_json::ser::CharEscape::Solidus => writer.write_all(b"/"),
            serde_json::ser::CharEscape::LineFeed => writer.write_all(b"\\n"),
            // A raw carriage return would be normalized away by the Nickel lexer.
            serde_json::ser::CharEscape::CarriageReturn => writer.write_all(b"\\r"),
            serde_json::ser::CharEscape::Tab => writer.write_all(b"\\t"),
            serde_json::ser::CharEscape::Backspace => writer.write_all(b"\\u{8}"),
            serde_json::ser::CharEscape::FormFeed => writer.write_all(b"\\u{c}"),
            serde_json::ser::CharEscape::AsciiControl(byte) => {
                write!(writer, "\\u{{{byte:x}}}")
            }
        }
    }
}

/// Render `value` as Nickel source that evaluates back to exactly `value`.
pub(crate) fn exact_nickel_literal(
    value: &serde_json::Value,
) -> Result<String, radicle_nickel_eval::NickelError> {
    // Rendering only writes into memory; the message must not quote exported values.
    let render_failure = || radicle_nickel_eval::NickelError::Serialization {
        message: "failed to render exported value as Nickel".to_string(),
        context: None,
    };
    let mut rendered = Vec::new();
    let mut serializer =
        serde_json::Serializer::with_formatter(&mut rendered, NickelLiteralFormatter);
    serde::Serialize::serialize(value, &mut serializer).map_err(|_| render_failure())?;
    String::from_utf8(rendered).map_err(|_| render_failure())
}
