//! Shared character-length semantics for SQL casts and row validation.

use crate::error::{ExpressionError, Result};
use sqlparser::ast::{CharLengthUnits, DataType};

pub(crate) struct CharacterCastBounds {
    pub length: i64,
    pub pad_to_width: bool,
}

pub(crate) fn character_cast_bounds(data_type: &DataType) -> Result<Option<CharacterCastBounds>> {
    let (length, pad_to_width) = match data_type {
        DataType::Varchar(Some(bound)) | DataType::Char(Some(bound)) => {
            if bound.unit == Some(CharLengthUnits::Octets) {
                return Err(ExpressionError::UnsupportedOperation(
                    "character casts with OCTETS lengths are not implemented; use CHARACTERS".to_string(),
                ));
            }
            (bound.length, matches!(data_type, DataType::Char(_)))
        }
        DataType::String(Some(length)) => (*length, false),
        _ => return Ok(None),
    };
    let length = i64::try_from(length).map_err(|_| ExpressionError::UnsupportedOperation(
        "character cast length must fit a signed 64-bit integer".to_string(),
    ))?;
    Ok(Some(CharacterCastBounds { length, pad_to_width }))
}

pub(crate) fn apply_character_cast_bounds(mut value: String, data_type: &DataType) -> Result<String> {
    let Some(bounds) = character_cast_bounds(data_type)? else { return Ok(value); };
    let width = match usize::try_from(bounds.length) {
        Ok(width) => width,
        // No in-memory string can exceed usize::MAX characters.
        Err(_) if !bounds.pad_to_width => return Ok(value),
        Err(_) => return Err(ExpressionError::EvaluationError(
            "CHAR cast width exceeds this platform's string capacity".to_string(),
        )),
    };
    let mut characters = 0;
    let mut cutoff = None;
    for (index, _) in value.char_indices() {
        if characters == width {
            cutoff = Some(index);
            break;
        }
        characters += 1;
    }
    if let Some(cutoff) = cutoff {
        value.truncate(cutoff);
    }
    if bounds.pad_to_width && characters < width {
        let padding = width - characters;
        value.try_reserve_exact(padding).map_err(|_| ExpressionError::EvaluationError(
            "CHAR cast output exceeds available string capacity".to_string(),
        ))?;
        value.extend(std::iter::repeat_n(' ', padding));
    }
    Ok(value)
}
