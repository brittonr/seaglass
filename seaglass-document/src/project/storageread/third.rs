#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn materialize_ports(
    doc: &automerge::AutoCommit,
    list: &automerge::ObjId,
    expected_direction: seaglass_types::pipeline::port::PortDirection,
) -> Result<Vec<seaglass_types::pipeline::port::Port>, crate::common::error::DocumentError> {
    let item_total = list_length(doc, list);
    let mut items = Vec::with_capacity(item_total);

    for item_index in 0..item_total {
        let item_obj = get_list_map(doc, list, item_index)?.ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!("port at index {item_index} is not a map"))
        })?;

        let id = require_port_id(doc, &item_obj, item_index)?;
        let label = require_port_label(doc, &item_obj, item_index)?;
        let type_tag = require_port_type_tag(doc, &item_obj, item_index)?;
        let dir_str = require_port_direction_string(doc, &item_obj, item_index)?;
        let direction = parse_port_direction(&dir_str, item_index)?;

        let port = seaglass_types::pipeline::port::Port {
            id: materialized_port_id(id),
            label,
            type_tag,
            direction,
        };
        validate_materialized_port(&port, expected_direction)?;
        items.push(port);
    }

    Ok(items)
}

fn require_port_id(
    doc: &automerge::AutoCommit,
    item_obj: &automerge::ObjId,
    item_index: usize,
) -> Result<u64, crate::common::error::DocumentError> {
    get_u64(doc, item_obj, crate::project::graph_schema::PORT_ID)?.ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!(
            "editor graph port id missing at index {item_index}"
        ))
    })
}

fn require_port_label(
    doc: &automerge::AutoCommit,
    item_obj: &automerge::ObjId,
    item_index: usize,
) -> Result<String, crate::common::error::DocumentError> {
    get_string(doc, item_obj, crate::project::graph_schema::PORT_LABEL)?.ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!(
            "editor graph port label missing at index {item_index}"
        ))
    })
}

fn require_port_type_tag(
    doc: &automerge::AutoCommit,
    item_obj: &automerge::ObjId,
    item_index: usize,
) -> Result<String, crate::common::error::DocumentError> {
    get_string(doc, item_obj, crate::project::graph_schema::TYPE_TAG)?.ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!(
            "editor graph port type tag missing at index {item_index}"
        ))
    })
}

fn require_port_direction_string(
    doc: &automerge::AutoCommit,
    item_obj: &automerge::ObjId,
    item_index: usize,
) -> Result<String, crate::common::error::DocumentError> {
    get_string(doc, item_obj, crate::project::graph_schema::DIRECTION)?.ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!(
            "editor graph port direction missing at index {item_index}"
        ))
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn parse_port_direction(
    direction: &str,
    item_index: usize,
) -> Result<seaglass_types::pipeline::port::PortDirection, crate::common::error::DocumentError> {
    match direction {
        crate::project::graph_schema::DIR_INPUT => Ok(seaglass_types::pipeline::port::PortDirection::Input),
        crate::project::graph_schema::DIR_OUTPUT => Ok(seaglass_types::pipeline::port::PortDirection::Output),
        _ => Err(crate::common::error::DocumentError::MaterializeError(format!(
            "editor graph port direction '{direction}' is invalid at index {item_index}"
        ))),
    }
}

fn materialized_port_id(raw_id: u64) -> seaglass_types::pipeline::port::PortId {
    seaglass_types::pipeline::port::PortId(raw_id)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn validate_materialized_port(
    port: &seaglass_types::pipeline::port::Port,
    expected_direction: seaglass_types::pipeline::port::PortDirection,
) -> Result<(), crate::common::error::DocumentError> {
    if port.id.is_null() {
        return Err(crate::common::error::DocumentError::MaterializeError(
            "editor graph port id must not be null".to_string(),
        ));
    }

    if port.label.is_empty() {
        return Err(crate::common::error::DocumentError::MaterializeError(
            "editor graph port label must not be empty".to_string(),
        ));
    }

    if port.type_tag.is_empty() {
        return Err(crate::common::error::DocumentError::MaterializeError(
            "editor graph port type tag must not be empty".to_string(),
        ));
    }

    if port.direction != expected_direction {
        return Err(crate::common::error::DocumentError::MaterializeError(format!(
            "editor graph port direction '{}' does not match stored list '{}': {}",
            port_direction_name(port.direction),
            port_direction_name(expected_direction),
            port.id
        )));
    }

    Ok(())
}

const fn port_direction_name(direction: seaglass_types::pipeline::port::PortDirection) -> &'static str {
    match direction {
        seaglass_types::pipeline::port::PortDirection::Input => crate::project::graph_schema::DIR_INPUT,
        seaglass_types::pipeline::port::PortDirection::Output => crate::project::graph_schema::DIR_OUTPUT,
    }
}
