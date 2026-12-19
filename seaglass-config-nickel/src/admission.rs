//! Bounded, iterative admission for authored Nickel source.

/// Default maximum Nickel source nesting depth admitted before evaluation.
pub const DEFAULT_MAX_NICKEL_SOURCE_DEPTH: u32 = 256;
const BLOCK_COMMENT_DELIMITER_BYTES: usize = 2;
const SOURCE_DEPTH_CAPACITY: usize = 256;

const _: () = assert!(usize::BITS >= u32::BITS);

#[derive(Clone, Copy)]
enum StringDelimiter {
    Quoted,
    Multiline(usize),
}

struct SourceScanner<'a> {
    bytes: &'a [u8],
    index: usize,
    depth: usize,
    delimiter: Option<StringDelimiter>,
    // An interpolation resumes its enclosing string when this group closes.
    frames: [Option<StringDelimiter>; SOURCE_DEPTH_CAPACITY],
}

/// Iterative, zero-copy admission, including expressions inside interpolated strings.
pub fn validate_nickel_source_depth(source: &str) -> Result<(), seaglass_nickel_eval::NickelError> {
    debug_assert!(DEFAULT_MAX_NICKEL_SOURCE_DEPTH > 0);
    let mut scanner = SourceScanner {
        bytes: source.as_bytes(),
        index: 0,
        depth: 0,
        delimiter: None,
        frames: [None; SOURCE_DEPTH_CAPACITY],
    };
    scanner.validate()
}

impl SourceScanner<'_> {
    fn validate(&mut self) -> Result<(), seaglass_nickel_eval::NickelError> {
        while self.index < self.bytes.len() {
            debug_assert!(self.depth <= SOURCE_DEPTH_CAPACITY);
            match self.delimiter {
                Some(StringDelimiter::Quoted) => self.scan_quoted()?,
                Some(StringDelimiter::Multiline(percents)) => self.scan_multiline(percents)?,
                None => self.scan_normal()?,
            }
            debug_assert!(self.index <= self.bytes.len());
        }
        Ok(())
    }

    fn scan_normal(&mut self) -> Result<(), seaglass_nickel_eval::NickelError> {
        match self.bytes[self.index] {
            b'"' => self.delimiter = Some(self.opening_delimiter()),
            b'#' => {
                self.skip_line_comment();
                return Ok(());
            }
            b'/' if self.next_byte_is(b'*') => {
                self.skip_block_comment();
                return Ok(());
            }
            b'[' | b'{' | b'(' => self.open_group(None)?,
            b']' | b'}' | b')' => self.close_group(),
            _ => {}
        }
        self.index = self.index.saturating_add(1);
        Ok(())
    }

    fn scan_quoted(&mut self) -> Result<(), seaglass_nickel_eval::NickelError> {
        match self.bytes[self.index] {
            b'\\' => {
                self.index = self.index.saturating_add(2).min(self.bytes.len());
                return Ok(());
            }
            b'%' if self.next_byte_is(b'{') => {
                self.open_group(self.delimiter)?;
                self.index = self.index.saturating_add(2);
                return Ok(());
            }
            b'"' => self.delimiter = None,
            _ => {}
        }
        self.index = self.index.saturating_add(1);
        Ok(())
    }

    fn scan_multiline(&mut self, required: usize) -> Result<(), seaglass_nickel_eval::NickelError> {
        let byte = self.bytes[self.index];
        if byte != b'"' && byte != b'%' {
            self.index = self.index.saturating_add(1);
            return Ok(());
        }
        let start = self.index.saturating_add(usize::from(byte == b'"'));
        let mut end = start;
        while self.bytes.get(end) == Some(&b'%') {
            end = end.saturating_add(1);
        }
        let percents = end.saturating_sub(start);
        if percents >= required && self.bytes.get(end) == Some(&b'{') {
            self.open_group(self.delimiter)?;
            end = end.saturating_add(1);
        } else if byte == b'"' && percents >= required {
            self.delimiter = None;
        }
        self.index = end;
        Ok(())
    }

    const fn opening_delimiter(&self) -> StringDelimiter {
        debug_assert!(self.index < self.bytes.len());
        let mut cursor = self.index;
        let mut percents = 0usize;
        while cursor > 0 {
            let prev = cursor.saturating_sub(1);
            if self.bytes[prev] != b'%' {
                break;
            }
            percents = percents.saturating_add(1);
            cursor = prev;
        }
        if percents == 0 {
            return StringDelimiter::Quoted;
        }
        let name_end = cursor;
        debug_assert!(name_end <= self.index);
        while cursor > 0 {
            let prev = cursor.saturating_sub(1);
            if !is_identifier_byte(self.bytes[prev]) {
                break;
            }
            cursor = prev;
        }
        let name_len = name_end.saturating_sub(cursor);
        if name_len == 1 && self.bytes[cursor] == b'm' {
            return StringDelimiter::Multiline(percents);
        }
        if name_len < 2 {
            return StringDelimiter::Quoted;
        }
        let has_alpha_prefix = self.bytes[cursor].is_ascii_alphabetic();
        let has_s_tag_suffix = self.bytes[name_end.saturating_sub(2)] == b'-'
            && self.bytes[name_end.saturating_sub(1)] == b's';
        if has_alpha_prefix && has_s_tag_suffix {
            StringDelimiter::Multiline(percents)
        } else {
            StringDelimiter::Quoted
        }
    }

    fn open_group(
        &mut self,
        resume: Option<StringDelimiter>,
    ) -> Result<(), seaglass_nickel_eval::NickelError> {
        let depth = self
            .depth
            .checked_add(1)
            .ok_or_else(|| nickel_source_error("Nickel nesting depth overflow"))?;
        if depth > SOURCE_DEPTH_CAPACITY {
            return Err(nickel_source_error(&format!(
                "Nickel source nesting depth is {depth}, limit is {DEFAULT_MAX_NICKEL_SOURCE_DEPTH}"
            )));
        }
        self.frames[self.depth] = resume;
        self.depth = depth;
        self.delimiter = None;
        Ok(())
    }

    fn close_group(&mut self) {
        if let Some(depth) = self.depth.checked_sub(1) {
            self.depth = depth;
            self.delimiter = self.frames[depth].take();
        }
    }

    const fn skip_line_comment(&mut self) {
        while self.index < self.bytes.len() {
            let is_newline = self.bytes[self.index] == b'\n';
            self.index = self.index.saturating_add(1);
            if is_newline {
                return;
            }
        }
    }

    const fn skip_block_comment(&mut self) {
        let mut cursor = self.index.saturating_add(BLOCK_COMMENT_DELIMITER_BYTES);
        while cursor.saturating_add(1) < self.bytes.len() {
            if self.bytes[cursor] == b'*' && self.bytes[cursor.saturating_add(1)] == b'/' {
                self.index = cursor.saturating_add(BLOCK_COMMENT_DELIMITER_BYTES);
                return;
            }
            cursor = cursor.saturating_add(1);
        }
        self.index = self.bytes.len();
    }

    const fn next_byte_is(&self, expected: u8) -> bool {
        let next = self.index.saturating_add(1);
        next < self.bytes.len() && self.bytes[next] == expected
    }
}

const fn is_identifier_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'\'')
}

fn nickel_source_error(message: &str) -> seaglass_nickel_eval::NickelError {
    seaglass_nickel_eval::NickelError::Evaluation {
        message: message.to_string(),
        location: None,
        diagnostic_context: None,
    }
}

#[cfg(test)]
mod tests;
