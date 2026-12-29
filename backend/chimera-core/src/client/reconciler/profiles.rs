use chimera_contracts::profiles::ports::ProfileDegradation;
use chimera_contracts::runtime;

/// Map crate-internal profile materialization degradations onto the public
/// wire. Actor-internal Cleanup/Reconcile phases collapse to
/// `ProfileMaterialization`; retryability stays code-derived.
pub fn map_profile_degradation(degradation: &ProfileDegradation) -> runtime::Degradation {
    use chimera_contracts::profiles::ports::ProfileDegradationCode;

    let reason = match degradation.code {
        ProfileDegradationCode::JournalInvalid => runtime::DegradationReason::JournalInvalid,
        ProfileDegradationCode::MaterializationDeferred => {
            runtime::DegradationReason::MaterializationDeferred {
                candidate_snapshot_id: degradation.candidate_snapshot_id.clone(),
            }
        }
        ProfileDegradationCode::CleanupDeferred => runtime::DegradationReason::CleanupDeferred,
    };
    runtime::Degradation {
        phase: runtime::DegradationPhase::ProfileMaterialization,
        reason,
        message: degradation.message.clone(),
        retryable: degradation.code.retryable(),
    }
}
