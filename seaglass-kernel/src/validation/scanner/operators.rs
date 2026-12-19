//! Operator classification preserves the scanner's deliberately narrow SQL support.

impl super::state::ScanState<'_> {
    pub(super) fn consume_cast(&mut self, chars: &mut super::tokens::Cursor<'_>) {
        if chars.peek() == Some(':') && !self.is_expecting_operand {
            chars.next();
            self.is_cast_type_expected = true;
            self.is_expecting_operand = true;
        } else {
            self.is_complete = false;
        }
    }

    pub(super) fn consume_operator(
        &mut self,
        character: char,
        chars: &mut super::tokens::Cursor<'_>,
    ) {
        match character {
            '(' | ',' | '[' | '+' | '-' | '*' | '/' | '%' | '=' | '<' | '>' => {
                self.is_expecting_operand = true;
            }
            ')' | ']' => self.is_expecting_operand = false,
            '!' if chars.peek().is_some_and(|next| matches!(next, '=' | '~')) => {
                self.is_expecting_operand = true;
                self.consume_negated_regex(chars);
            }
            '~' if !has_unsupported_regex_suffix(chars) => {
                self.is_expecting_operand = true;
            }
            '|' if chars.peek() == Some('|') => {
                chars.next();
                self.is_expecting_operand = true;
            }
            _ => self.is_complete = false,
        }
        self.consume_comparison_suffix(character, chars);
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "cursor traversal uses non-const Peekable and Iterator APIs"
        )
    )]
    fn consume_negated_regex(&mut self, chars: &mut super::tokens::Cursor<'_>) {
        if chars.peek() != Some('~') {
            return;
        }
        chars.next();
        if has_unsupported_regex_suffix(chars) {
            self.is_complete = false;
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "cursor traversal uses non-const Peekable and Iterator APIs"
        )
    )]
    fn consume_comparison_suffix(
        &mut self,
        character: char,
        chars: &mut super::tokens::Cursor<'_>,
    ) {
        let is_comparison = matches!(character, '<' | '>' | '!' | '=');
        if is_comparison && chars.peek() == Some('=') {
            chars.next();
        } else if character == '<' && chars.peek() == Some('>') {
            chars.next();
        }
        let has_comparison_suffix = chars
            .peek()
            .is_some_and(|next| matches!(next, '<' | '>' | '!' | '='));
        if is_comparison && has_comparison_suffix {
            self.is_complete = false;
        }
    }
}

fn has_unsupported_regex_suffix(chars: &mut super::tokens::Cursor<'_>) -> bool {
    chars
        .peek()
        .is_some_and(|next| matches!(next, '~' | '*' | '|'))
}
