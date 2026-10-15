//! Runtime-backed adapter for selected execution commands.

/// Concrete runtime adapter selected by web and compatibility composition roots.
#[derive(Debug, Default, Clone, Copy)]
pub struct RuntimeAdapter;

impl seaglass_command_model::execution::Port for RuntimeAdapter {
    fn initialize(&mut self) -> Result<(), seaglass_command_model::execution::Error> {
        let result = seaglass_runtime::export::try_init_transformations().map_err(|error| {
            seaglass_command_model::execution::Error::Initialization {
                reason: error.to_string(),
            }
        });
        if let Err(error) = &result {
            tracing::error!("{error}");
        }
        result
    }

    fn execute_node(
        &mut self,
        state: &mut dyn seaglass_command_model::StateAccess,
        request: &seaglass_command_model::execution::NodeRequest,
    ) -> Result<
        seaglass_command_model::execution::NodeResult,
        seaglass_command_model::execution::Error,
    > {
        debug_assert!(!request.node_id.is_empty());
        debug_assert!(!request.node_id.contains('\0'));
        let result = seaglass_runtime::export::reapply_node_transformations_at(
            state.write(),
            request.node_index,
            request.timestamp,
        )
        .map(|_| seaglass_command_model::execution::NodeResult {
            node_id: request.node_id.clone(),
            output_changed: true,
        })
        .map_err(|error| seaglass_command_model::execution::Error::Node {
            node_id: request.node_id.clone(),
            reason: crate::display::column_type_logic::with_type_mismatch_guidance(
                &error.to_string(),
            ),
        });

        match &result {
            Ok(_) => tracing::info!("Node '{}' completed", request.node_id),
            Err(error) => tracing::error!("{error}"),
        }
        result
    }
}
