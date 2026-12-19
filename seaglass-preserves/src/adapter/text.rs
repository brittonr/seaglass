/// Escape raw control characters the text writer leaves in string atoms.
///
/// The writer escapes backslash, backspace, form feed, newline, carriage return, and tab,
/// but writes other C0 controls raw. Preserves text accepts `\uXXXX` for them, and the
/// review text (which `convert` can publish as a `.pr` file) must not contain a NUL, BEL,
/// or terminal escape sequence.
pub(super) fn projection_controls(source: String) -> String {
    if !source
        .chars()
        .any(|character| character.is_control() && character != '\n')
    {
        return source;
    }
    let mut escaped = String::with_capacity(source.len());
    for character in source.chars() {
        if character == '\n' {
            escaped.push(character);
        } else if character.is_control() {
            escaped.push_str(&format!("\\u{:04x}", u32::from(character)));
        } else {
            escaped.push(character);
        }
    }
    escaped
}
