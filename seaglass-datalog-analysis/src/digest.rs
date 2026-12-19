//! Canonical BLAKE3 encodings for snapshot facts and programs.
//!
//! Each encoding is domain-separated, length-prefixed and tag-prefixed so two
//! different inputs cannot share an encoding.

/// Canonicalization of a supplied relation's facts.
pub const FACTS_CANONICALIZATION: &str = "seaglass.datalog-analysis.facts.v1";
/// Canonicalization of an analysis program.
pub const PROGRAM_CANONICALIZATION: &str = "seaglass.datalog-analysis.program.v1";

const TAG_NULL: u8 = 0;
const TAG_UNAVAILABLE: u8 = 1;
const TAG_ABSENT: u8 = 6;
const TAG_PRESENT: u8 = 7;
const TAG_VAR: u8 = 8;
const TAG_IGNORE: u8 = 9;
const TAG_ATOM: u8 = 10;
const TAG_EQUAL: u8 = 11;
const TAG_NOT_EQUAL: u8 = 12;
const TAG_NEGATED: u8 = 13;

/// Streaming canonical encoder.
pub(crate) struct Encoder {
    hasher: blake3::Hasher,
}

impl Encoder {
    pub(crate) fn new(domain: &str) -> Self {
        let mut encoder = Self {
            hasher: blake3::Hasher::new(),
        };
        encoder.text(domain);
        encoder
    }

    pub(crate) fn tag(&mut self, tag: u8) {
        self.hasher.update(&[tag]);
    }

    pub(crate) fn number(&mut self, number: u64) {
        self.hasher.update(&number.to_le_bytes());
    }

    pub(crate) fn text(&mut self, text: &str) {
        self.number(text.len() as u64);
        self.hasher.update(text.as_bytes());
    }

    pub(crate) fn optional(&mut self, number: Option<u64>) {
        let Some(number) = number else {
            self.tag(TAG_ABSENT);
            return;
        };
        self.tag(TAG_PRESENT);
        self.number(number);
    }

    pub(crate) fn column_type(&mut self, column: crate::domain::ValueType) {
        self.tag(column as u8);
    }

    pub(crate) fn value(&mut self, value: &crate::domain::Value) {
        let Some(column) = value.value_type() else {
            self.tag(absent_tag(value));
            return;
        };
        self.column_type(column);
        match value {
            crate::domain::Value::Int(number) => {
                self.hasher.update(&number.to_le_bytes());
            }
            crate::domain::Value::Text(text) => self.text(text),
            crate::domain::Value::Bool(flag) => self.tag(u8::from(*flag)),
            crate::domain::Value::Record(record) => {
                self.number(u64::from(record.input));
                self.number(u64::from(record.position));
            }
            crate::domain::Value::Null | crate::domain::Value::Unavailable => {}
        }
    }

    pub(crate) fn finish(&self) -> String {
        self.hasher.finalize().to_hex().to_string()
    }
}

/// Tag of a value outside the domain.
const fn absent_tag(value: &crate::domain::Value) -> u8 {
    if matches!(value, crate::domain::Value::Unavailable) {
        return TAG_UNAVAILABLE;
    }
    TAG_NULL
}

/// Digest of a program's canonical encoding.
pub(crate) fn program(program: &crate::fragment::Program) -> String {
    let mut encoder = Encoder::new(PROGRAM_CANONICALIZATION);
    encoder.number(u64::from(program.schema_version));
    for decls in [&program.inputs, &program.derived] {
        encoder.number(decls.len() as u64);
        for decl in decls {
            encoder.text(&decl.name);
            encoder.number(decl.columns.len() as u64);
            decl.columns.iter().for_each(|column| encoder.column_type(*column));
        }
    }
    encoder.number(program.rules.len() as u64);
    for rule in &program.rules {
        encoder.text(&rule.id);
        encode_atom(&mut encoder, &rule.head);
        encoder.number(rule.body.len() as u64);
        rule.body.iter().for_each(|literal| encode_literal(&mut encoder, literal));
    }
    encoder.number(program.violations.len() as u64);
    program.violations.iter().for_each(|name| encoder.text(name));
    let digest = encoder.finish();
    debug_assert_eq!(digest.len(), blake3::OUT_LEN.saturating_mul(2));
    debug_assert!(digest.bytes().all(|byte| byte.is_ascii_hexdigit()));
    digest
}

pub(crate) fn encode_literal(encoder: &mut Encoder, literal: &crate::fragment::Literal) {
    let (tag, terms, atom) = match literal {
        crate::fragment::Literal::Atom(atom) => (TAG_ATOM, None, Some(atom)),
        crate::fragment::Literal::Equal(left, right) => (TAG_EQUAL, Some((left, right)), None),
        crate::fragment::Literal::NotEqual(left, right) => (TAG_NOT_EQUAL, Some((left, right)), None),
        crate::fragment::Literal::Negated(atom) => (TAG_NEGATED, None, Some(atom)),
    };
    encoder.tag(tag);
    if let Some(atom) = atom {
        encode_atom(encoder, atom);
    }
    if let Some((left, right)) = terms {
        encode_term(encoder, left);
        encode_term(encoder, right);
    }
}

fn encode_atom(encoder: &mut Encoder, atom: &crate::fragment::Atom) {
    encoder.text(&atom.relation);
    encoder.number(atom.terms.len() as u64);
    atom.terms.iter().for_each(|term| encode_term(encoder, term));
    let Some(name) = &atom.record else {
        encoder.tag(TAG_ABSENT);
        return;
    };
    encoder.tag(TAG_PRESENT);
    encoder.text(name);
}

fn encode_term(encoder: &mut Encoder, term: &crate::fragment::Term) {
    let crate::fragment::Term::Var(name) = term else {
        let crate::fragment::Term::Const(value) = term else {
            encoder.tag(TAG_IGNORE);
            return;
        };
        encoder.value(value);
        return;
    };
    encoder.tag(TAG_VAR);
    encoder.text(name);
}
