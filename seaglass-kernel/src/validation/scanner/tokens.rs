//! Iterator-backed token boundaries avoid arithmetic on UTF-8 byte offsets.

pub(super) struct Cursor<'a> {
    source: &'a str,
    chars: core::iter::Peekable<core::str::CharIndices<'a>>,
}

pub(super) struct Quoted<'a> {
    pub(super) text: &'a str,
    pub(super) has_escaped_quotes: bool,
}

impl<'a> Cursor<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self {
            source,
            chars: source.char_indices().peekable(),
        }
    }

    pub(super) fn next(&mut self) -> Option<(usize, char)> {
        self.chars.next()
    }

    pub(super) fn peek(&mut self) -> Option<char> {
        self.chars.peek().map(|(_, character)| *character)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "Peekable::peek is not const and may advance the underlying iterator"
        )
    )]
    fn position(&mut self) -> usize {
        match self.chars.peek() {
            Some((index, _)) => *index,
            None => self.source.len(),
        }
    }

    pub(super) fn remaining(&mut self) -> &'a str {
        let position = self.position();
        &self.source[position..]
    }

    pub(super) fn skip_comment(&mut self, character: char) -> Option<bool> {
        if character == '-' && self.peek() == Some('-') {
            self.next();
            for (_, next) in self.chars.by_ref() {
                if matches!(next, '\n' | '\r') {
                    break;
                }
            }
            return Some(true);
        }
        if character == '/' && self.peek() == Some('*') {
            self.next();
            return Some(self.skip_block_comment());
        }
        None
    }

    fn skip_block_comment(&mut self) -> bool {
        let mut depth = 1usize;
        while let Some((_, character)) = self.next() {
            if character == '/' && self.peek() == Some('*') {
                self.next();
                let Some(next_depth) = depth.checked_add(1) else {
                    return false;
                };
                depth = next_depth;
                continue;
            }
            if character != '*' || self.peek() != Some('/') {
                continue;
            }
            self.next();
            let Some(next_depth) = depth.checked_sub(1) else {
                return false;
            };
            depth = next_depth;
            if depth == 0 {
                return true;
            }
        }
        false
    }

    pub(super) fn quoted(&mut self, quote: char) -> Option<Quoted<'a>> {
        let start = self.position();
        let mut has_escaped_quotes = false;
        while let Some((index, character)) = self.next() {
            if character != quote {
                continue;
            }
            if self.peek() == Some(quote) {
                self.next();
                has_escaped_quotes = true;
                continue;
            }
            return Some(Quoted {
                text: &self.source[start..index],
                has_escaped_quotes,
            });
        }
        None
    }

    pub(super) fn identifier(&mut self, start: usize) -> &'a str {
        self.consume_while(|next| next.is_alphanumeric() || next == '_');
        let end = self.position();
        &self.source[start..end]
    }

    fn consume_while(&mut self, is_token_character: impl Fn(char) -> bool) {
        while self.peek().is_some_and(&is_token_character) {
            self.next();
        }
    }

    pub(super) fn consume_number(&mut self, start: usize) -> bool {
        self.consume_while(|next| next.is_ascii_digit() || next == '.');
        if self.peek().is_some_and(|next| matches!(next, 'e' | 'E')) {
            self.next();
            if self.peek().is_some_and(|next| matches!(next, '+' | '-')) {
                self.next();
            }
            self.consume_while(|next| next.is_ascii_digit());
        }
        let end = self.position();
        let is_number = self.source[start..end].parse::<f64>().is_ok();
        let has_identifier_suffix = self.peek().is_some_and(is_identifier_start);
        is_number && !has_identifier_suffix
    }
}

pub(super) fn is_identifier_start(character: char) -> bool {
    character.is_alphabetic() || character == '_'
}
