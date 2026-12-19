//! Outbound/inbound data-plane payload staging and decoding for `ProcessPortHost`.

/// RAII guard keeping an outbound `0600` file or sealed Linux `memfd` alive across one RPC.
#[derive(Debug)]
pub(crate) enum OutboundHandoffGuard {
    File(super::staging::OutboundHandoffFile),
    Memfd(super::memfd::OutboundSealedFd),
}

impl OutboundHandoffGuard {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "delegates to PathBuf::to_str and String deref which are not const fn"
        )
    )]
    fn ref_str(&self) -> Result<&str, String> {
        match self {
            Self::File(file) => file.path_str(),
            Self::Memfd(memfd) => Ok(memfd.self_fd_path()),
        }
    }

    pub(crate) fn inherited_fd(&self) -> Option<std::ffi::c_int> {
        match self {
            Self::File(_) => None,
            Self::Memfd(memfd) => memfd.raw_fd(),
        }
    }
}

impl super::single::ProcessPortHost {
    pub(crate) fn prepare_outbound_payload(
        &self,
        input: &seaglass_registry_model::DataPlanePayload,
        effective_limits: seaglass_registry_model::AbiLimits,
    ) -> Result<
        (
            seaglass_registry_model::ProcessPortPayload,
            Option<OutboundHandoffGuard>,
        ),
        seaglass_registry_model::ProviderDispatchError,
    > {
        debug_assert!(effective_limits.max_payload_bytes > 0);
        seaglass_registry_model::validate_data_plane_payload(input, effective_limits).map_err(
            |error| seaglass_registry_model::ProviderDispatchError::provider(error.message),
        )?;
        match input.bytes.as_deref() {
            Some(bytes)
                if u64::try_from(bytes.len())
                    .is_ok_and(|len| len > self.inline_payload_threshold_bytes) =>
            {
                let (wire, handoff) = self.stage_outbound_handoff(input, bytes)?;
                debug_assert!(wire.artifact_ref.is_some());
                Ok((wire, Some(handoff)))
            }
            Some(_) | None => {
                let wire = seaglass_registry_model::ProcessPortPayload::from_data_plane(input)
                    .map_err(|error| {
                        seaglass_registry_model::ProviderDispatchError::provider(error.message)
                    })?;
                debug_assert!(wire.artifact_ref.is_none());
                Ok((wire, None))
            }
        }
    }

    fn stage_outbound_handoff(
        &self,
        input: &seaglass_registry_model::DataPlanePayload,
        bytes: &[u8],
    ) -> Result<
        (
            seaglass_registry_model::ProcessPortPayload,
            OutboundHandoffGuard,
        ),
        seaglass_registry_model::ProviderDispatchError,
    > {
        debug_assert!(!input.data_hash.is_empty());
        let actual_len = u64::try_from(bytes.len()).map_err(|_| {
            seaglass_registry_model::ProviderDispatchError::provider(
                "data-plane byte_count exceeds u64 bounds",
            )
        })?;
        if input.byte_count != actual_len {
            return Err(seaglass_registry_model::ProviderDispatchError::provider(
                "data-plane byte_count does not match inline bytes",
            ));
        }
        if seaglass_registry_model::process_port_blake3_hex(bytes) != input.data_hash {
            return Err(seaglass_registry_model::ProviderDispatchError::provider(
                "data-plane data_hash does not match inline bytes",
            ));
        }
        let is_memfd_outbound = self.handoff_transport
            == seaglass_registry_model::ProcessPortHandoffTransport::MemfdSealed
            && self.session_mode == seaglass_registry_model::ProcessPortSessionMode::SingleShot;
        let (handoff, wire_transport) = if is_memfd_outbound {
            let memfd = super::memfd::OutboundSealedFd::create(bytes)
                .map_err(seaglass_registry_model::ProviderDispatchError::provider)?;
            (
                OutboundHandoffGuard::Memfd(memfd),
                Some(seaglass_registry_model::ProcessPortHandoffTransport::MemfdSealed),
            )
        } else {
            let file = super::staging::OutboundHandoffFile::create(
                self.handoff_dir.as_deref(),
                input.format,
                bytes,
            )
            .map_err(seaglass_registry_model::ProviderDispatchError::provider)?;
            (OutboundHandoffGuard::File(file), None)
        };
        let artifact_ref = handoff
            .ref_str()
            .map_err(seaglass_registry_model::ProviderDispatchError::provider)?
            .to_string();
        let wire = seaglass_registry_model::ProcessPortPayload {
            format: input.format,
            bytes_base64: None,
            artifact_ref: Some(artifact_ref),
            row_count: input.row_count,
            byte_count: input.byte_count,
            schema_hash: input.schema_hash.clone(),
            data_hash: input.data_hash.clone(),
            batch_index: None,
            is_final: None,
            handoff_transport: wire_transport,
        };
        seaglass_registry_model::validate_process_port_payload(&wire).map_err(|error| {
            seaglass_registry_model::ProviderDispatchError::provider(error.message)
        })?;
        debug_assert!(wire.bytes_base64.is_none());
        Ok((wire, handoff))
    }

