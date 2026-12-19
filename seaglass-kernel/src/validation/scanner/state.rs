//! Dependency accumulation and context shared by lexical token classes.

pub(super) struct ScanState<'a> {
    columns: super::super::WhereClauseColumnSet,
    pending: Option<PendingColumn<'a>>,
    is_expecting_segment: bool,
    pub(super) is_complete: bool,
    is_previous_tilde: bool,
    pub(super) is_expecting_operand: bool,
    pub(super) is_cast_type_expected: bool,
    is_similar_to_expected: bool,
    is_binary_not: bool,
}

struct PendingColumn<'a> {
    name: alloc::borrow::Cow<'a, str>,
    is_keyword: bool,
}

pub(super) struct Identifier<'a> {
    pub(super) name: &'a str,
    pub(super) remaining: &'a str,
}

impl<'a> ScanState<'a> {
    pub(super) const fn new() -> Self {
        Self {
            columns: super::super::WhereClauseColumnSet::new(),
            pending: None,
            is_expecting_segment: false,
            is_complete: true,
            is_previous_tilde: false,
            is_expecting_operand: true,
            is_cast_type_expected: false,
            is_similar_to_expected: false,
            is_binary_not: false,
        }
    }

    pub(super) fn prepare_token(&mut self, character: char) {
        let is_identifier = super::tokens::is_identifier_start(character);
        if self.is_similar_to_expected && !is_identifier {
            self.is_complete = false;
            self.is_similar_to_expected = false;
        }
        if self.is_binary_not && !is_identifier {
            self.is_binary_not = false;
        }
        let is_operator = matches!(
            character,
            '~' | '*' | '/' | '+' | '-' | '%' | '=' | '<' | '>' | '!' | '|'
        );
        if self.is_previous_tilde && is_operator {
            self.is_complete = false;
        }
        self.is_previous_tilde = character == '~';
        if self.is_cast_type_expected && !is_identifier {
            self.is_complete = false;
            self.is_cast_type_expected = false;
        }
    }

    pub(super) fn consume_quoted(&mut self, quote: char, quoted: super::tokens::Quoted<'a>) {
        if quote == '\'' {
            self.flush_column(false);
            self.is_expecting_operand = false;
            self.finish_qualification();
            return;
        }
        if quoted.text.is_empty() {
            self.is_complete = false;
        }
        let (pair, replacement) = if quote == '"' {
            ("\"\"", "\"")
        } else {
            ("``", "`")
        };
        let name = if quoted.has_escaped_quotes {
            alloc::borrow::Cow::Owned(quoted.text.replace(pair, replacement))
        } else {
            alloc::borrow::Cow::Borrowed(quoted.text)
        };
        self.push_segment(name, false);
        self.is_expecting_operand = false;
    }

    pub(super) fn consume_identifier(&mut self, identifier: Identifier<'a>) {
        let Identifier { name, remaining } = identifier;
        let can_be_similar_operator = !self.is_expecting_operand || self.is_binary_not;
        let is_similar_operator = name.eq_ignore_ascii_case("SIMILAR")
            && !self.is_expecting_segment
            && can_be_similar_operator;
        let is_to_operator = name.eq_ignore_ascii_case("TO")
            && self.is_similar_to_expected
            && !self.is_expecting_segment;
        if self.is_similar_to_expected && !is_to_operator {
            self.is_complete = false;
        }
        self.is_similar_to_expected = is_similar_operator;
        self.is_binary_not = name.eq_ignore_ascii_case("NOT") && !self.is_expecting_operand;
        if self.is_cast_type_expected {
            self.is_cast_type_expected = false;
            self.is_expecting_operand = false;
            return;
        }
        // A conjunction requiring an operand is ambiguous, not a column followed by a name.
        let is_conjunction = name.eq_ignore_ascii_case("AND") || name.eq_ignore_ascii_case("OR");
        let has_following_identifier = remaining
            .trim_start()
            .chars()
            .next()
            .is_some_and(super::tokens::is_identifier_start);
        let is_malformed_conjunction =
            self.is_expecting_operand && is_conjunction && has_following_identifier;
        if is_malformed_conjunction {
            self.is_complete = false;
        }
        let is_operator = is_malformed_conjunction || is_similar_operator || is_to_operator;
        let has_keyword_context = !self.is_expecting_operand || !is_contextual_keyword(name);
        let is_keyword = is_operator || (is_keyword(name) && has_keyword_context);
        self.push_segment(alloc::borrow::Cow::Borrowed(name), is_keyword);
        self.is_expecting_operand = is_keyword && !is_value_keyword(name);
    }

    pub(super) fn consume_qualification(&mut self, character: char, next: Option<char>) -> bool {
        if character != '.' {
            return false;
        }
        if !next.is_some_and(|next| next.is_ascii_digit()) {
            if self.pending.is_none() || self.is_expecting_segment {
                self.is_complete = false;
            }
            self.is_expecting_segment = true;
            self.is_expecting_operand = true;
            return true;
        }
        if self.pending.is_some() || self.is_expecting_segment {
            self.is_complete = false;
        }
        false
    }

    pub(super) fn finish_qualification(&mut self) {
        if self.is_expecting_segment {
            self.is_complete = false;
            self.is_expecting_segment = false;
        }
    }

    pub(super) fn flush_column(&mut self, is_function: bool) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        if !is_function && !pending.is_keyword {
            self.columns.insert(pending.name.into_owned());
        }
    }

    fn push_segment(&mut self, segment: alloc::borrow::Cow<'a, str>, is_keyword: bool) {
        if self.is_expecting_segment {
            if let Some(pending) = self.pending.as_mut() {
                let name = pending.name.to_mut();
                name.push('.');
                name.push_str(&segment);
                self.is_expecting_segment = false;
                return;
            }
        }
        self.flush_column(false);
        self.pending = Some(PendingColumn {
            name: segment,
            is_keyword,
        });
    }

    pub(super) fn finish(mut self, clause: &str) -> (super::super::WhereClauseColumnSet, bool) {
        let has_unfinished_token = self.is_expecting_segment || self.is_previous_tilde;
        let has_unfinished_operator = self.is_cast_type_expected || self.is_similar_to_expected;
        let has_missing_operand = self.is_expecting_operand && !clause.trim().is_empty();
        if has_unfinished_token || has_unfinished_operator || has_missing_operand {
            self.is_complete = false;
        }
        self.flush_column(false);
        (self.columns, self.is_complete)
    }
}

fn is_keyword(token: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "AND", "OR", "NOT", "IN", "MATCHES", "IS", "NULL", "LIKE", "ILIKE", "BETWEEN", "TRUE",
        "FALSE", "AS", "ESCAPE", "CASE", "WHEN", "THEN", "ELSE", "END", "DISTINCT",
    ];
    KEYWORDS.iter().any(|word| token.eq_ignore_ascii_case(word))
}

fn is_contextual_keyword(token: &str) -> bool {
    const CONTEXTUAL: &[&str] = &[
        "AND", "OR", "IN", "MATCHES", "IS", "LIKE", "ILIKE", "BETWEEN", "AS", "ESCAPE",
    ];
    CONTEXTUAL
        .iter()
        .any(|word| token.eq_ignore_ascii_case(word))
}

fn is_value_keyword(token: &str) -> bool {
    ["TRUE", "FALSE", "NULL", "END"]
        .iter()
        .any(|word| token.eq_ignore_ascii_case(word))
}
