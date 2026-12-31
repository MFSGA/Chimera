//! Derives the current notice status and records an explicit acceptance.

use chimera_config::application::{
    ChimeraAppConfigPatch, FirstRunState, I18nLanguage, NoticeAcceptance, NoticeRevision,
};
use chimera_runtime_values::runtime::MutationOutcome;
use jiff::Timestamp;
use semver::Version;
use serde::Serialize;
use snafu::Snafu;
use specta::Type;

use super::ChimeraClient;
use anyhow::Error as ClientError;

/// Raise this revision together with a substantive change to the notice in all six locales.
/// Typo fixes and corrections to translations leave it unchanged.
pub const USAGE_NOTICE_REVISION: NoticeRevision = NoticeRevision(1);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct FirstRunStatus {
    pub notice: NoticeStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NoticeStatus {
    Accepted {
        revision: NoticeRevision,
        #[specta(type = String)]
        accepted_at: Timestamp,
    },
    Required {
        revision: NoticeRevision,
        previous: Option<NoticeRevision>,
    },
}

impl FirstRunStatus {
    #[must_use]
    pub fn derive(state: &FirstRunState, current: NoticeRevision) -> Self {
        let notice = match &state.notice {
            Some(accepted) if accepted.revision >= current => NoticeStatus::Accepted {
                revision: accepted.revision,
                accepted_at: accepted.accepted_at,
            },
            previous => NoticeStatus::Required {
                revision: current,
                previous: previous.as_ref().map(|accepted| accepted.revision),
            },
        };
        Self { notice }
    }

    #[must_use]
    pub fn notice_required(&self) -> bool {
        matches!(self.notice, NoticeStatus::Required { .. })
    }
}

#[derive(Debug, Snafu)]
pub enum AcceptNoticeError {
    #[snafu(display("notice revision {shown:?} is not the current {current:?}"))]
    StaleRevision {
        shown: NoticeRevision,
        current: NoticeRevision,
    },
    #[snafu(transparent)]
    Commit { source: ClientError },
}

impl ChimeraClient {
    /// Read the notice status from the committed configuration, not a draft.
    #[must_use]
    pub fn first_run_status(&self) -> FirstRunStatus {
        FirstRunStatus::derive(
            &self.application().snapshot().state.first_run,
            USAGE_NOTICE_REVISION,
        )
    }

    /// The GUI entry gate is meaningful only for a host that supplies window control.
    #[must_use]
    pub fn usage_notice_required_for_gui(&self) -> bool {
        self.inner.window.is_some() && self.first_run_status().notice_required()
    }

    pub async fn accept_usage_notice(
        &self,
        shown: NoticeRevision,
        language: I18nLanguage,
    ) -> Result<MutationOutcome<()>, AcceptNoticeError> {
        if shown != USAGE_NOTICE_REVISION {
            return Err(AcceptNoticeError::StaleRevision {
                shown,
                current: USAGE_NOTICE_REVISION,
            });
        }
        let acceptance = NoticeAcceptance {
            revision: shown,
            accepted_at: Timestamp::now(),
            language,
            app_version: Version::parse(
                self.inner
                    .bundle_metadata
                    .as_ref()
                    .ok_or_else(|| anyhow::anyhow!("bundle metadata is unavailable"))?
                    .app_version,
            )
            .map_err(anyhow::Error::from)?,
        };
        let patch = ChimeraAppConfigPatch {
            first_run: Some(FirstRunState {
                notice: Some(acceptance),
            }),
            ..Default::default()
        };
        Ok(self
            .configuration_mutations()?
            .patch_application(patch)
            .await?)
    }
}

#[cfg(test)]
mod tests {
    use chimera_config::application::{
        FirstRunState, I18nLanguage, NoticeAcceptance, NoticeRevision,
    };
    use jiff::Timestamp;
    use semver::Version;

    use super::{FirstRunStatus, NoticeStatus};

    #[test]
    fn notice_status_distinguishes_never_current_older_and_newer_revisions() {
        let current = NoticeRevision(2);
        assert_eq!(
            FirstRunStatus::derive(&FirstRunState::default(), current).notice,
            NoticeStatus::Required {
                revision: current,
                previous: None
            }
        );
        for revision in [NoticeRevision(1), current, NoticeRevision(3)] {
            let accepted_at = Timestamp::UNIX_EPOCH;
            let state = FirstRunState {
                notice: Some(NoticeAcceptance {
                    revision,
                    accepted_at,
                    language: I18nLanguage::English,
                    app_version: Version::new(2, 0, 1),
                }),
            };
            let status = FirstRunStatus::derive(&state, current);
            let expected = if revision < current {
                NoticeStatus::Required {
                    revision: current,
                    previous: Some(revision),
                }
            } else {
                NoticeStatus::Accepted {
                    revision,
                    accepted_at,
                }
            };
            assert_eq!(status.notice, expected);
            assert_eq!(status.notice_required(), revision < current);
        }
    }
}