    pub(crate) fn decode_inbound_payload(
        &self,
        output: seaglass_registry_model::ProcessPortPayload,
        effective_limits: seaglass_registry_model::AbiLimits,
        op_name: &str,
        expected_child_pid: Option<u32>,
    ) -> Result<
        seaglass_registry_model::DataPlanePayload,
        seaglass_registry_model::ProviderDispatchError,
    > {
        debug_assert!(!op_name.is_empty());
        if !matches!(
            output.format,
            seaglass_registry_model::DataPlaneFormat::Parquet
                | seaglass_registry_model::DataPlaneFormat::ArrowIpc
        ) {
            return Err(seaglass_registry_model::ProviderDispatchError::provider(
                format!("process-port {op_name} output format must be parquet or arrow_ipc"),
            ));
        }
        seaglass_registry_model::validate_process_port_payload(&output).map_err(|error| {
            seaglass_registry_model::ProviderDispatchError::provider(error.message)
        })?;
        if let Some(ref_path) = output.artifact_ref.as_deref() {
            let spec = super::verify::InboundHandoffSpec {
                artifact_ref: ref_path,
                expected_byte_count: output.byte_count,
                max_payload_bytes: effective_limits.max_payload_bytes,
                expected_data_hash: &output.data_hash,
            };
            let verified_bytes = match output.handoff_transport {
                Some(seaglass_registry_model::ProcessPortHandoffTransport::MemfdSealed) => {
                    if self.handoff_transport
                        != seaglass_registry_model::ProcessPortHandoffTransport::MemfdSealed
                    {
                        return Err(seaglass_registry_model::ProviderDispatchError::provider(
                            "process-port memfd_sealed artifact_ref rejected: transport not enabled",
                        ));
                    }
                    let Some(pid) = expected_child_pid else {
                        return Err(seaglass_registry_model::ProviderDispatchError::provider(
                            "process-port inbound memfd_sealed requires persistent_ndjson session",
                        ));
                    };
                    super::memfd::read_inbound_sealed(spec, Some(pid))
                        .map_err(seaglass_registry_model::ProviderDispatchError::provider)?
                }
                None | Some(seaglass_registry_model::ProcessPortHandoffTransport::File0600) => {
                    super::verify::read_inbound_handoff_file(self.handoff_dir.as_deref(), spec)
                        .map_err(seaglass_registry_model::ProviderDispatchError::provider)?
                }
            };
            let payload = seaglass_registry_model::DataPlanePayload {
                format: output.format,
                bytes: Some(verified_bytes),
                artifact_ref: None,
                row_count: output.row_count,
                byte_count: output.byte_count,
                schema_hash: output.schema_hash,
                data_hash: output.data_hash,
            };
            seaglass_registry_model::validate_data_plane_payload(&payload, effective_limits)
                .map_err(|error| {
                    seaglass_registry_model::ProviderDispatchError::provider(error.message)
                })?;
            debug_assert!(payload.bytes.is_some());
            Ok(payload)
        } else {
            let payload = output.into_data_plane(effective_limits).map_err(|error| {
                seaglass_registry_model::ProviderDispatchError::provider(error.message)
            })?;
            debug_assert!(payload.artifact_ref.is_none());
            Ok(payload)
        }
    }
}
