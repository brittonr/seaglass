//! Bounded concurrent read-only `InvokeSource` pool across persistent NDJSON workers.

use seaglass_registry_model::ProviderEndpointDispatcher;

/// Hard upper bound on concurrent persistent worker slots in a `ProcessPortReadPool`.
pub const MAX_READ_POOL_SIZE: u8 = 8;

/// Bounded pool of `1..=8` persistent `ProcessPortHost` workers for concurrent `InvokeSource` reads.
#[derive(Debug)]
pub struct ProcessPortReadPool {
    slots: Vec<std::sync::Arc<super::single::ProcessPortHost>>,
    worker_count: u8,
    next_slot: std::sync::atomic::AtomicUsize,
}

impl ProcessPortReadPool {
    /// Spawn `worker_count` (`1..=8`) persistent workers using fail-closed default resilience.
    pub fn from_config(
        config: seaglass_registry_model::ProcessPortHostConfig,
        worker_count: u8,
    ) -> Result<Self, seaglass_registry_model::ProviderHostError> {
        Self::from_config_with_resilience(
            config,
            worker_count,
            super::recovery::ProcessPortResiliencePolicy::fail_closed(),
        )
    }

    /// Spawn `worker_count` (`1..=8`) persistent workers with an explicit crash-resilience policy.
    pub fn from_config_with_resilience(
        config: seaglass_registry_model::ProcessPortHostConfig,
        worker_count: u8,
        resilience: super::recovery::ProcessPortResiliencePolicy,
    ) -> Result<Self, seaglass_registry_model::ProviderHostError> {
        if worker_count == 0 || worker_count > MAX_READ_POOL_SIZE {
            return Err(seaglass_registry_model::ProviderHostError::Configuration(
                format!("process-port read pool size must be between 1 and {MAX_READ_POOL_SIZE}"),
            ));
        }
        if config.effective_session_mode()
            != seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson
        {
            return Err(seaglass_registry_model::ProviderHostError::Configuration(
                "process-port read pool requires persistent_ndjson session_mode".to_string(),
            ));
        }
        let slot_count = usize::from(worker_count);
        debug_assert!((1..=usize::from(MAX_READ_POOL_SIZE)).contains(&slot_count));
        let mut slots = Vec::with_capacity(slot_count);
        for _ in 0..slot_count {
            let host = super::single::ProcessPortHost::from_config_with_resilience(
                config.clone(),
                resilience,
            )?;
            slots.push(std::sync::Arc::new(host));
        }
        debug_assert_eq!(slots.len(), slot_count);
        Ok(Self {
            slots,
            worker_count,
            next_slot: std::sync::atomic::AtomicUsize::new(0),
        })
    }

    /// Return the configured number of pooled persistent worker slots (`1..=8`).
    pub const fn pool_size(&self) -> u8 {
        self.worker_count
    }

    /// Return the validated provider manifest shared by all pooled workers.
    pub fn manifest(&self) -> Option<&seaglass_registry_model::PluginManifest> {
        self.slots
            .first()
            .map(|slot| super::single::ProcessPortHost::manifest(slot))
    }

    /// Dispatch a read-only `InvokeSource` call using deterministic round-robin slot selection.
    pub fn invoke_source(
        &self,
        request: seaglass_registry_model::SourceRequest,
    ) -> Result<
        seaglass_registry_model::SourceResponse,
        seaglass_registry_model::ProviderDispatchError,
    > {
        let len = self.slots.len();
        debug_assert!(len > 0);
        if len == 0 {
            return Err(seaglass_registry_model::ProviderDispatchError::provider(
                "process-port read pool has no active slots",
            ));
        }
        let raw_index = self
            .next_slot
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            % len;
        let slot_index = u8::try_from(raw_index).map_err(|_| {
            seaglass_registry_model::ProviderDispatchError::provider(
                "process-port read pool slot index out of bounds",
            )
        })?;
        self.invoke_source_on_slot(slot_index, request)
    }

    /// Dispatch a read-only `InvokeSource` call to a specific bounded slot index.
    pub fn invoke_source_on_slot(
        &self,
        slot_index: u8,
        request: seaglass_registry_model::SourceRequest,
    ) -> Result<
        seaglass_registry_model::SourceResponse,
        seaglass_registry_model::ProviderDispatchError,
    > {
        debug_assert!(!request.endpoint.is_empty());
        let slot = self.slots.get(usize::from(slot_index)).ok_or_else(|| {
            seaglass_registry_model::ProviderDispatchError::provider(
                "process-port read pool slot index out of bounds",
            )
        })?;
        slot.source(request)
    }

    /// Return resilience metrics for a specific pool slot, if in bounds.
    pub fn slot_resilience_metrics(
        &self,
        slot_index: u8,
    ) -> Option<super::recovery::ProcessPortResilienceMetrics> {
        self.slots
            .get(usize::from(slot_index))
            .map(|slot| slot.resilience_metrics())
    }

    /// Return the current OS PIDs of all pooled worker children.
    pub fn slot_pids(&self) -> Vec<Option<u32>> {
        self.slots
            .iter()
            .map(|slot| slot.persistent_child_pid())
            .collect()
    }
}
