//! IPC admission of a new archive and proof of the current program on every execution.
use super::{ServiceEndpoint, map_client_error};
use chimera_contracts::core_compat::BinarySha256;
use chimera_core_manager::{CoreError, CoreErrorKind, CoreSpec};
use chimera_core_metadata::Sha256Hex;
use chimera_ipc::api::core::ingest::{FinishReq, IngestHeader, IngestSource, Ticket};

use chimera_utils::core::CoreType;

fn rejected(message: &str) -> CoreError {
    CoreError::new(CoreErrorKind::IngestRejected, message, false)
}

pub(super) fn unavailable() -> CoreError {
    CoreError::new(
        CoreErrorKind::CoreNotIngested,
        "core must be enrolled with a compatible service",
        false,
    )
}

impl ServiceEndpoint {
    // A missing declaration identifies the pre-store v1.13 protocol.
    pub(super) async fn require_store(&self) -> Result<bool, CoreError> {
        let server = self.client.status().await.map_err(map_client_error)?;
        if server.core_compat_sha256.is_none() {
            return Ok(false);
        }
        if !crate::service::compat::supports_store(&server) {
            return Err(unavailable());
        }
        Ok(true)
    }
    pub(super) async fn match_current(
        &self,
        core: &CoreType,
        digest: BinarySha256,
    ) -> Result<Sha256Hex, CoreError> {
        let record = self
            .client
            .current_core(core)
            .await
            .map_err(map_client_error)?
            .ok_or_else(unavailable)?;
        if &record.core_type != core || BinarySha256::from(record.binary_sha256.0) != digest {
            return Err(CoreError::new(
                CoreErrorKind::BinaryHashMismatch,
                "the service has a different core executable",
                false,
            ));
        }
        Ok(record.binary_sha256)
    }

    pub(super) async fn check_stored(
        &self,
        core: CoreType,
        spec: &CoreSpec,
        path: std::path::PathBuf,
    ) -> Result<(), CoreError> {
        use std::borrow::Cow;
        let local = spec
            .execution_guard
            .as_ref()
            .and_then(|g| g.expected_digest());
        let mut ticket = None;
        if let Some(hash) = local
            && self.require_store().await?
        {
            match self.match_current(&core, hash.0.into()).await {
                Ok(_) => {}
                Err(error)
                    if matches!(
                        error.kind,
                        Some(CoreErrorKind::CoreNotIngested | CoreErrorKind::BinaryHashMismatch)
                    ) =>
                {
                    ticket = Some(self.ingest_bundle(core.clone(), hash.0.into()).await?);
                }
                Err(error) => return Err(error),
            }
        }
        let result = self
            .client
            .check_config(&chimera_ipc::api::core::check::CoreCheckReq {
                binary_sha256: local,
                transaction: ticket.as_ref().map(|t| t.transaction),
                core_type: Cow::Borrowed(&core),
                config_file: Cow::Owned(path),
            })
            .await
            .map_err(map_client_error);
        if let Some(mut request) = ticket {
            request.commit = result.is_ok();
            self.client
                .finish_core(&request)
                .await
                .map_err(map_client_error)?;
            if request.commit {
                self.match_current(&core, request.binary_sha256.0.into())
                    .await?;
            }
        }
        result
    }

    async fn ingest_bundle(
        &self,
        core_type: CoreType,
        digest: BinarySha256,
    ) -> Result<FinishReq, CoreError> {
        let header = IngestHeader {
            format: 1,
            core_type,
            source: IngestSource::InstallDirectory,
            payload_len: 0,
            manifest_len: 0,
            signature_len: 0,
        };
        let ticket = self
            .client
            .ingest_core(&header, &[], &[], tokio::io::empty())
            .await
            .map_err(map_client_error)?;
        self.validate_ticket(ticket, &header, digest).await
    }

    async fn validate_ticket(
        &self,
        ticket: Ticket,
        header: &IngestHeader,
        digest: BinarySha256,
    ) -> Result<FinishReq, CoreError> {
        let mut finish = finish_request(&ticket);
        if ticket.record.core_type != header.core_type
            || BinarySha256::from(ticket.record.binary_sha256.0) != digest
            || ticket.record.anchor != header.source
        {
            if let Err(error) = self.client.finish_core(&finish).await {
                tracing::warn!(%error,"could not discard rejected service candidate")
            }
            return Err(rejected("service candidate identity mismatch"));
        }
        finish.commit = true;
        Ok(finish)
    }
}

fn finish_request(ticket: &Ticket) -> FinishReq {
    FinishReq {
        core_type: ticket.record.core_type.clone(),
        binary_sha256: ticket.record.binary_sha256,
        transaction: ticket.transaction,
        commit: false,
    }
}
