//! Ref log read surface over the one persistent observer.
use chimera_contracts::logs::{CoreLogCursor, CoreLogStatus, CoreLogStatusSummary};
pub use chimera_observers::logs::{
    CoreLogDirection, CoreLogError, CoreLogPage, CoreLogPageSummary, CoreLogQuery, CoreLogRecord,
    CoreLogResult, CoreLogSummaryQuery,
};
use chimera_observers::logs::{CoreLogExport, CoreLogsClient};

pub fn read_error(error: CoreLogError) -> CoreLogError {
    match error {
        CoreLogError::Unavailable(_) => {
            CoreLogError::Unavailable("core log storage unavailable".into())
        }
        other => other,
    }
}

pub fn safe_status(mut status: CoreLogStatus) -> CoreLogStatus {
    if status.error.is_some() {
        status.error = Some("core log storage unavailable".into());
    }
    status
}

#[derive(Clone)]
pub struct CoreLogReader(CoreLogsClient);

impl CoreLogReader {
    pub fn new(client: &CoreLogsClient) -> Self {
        Self(client.clone())
    }

    pub async fn export(&self, home: Option<String>) -> CoreLogResult<CoreLogExport> {
        self.0.export(home).await.map_err(read_error)
    }

    pub async fn query(&self, query: CoreLogQuery) -> CoreLogResult<CoreLogPage> {
        let mut page = self.0.query(query).await.map_err(read_error)?;
        page.status = safe_status(page.status);
        Ok(page)
    }

    pub async fn summary(&self, query: CoreLogSummaryQuery) -> CoreLogResult<CoreLogPageSummary> {
        self.query(query.try_into()?)
            .await
            .map(CoreLogPageSummary::from)
    }

    pub async fn detail(&self, cursor: CoreLogCursor) -> CoreLogResult<CoreLogRecord> {
        self.0.detail(cursor).await.map_err(read_error)
    }

    pub async fn status(&self) -> CoreLogResult<CoreLogStatus> {
        self.0.status().await.map(safe_status).map_err(read_error)
    }

    /// Internal observer state may contain storage diagnostics. Project it
    /// through `safe_status` before publishing it to any transport.
    pub fn subscribe(&self) -> tokio::sync::watch::Receiver<CoreLogStatus> {
        self.0.subscribe()
    }

    pub async fn status_summary(&self) -> CoreLogResult<CoreLogStatusSummary> {
        self.status().await.map(CoreLogStatusSummary::from)
    }
}
