//! Bounded depth-first projection with owned traversal handles and output only.

use preserves::ValueImpl;

const MAX_JSON_PROJECTION_DEPTH: usize = 128;
const PAYLOAD_DEPTH: usize = 2;

pub(super) struct Request {
    pub(super) payload: preserves::Value<preserves::IOValue>,
    pub(super) limits: crate::PreservesLimits,
}

enum Work {
    Visit(preserves::Value<preserves::IOValue>),
    Entry {
        key: preserves::Value<preserves::IOValue>,
        item: preserves::Value<preserves::IOValue>,
    },
    Finish {
        expected_items: usize,
    },
}

enum Frame {
    Array(Vec<serde_json::Value>),
    Object {
        values: serde_json::Map<String, serde_json::Value>,
        pending_key: Option<String>,
    },
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new traversal tasks require explicit scheduling and completion handling; a fallback could silently lose JSON values"
    )
)]
pub(super) fn project(request: Request) -> Result<serde_json::Value, crate::PreservesError> {
    let maximum_depth = request.limits.max_depth.min(MAX_JSON_PROJECTION_DEPTH);
    let mut work = vec![Work::Visit(request.payload)];
    let mut frames = Vec::new();
    let mut result = None;
    while let Some(next) = work.pop() {
        let output = match next {
            Work::Visit(value) => visit(value, &mut work, &mut frames, maximum_depth)?,
            Work::Entry { key, item } => {
                begin_entry(key, &mut frames)?;
                work.push(Work::Visit(item));
                None
            }
            Work::Finish { expected_items } => Some(finish(&mut frames, expected_items)?),
        };
        if let Some(output) = output {
            append(output, &mut frames, &mut result)?;
        }
        // Each pending task represents a distinct value in the bounded source tree.
        debug_assert!(work.len() <= request.limits.max_values);
        debug_assert!(frames.len() <= maximum_depth);
    }
    debug_assert!(frames.is_empty(), "every opened container must be finished");
    result.ok_or_else(|| super::invalid_value("missing JSON projection result"))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new Preserves value classes require an explicit lossless JSON compatibility decision"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "visiting containers pushes traversal tasks and frames into their existing Vec allocations"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "projection mutates Vec stacks, calls non-const value APIs, and propagates Results with the non-const Try trait"
    )
)]
fn visit(
    value: preserves::Value<preserves::IOValue>,
    work: &mut Vec<Work>,
    frames: &mut Vec<Frame>,
    maximum_depth: usize,
) -> Result<Option<serde_json::Value>, crate::PreservesError> {
    debug_assert!(
        maximum_depth <= MAX_JSON_PROJECTION_DEPTH,
        "the caller must clamp the projection depth before visiting"
    );
    debug_assert!(
        !matches!(frames.last(), Some(Frame::Object { pending_key: None, .. })),
        "an object entry must supply its key before visiting its value"
    );
    let actual_depth = frames.len().saturating_add(PAYLOAD_DEPTH);
    if actual_depth > maximum_depth {
        return Err(crate::PreservesError::DepthLimit {
            actual: actual_depth,
            limit: maximum_depth,
        });
    }
    match value.value_class() {
        preserves::ValueClass::Atomic(class) => super::atoms::project(&value, class).map(Some),
        preserves::ValueClass::Compound(preserves::CompoundClass::Record) => {
            super::atoms::record(&value).map(Some)
        }
        preserves::ValueClass::Compound(preserves::CompoundClass::Sequence) => {
            begin_array(&value, work, frames);
            Ok(None)
        }
        preserves::ValueClass::Compound(preserves::CompoundClass::Dictionary) => {
            begin_object(&value, work, frames);
            Ok(None)
        }
        preserves::ValueClass::Compound(preserves::CompoundClass::Set)
        | preserves::ValueClass::Embedded => Err(super::invalid_value(
            "Preserves value is not JSON-compatible",
        )),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "opening an array pushes a frame and extends the existing Vec work stack before reversing its new frontier"
    )
)]
fn begin_array(
    value: &preserves::Value<preserves::IOValue>,
    work: &mut Vec<Work>,
    frames: &mut Vec<Frame>,
) {
    frames.push(Frame::Array(Vec::with_capacity(value.len())));
    work.push(Work::Finish {
        expected_items: value.len(),
    });
    let start = work.len();
    work.extend(value.iter().map(Work::Visit));
    // Preserve source iteration order while consuming the frontier as a stack.
    work[start..].reverse();
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "opening an object pushes a frame and extends the existing Vec work stack before reversing its new frontier"
    )
)]
fn begin_object(
    value: &preserves::Value<preserves::IOValue>,
    work: &mut Vec<Work>,
    frames: &mut Vec<Frame>,
) {
    frames.push(Frame::Object {
        values: serde_json::Map::with_capacity(value.len()),
        pending_key: None,
    });
    work.push(Work::Finish {
        expected_items: value.len(),
    });
    let start = work.len();
    work.extend(value.entries().map(|(key, item)| Work::Entry { key, item }));
    work[start..].reverse();
}

fn begin_entry(
    key: preserves::Value<preserves::IOValue>,
    frames: &mut [Frame],
) -> Result<(), crate::PreservesError> {
    let key = key
        .as_string()
        .ok_or_else(|| super::invalid_value("JSON object key is not a string"))?;
    if let Some(Frame::Object { pending_key, .. }) = frames.last_mut() {
        debug_assert!(
            pending_key.is_none(),
            "previous entry must be completed first"
        );
        *pending_key = Some(key.into_owned());
        return Ok(());
    }
    Err(super::invalid_value("JSON entry requires an object"))
}

fn append(
    output: serde_json::Value,
    frames: &mut [Frame],
    result: &mut Option<serde_json::Value>,
) -> Result<(), crate::PreservesError> {
    match frames.last_mut() {
        Some(Frame::Array(values)) => values.push(output),
        Some(Frame::Object {
            values,
            pending_key,
        }) => {
            let key = pending_key
                .take()
                .ok_or_else(|| super::invalid_value("JSON entry requires a key"))?;
            if values.insert(key, output).is_some() {
                return Err(super::invalid_value("duplicate JSON object key"));
            }
        }
        None => {
            debug_assert!(result.is_none(), "projection has exactly one root");
            *result = Some(output);
        }
    }
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "completion pops and moves the owned frame out of the Vec to assemble output without copying"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new container frames require explicit lossless completion and lifecycle checks; a fallback could discard values"
    )
)]
fn finish(
    frames: &mut Vec<Frame>,
    expected_items: usize,
) -> Result<serde_json::Value, crate::PreservesError> {
    let frame = frames
        .pop()
        .ok_or_else(|| super::invalid_value("JSON completion requires a container"))?;
    match frame {
        Frame::Array(values) => {
            debug_assert_eq!(
                values.len(),
                expected_items,
                "every array item must be projected"
            );
            Ok(serde_json::Value::Array(values))
        }
        Frame::Object {
            values,
            pending_key,
        } => {
            debug_assert!(pending_key.is_none(), "last entry must be completed");
            debug_assert_eq!(
                values.len(),
                expected_items,
                "every object entry must be projected"
            );
            Ok(serde_json::Value::Object(values))
        }
    }
}
