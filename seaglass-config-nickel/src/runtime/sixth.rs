/// Nickel's advice for an extra field, which tells authors to loosen a contract they
/// do not own; replaced by the fields the contract accepts.
const NICKEL_LOOSEN_CONTRACT_ADVICE: [&str; 2] = [
    "= The record contract might also be too strict.",
    "Append `, ..` at the end of the record contract",
];

/// Nickel source that defines the record contracts a value was checked against.
#[derive(Clone, Copy)]
struct ContractText<'a>(&'a str);

/// Name the fields a record contract accepts when a value has an extra field, with a
/// did-you-mean when one is close. Withheld diagnostics are left alone.
fn explain_extra_field(
    error: seaglass_nickel_eval::NickelError,
    contract_source: ContractText<'_>,
) -> seaglass_nickel_eval::NickelError {
    debug_assert!(
        !NICKEL_LOOSEN_CONTRACT_ADVICE[0].is_empty(),
        "advice filter pattern must not be empty"
    );
    let seaglass_nickel_eval::NickelError::ContractViolation {
        message,
        contract,
        location,
        diagnostic_context,
    } = error
    else {
        return error;
    };
    let explained = match extra_field_explanation(&message, contract_source) {
        Some(explanation) => {
            debug_assert!(
                !explanation.is_empty(),
                "extra field explanation must not be empty"
            );
            let kept: Vec<&str> = message
                .lines()
                .filter(|line| {
                    !NICKEL_LOOSEN_CONTRACT_ADVICE
                        .iter()
                        .any(|advice| line.contains(advice))
                })
                .collect();
            format!("{}\n    = {explanation}", kept.join("\n").trim_end())
        }
        None => message,
    };
    seaglass_nickel_eval::NickelError::ContractViolation {
        message: explained,
        contract,
        location,
        diagnostic_context,
    }
}

/// Pure: "Fields allowed here: ...; did you mean `x`?" for an `extra field` diagnostic
/// whose record contract is defined in `contract_source`.
fn extra_field_explanation(message: &str, contract_source: ContractText<'_>) -> Option<String> {
    if message.starts_with(REDACTED_AUTHORED_MARKER) {
        return None;
    }
    let extra = extra_field_name(message)?;
    let fields = message
        .split(|character: char| !character.is_ascii_alphanumeric() && character != '_')
        .filter(|word| word.starts_with('_') && word.len() > 1)
        .find_map(|name| record_contract_fields(contract_source, name))?;
    let mut explanation = format!("Fields allowed here: {}", fields.join(", "));
    if let Some(close) =
        seaglass_kernel::suggest::closest_name(extra, fields.iter().map(String::as_str))
    {
        explanation.push_str(&format!("; did you mean `{close}`?"));
    }
    Some(explanation)
}

/// Pure: `X` in Nickel's "extra field `X`".
fn extra_field_name(message: &str) -> Option<&str> {
    const OPENER: &str = "extra field `";
    let start = message.find(OPENER)?.saturating_add(OPENER.len());
    let rest = message.get(start..)?;
    rest.get(..rest.find('`')?)
}

/// Pure: the field names of `name = { field | ..., ... }` in `contract_source`.
fn record_contract_fields(contract_source: ContractText<'_>, name: &str) -> Option<Vec<String>> {
    debug_assert!(!name.is_empty(), "contract name must not be empty");
    let opener = format!("{name} = {{");
    let body_start = contract_source
        .0
        .find(&opener)?
        .saturating_add(opener.len());
    debug_assert!(
        body_start <= contract_source.0.len(),
        "contract body start must stay within source bounds"
    );
    let body = contract_source.0.get(body_start..)?;
    let mut fields = Vec::with_capacity(
        body.lines()
            .take_while(|line| !line.trim().starts_with('}'))
            .count(),
    );
    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('}') {
            break;
        }
        let Some((field, _)) = trimmed.split_once(" |") else {
            continue;
        };
        if !field.is_empty()
            && field
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_')
        {
            fields.push(field.to_string());
        }
    }
    (!fields.is_empty()).then_some(fields)
}

#[cfg(test)]
mod extra_field_tests {
    use super::*;

    const CONTRACT: &str = "  _ValidationStrict = {\n    name | _NonEmptyString,\n    expression | String | optional,\n    mode | _ValidationMode | optional,\n  },\n";

    #[test]
    fn unlisted_key_lists_allowed_members() {
        let message = "error: contract broken by the value of `validations`\n       extra field `fail_mode`\n312 │ validations | Array _ValidationStrict | optional,\n    = Have you misspelled a field?\n    = The record contract might also be too strict. By default, record contracts exclude any field which is not listed.\n      Append `, ..` at the end of the record contract, as in `{some_field | SomeContract, ..}`, to make it accept extra fields.";
        let explained = explain_extra_field(
            seaglass_nickel_eval::NickelError::ContractViolation {
                message: message.to_string(),
                contract: "PipelineStrict".to_string(),
                location: None,
                diagnostic_context: None,
            },
            ContractText(CONTRACT),
        );
        let seaglass_nickel_eval::NickelError::ContractViolation { message, .. } = explained else {
            panic!("variant changed");
        };
        assert!(
            message.ends_with("= Fields allowed here: name, expression, mode"),
            "{message}"
        );
        assert!(!message.contains("Append `, ..`"), "{message}");
        assert!(
            message.contains("Have you misspelled a field?"),
            "{message}"
        );
        // A close name gets a suggestion; a withheld diagnostic gets nothing.
        let typo = extra_field_explanation(
            "extra field `expresion` _ValidationStrict",
            ContractText(CONTRACT),
        );
        assert_eq!(
            typo.as_deref(),
            Some("Fields allowed here: name, expression, mode; did you mean `expression`?")
        );
        assert_eq!(
            extra_field_explanation(
                &format!("{REDACTED_AUTHORED_MARKER}contract"),
                ContractText(CONTRACT)
            ),
            None
        );
    }
}
