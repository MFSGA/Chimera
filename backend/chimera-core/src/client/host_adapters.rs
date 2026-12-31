//! Host-provided adapters consumed while assembling the application facade.
use crate::state::profiles::ports::{
    ProfileFsPort, ProfileMaterializationPort, SubscriptionFetcher,
};
use chimera_contracts::net::{ChangelogHttp, IconFetcher, NetworkDiagnostics, SelfProxyPortSource};
use std::sync::Arc;

/// Matching profile-store capabilities returned by the host's profile factory.
pub struct ProfileFilePorts {
    /// Filesystem access shared by the profiles owner and facade.
    pub fs: Arc<dyn ProfileFsPort>,
    /// Subscription downloading supplied to the profiles owner.
    pub fetcher: Arc<dyn SubscriptionFetcher>,
    /// Transactional file materialization supplied to the profiles owner.
    pub materialization: Arc<dyn ProfileMaterializationPort>,
}

/// Builds matching host profile-store ports after session setup and before profiles startup.
pub type ProfileFileFactory =
    dyn Fn(Arc<dyn SelfProxyPortSource>) -> ProfileFilePorts + Send + Sync;

/// Builds host changelog HTTP access from the session proxy source after app-updater startup.
pub type ChangelogHttpFactory =
    dyn Fn(Arc<dyn SelfProxyPortSource>) -> Arc<dyn ChangelogHttp> + Send + Sync;

/// Host-built capabilities and factories consumed during facade assembly.
/// The shared runtime build service is injected through ClientSetupArgs.
pub struct ClientHostAdapters {
    pub managed_installer: Arc<dyn chimera_contracts::core_install::managed::BinaryInstaller>,
    pub allow_external_profiles: bool,
    pub rule_provider_files: Arc<dyn chimera_contracts::rule_providers::RuleProviderFilePort>,
    pub icon_fetcher: Arc<dyn IconFetcher>,
    pub network_environment:
        Option<Arc<dyn chimera_contracts::network_environment::NetworkEnvironmentPort>>,
    pub network_diagnostics: Arc<dyn NetworkDiagnostics>,
    pub core_versions: Arc<dyn chimera_contracts::core_version::CoreVersionReader>,
    pub profile_files: Arc<ProfileFileFactory>,
    pub changelog_http: Arc<ChangelogHttpFactory>,
}
