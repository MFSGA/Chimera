//! Desktop composition of the reference local RPC owner.
use crate::{adapters::events::ServiceStatusSummaryChangedEvent, client::ChimeraClient};
use chimera_rpc::{
    events::EventBus,
    http::{Frontend, HttpServerClient},
    local::control::LocalSocketClient,
};
use chimera_rpc_protocol::EventName;
use chimera_runtime_values::observation::ServiceStatusSummary;
use std::{path::PathBuf, sync::Arc};
use tauri::Manager as _;
use tauri_specta::Event as _;

pub(super) fn endpoint_override_from_environment() -> Option<PathBuf> {
    std::env::var_os("CHIMERA_LOCAL_RPC_ENDPOINT")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

pub(super) async fn start<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    client: &ChimeraClient,
    paths: &chimera_paths::PathResolver,
    endpoint_override: Option<PathBuf>,
    frontend: Option<Frontend>,
) -> anyhow::Result<LocalSocketClient> {
    // Load the owner-only record before either transport can accept requests.
    let auth = spawn_remote_auth(paths, client.shutdown_child_token(), client.tasks()).await?;
    client.install_remote_auth(auth)?;
    client.install_local_networks(Arc::new(chimera_os::local_networks::IfAddrsLocalNetworks))?;
    let http_routes = Arc::new(chimera_rpc::http::routes::RpcHttpRoutes::default());
    app.manage(http_routes.clone());
    let local_routes = Arc::new(chimera_rpc::local::control::RpcLocalRoutes::default());
    app.manage(local_routes.clone());
    let http_authenticator = Arc::new(chimera_rpc::http::auth::RpcHttpAuthenticator::default());
    app.manage(http_authenticator.clone());
    let http_tls = Arc::new(chimera_rpc::http::tls::RpcHttpTls::default());
    app.manage(http_tls.clone());
    let http =
        HttpServerClient::spawn_with_tls(frontend, http_routes, http_authenticator, Some(http_tls))
            .await?;
    let socket = LocalSocketClient::spawn(
        paths.app_data_dir().as_std_path().to_owned(),
        endpoint_override,
        local_routes,
    )
    .await?;
    let owner = chimera_core::client::remote_access::RemoteAccessClient::spawn(
        chimera_core::client::remote_access::RemoteAccessArgs {
            application: client.application().clone(),
            http: Some(Arc::new(http)),
            local_socket: Some(Arc::new(socket.clone())),
            shutdown: client.shutdown_child_token(),
        },
        client.tasks(),
    )
    .await?;
    client.install_remote_access(owner)?;
    Ok(socket)
}

async fn spawn_remote_auth(
    paths: &chimera_paths::PathResolver,
    shutdown: tokio_util::sync::CancellationToken,
    tasks: &tokio_util::task::TaskTracker,
) -> Result<
    chimera_core::client::remote_access::RemoteAccessAuthClient,
    chimera_core::client::remote_access::RemoteAuthError,
> {
    use chimera_core::client::remote_access::{
        MAX_SECRET_RECORD_BYTES, RemoteAccessAuthClient, RemoteAccessAuthPorts,
    };
    use chimera_os::remote_auth::{
        FsSecretStore, OsAuthClock, OsEntropySource, RcgenCertificateGenerator,
    };
    RemoteAccessAuthClient::spawn(
        RemoteAccessAuthPorts::new(
            OsAuthClock::new(),
            OsEntropySource,
            FsSecretStore::new(
                paths.remote_access_secrets_path().into_std_path_buf(),
                MAX_SECRET_RECORD_BYTES,
            ),
            RcgenCertificateGenerator,
        ),
        shutdown,
        tasks,
    )
    .await
}

pub(super) async fn observe_service(
    mut updates: tokio::sync::watch::Receiver<
        chimera_core::actor_v2::service_router::ServiceHostStatus,
    >,
    events: EventBus,
    app: tauri::AppHandle,
    shutdown: tokio_util::sync::CancellationToken,
) {
    loop {
        let status = updates.borrow_and_update().clone();
        if let Err(error) = events.publish_serialized(EventName::ServiceStatusChanged, &status) {
            tracing::warn!(%error, "local RPC service status publication failed");
        }
        // Only the summary is safe to broadcast to all desktop windows.
        let summary = ServiceStatusSummary::from(&status);
        crate::log_err!(ServiceStatusSummaryChangedEvent(summary).emit(&app));
        tokio::select! {
            biased;
            () = shutdown.cancelled() => break,
            result = updates.changed() => if result.is_err() { break; },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::test_process;
    use crate::setup::{
        DESKTOP_RPC_CAPABILITIES, UnifiedRpcError, http_server_frontend, setup_unified_rpc,
        tests::test_paths,
    };
    use chimera_contracts::auth::{CreateAccessTokenRequest, Grant, Role, TokenName};
    use chimera_rpc::http::{HttpRoutes, routes::RpcHttpRoutes};
    use chimera_rpc::local::control::{LocalRoutes, RpcLocalRoutes};
    use std::time::Duration;
    use tauri::Manager;
    use tokio_util::{sync::CancellationToken, task::TaskTracker};

    // The desktop setup callback is synchronous. Leave the actor runtime
    // free to handle the initial reconciliation while it waits.
    async fn install(app: &tauri::App<tauri::test::MockRuntime>) -> Result<(), UnifiedRpcError> {
        let handle = app.handle().clone();
        tokio::task::spawn_blocking(move || setup_unified_rpc(&handle))
            .await
            .unwrap()
    }

    // MockRuntime can retain managed state after App drops, even without
    // windows. Run managed clients in test_process so the parent owns the DB.
    async fn start_desktop(
        app: &tauri::App<tauri::test::MockRuntime>,
        client: &ChimeraClient,
        paths: &chimera_paths::PathResolver,
        frontend: Option<Frontend>,
    ) -> LocalSocketClient {
        assert!(app.manage(EventBus::new()));
        let socket = start(app.handle(), client, paths, None, frontend)
            .await
            .unwrap();
        assert!(app.manage(client.clone()));
        assert!(!socket.status().await.unwrap().enabled);
        assert!(!client.http_server_status().await.unwrap().enabled);
        socket
    }

    async fn drain(client: &ChimeraClient) {
        client.request_shutdown();
        tokio::time::timeout(Duration::from_secs(5), client.wait_shutdown())
            .await
            .expect("desktop RPC owners must drain")
            .expect("the recording core must stop");
        assert!(client.tasks().is_closed());
        assert!(client.tasks().is_empty());
    }

    async fn enable_on_start(client: &ChimeraClient) {
        use chimera_config::application::{ChimeraAppConfig, RemoteAccessConfig};
        use struct_patch::Patch as _;

        // Seed only the recording client's in-memory application document.
        let mut settings = RemoteAccessConfig::default();
        settings.local_socket.enabled = true;
        let mut patch = ChimeraAppConfig::new_empty_patch();
        patch.remote_access = Some(settings);
        let snapshot = client.application().patch_typed(patch).await.unwrap();
        assert!(snapshot.state.remote_access.local_socket.enabled);
    }

    async fn assert_live_subscription(
        events: &EventBus,
        conn: &chimera_rpc_protocol::client::LocalClient,
    ) {
        use chimera_core::clash::ws::{ClashWsKind, ClashWsPacket, ClashWsUpdate};
        use chimera_rpc_protocol::client::SubscriptionState;

        let mut stream = conn.subscribe(EventName::ClashWs).await.unwrap();
        let SubscriptionState::Value(initial) =
            tokio::time::timeout(Duration::from_secs(5), stream.changed())
                .await
                .expect("local subscription did not send its initial reset")
        else {
            panic!("expected a ClashWs snapshot");
        };
        assert_eq!(initial["update"]["kind"], "reset");
        let sequence = initial["sequence"].as_u64().unwrap() + 1;
        events
            .publish_serialized(
                EventName::ClashWs,
                &ClashWsPacket {
                    sequence,
                    update: ClashWsUpdate::HistoryCleared(ClashWsKind::Traffic),
                },
            )
            .unwrap();
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(5), stream.changed())
                .await
                .unwrap(),
            SubscriptionState::Value(serde_json::json!({
                "sequence": sequence,
                "update": {"kind": "history_cleared", "data": "traffic"}
            })),
        );
        conn.unsubscribe(stream.id()).await.unwrap();
        assert_eq!(stream.current(), SubscriptionState::Closed);
    }

    #[tokio::test]
    async fn desktop_local_socket_actor_reconciles_enabled_state_and_drains_on_shutdown() {
        use chimera_rpc_protocol::{client::LocalClient, frame::Reply};
        use serde_json::json;
        const CASE: &str = "setup::local_rpc::tests::desktop_local_socket_actor_reconciles_enabled_state_and_drains_on_shutdown";
        const MARKER: &str = "local RPC events delivered and socket closed";
        let Some(mode) = test_process::mode(CASE) else {
            test_process::run(CASE, "rpc-local", 0, MARKER).await;
            return;
        };
        assert_eq!(mode, "rpc-local");
        let (mut client, _) = crate::client::tests::recording_client(false).await;
        let app = tauri::test::mock_app();
        let directory = tempfile::tempdir().unwrap();
        crate::client::tests::install_rpc_profiles(&mut client, &directory).await;
        let paths = test_paths(&directory);
        enable_on_start(&client).await;
        let version = client.application().snapshot().version;
        let control = start_desktop(&app, &client, &paths, None).await;
        install(&app).await.unwrap();
        assert_eq!(client.application().snapshot().version, version);

        let enabled = control.status().await.unwrap();
        assert!(enabled.enabled, "{enabled:?}");
        let endpoint = enabled.endpoint.unwrap();
        let conn = LocalClient::connect(std::path::Path::new(&endpoint), Duration::from_secs(5))
            .await
            .unwrap();
        let Reply::Result(summary) = conn
            .call("get_configuration_status_summary", json!(null))
            .await
            .unwrap()
        else {
            panic!("missing configuration status summary");
        };
        assert!(summary["source_versions"].is_object());
        assert!(summary["event_seq"].is_u64());
        assert_live_subscription(&app.state::<EventBus>(), &conn).await;
        conn.close().await;

        drain(&client).await;
        assert!(
            LocalClient::connect(std::path::Path::new(&endpoint), Duration::from_millis(200))
                .await
                .is_err()
        );
        println!("{MARKER}");
    }

    #[tokio::test]
    async fn local_bind_failure_degrades_startup_and_reconcile_retries_the_same_settings() {
        use chimera_contracts::runtime::DegradationReason;
        use chimera_core::client::local_socket::LocalSocketFault;
        use chimera_single_instance::endpoint::{Endpoint, EndpointListener};
        const CASE: &str = "setup::local_rpc::tests::local_bind_failure_degrades_startup_and_reconcile_retries_the_same_settings";
        const MARKER: &str = "degraded listener recovered";
        let Some(mode) = test_process::mode(CASE) else {
            test_process::run(CASE, "rpc-occupied", 0, MARKER).await;
            return;
        };
        assert_eq!(mode, "rpc-occupied");
        let (client, _) = crate::client::tests::recording_client(false).await;
        let app = tauri::test::mock_app();
        let directory = tempfile::tempdir().unwrap();
        let paths = test_paths(&directory);
        enable_on_start(&client).await;
        let version = client.application().snapshot().version;
        let endpoint = Endpoint::discover(
            chimera_rpc::local::ENDPOINT_NAMESPACE,
            paths.app_data_dir().as_std_path(),
            None,
        )
        .unwrap();
        let occupied = EndpointListener::bind(&endpoint).await.unwrap();
        let control = start_desktop(&app, &client, &paths, None).await;
        install(&app).await.unwrap();
        let failed = control.status().await.unwrap();
        assert!(!failed.enabled);
        assert_eq!(failed.fault, Some(LocalSocketFault::BindFailed));
        let outcome = client.reconcile_remote_access().await.unwrap();
        assert_eq!(outcome.degradations().len(), 1);
        assert!(matches!(
            outcome.degradations()[0].reason,
            DegradationReason::LocalSocketUnavailable
        ));
        assert!(
            client
                .application()
                .snapshot()
                .state
                .remote_access
                .local_socket
                .enabled
        );
        assert_eq!(client.application().snapshot().version, version);

        drop(occupied);
        let outcome = client.reconcile_remote_access().await.unwrap();
        assert!(outcome.degradations().is_empty());
        let running = control.status().await.unwrap();
        assert!(running.enabled);
        assert_eq!(running.fault, None);
        assert_eq!(client.application().snapshot().version, version);
        let connection = chimera_rpc_protocol::client::LocalClient::connect(
            endpoint.path(),
            Duration::from_secs(5),
        )
        .await
        .unwrap();
        connection.close().await;
        drain(&client).await;
        assert!(endpoint.connect().await.is_err());
        println!("{MARKER}");
    }

    #[tokio::test]
    async fn idle_routes_share_dependencies_without_retaining_the_owner() {
        use chimera_rpc::registry::SetupError;
        let (client, _) = crate::client::tests::recording_client(false).await;
        let http = RpcHttpRoutes::default();
        let local = RpcLocalRoutes::default();
        assert!(http.build().is_err());
        assert!(local.build().is_err());
        let rpc = client
            .build_rpc_with_events(DESKTOP_RPC_CAPABILITIES, EventBus::new())
            .unwrap();
        let dependencies = Arc::downgrade(&rpc.dependencies());
        http.install(&rpc).unwrap();
        local.install(&rpc).unwrap();
        assert!(matches!(http.install(&rpc), Err(SetupError::InstallRoutes)));
        assert!(matches!(
            local.install(&rpc),
            Err(SetupError::InstallRoutes)
        ));
        drop(http.build().unwrap());
        assert!(Arc::ptr_eq(
            &local.build().unwrap().dependencies(),
            &rpc.dependencies()
        ));

        drop(rpc);
        assert!(dependencies.upgrade().is_none());
        assert!(http.build().is_err());
        assert!(local.build().is_err());
        drain(&client).await;
    }

    #[derive(Debug, Clone, Copy)]
    enum Occupied {
        Auth,
        Tls,
        Http,
        Local,
        Client,
    }

    async fn reject_duplicate(occupied: Occupied) {
        use crate::startup_failure::{FailureKind, StartupFailure, StartupStage};
        use Occupied::*;
        use chimera_rpc::{
            http::{
                auth::{ChimeraClientHttpAuthenticator, RpcHttpAuthenticator},
                tls::{ChimeraClientHttpTls, RpcHttpTls},
            },
            registry::SetupError,
        };

        let (client, _) = crate::client::tests::recording_client(false).await;
        let app = tauri::test::mock_app();
        let directory = tempfile::tempdir().unwrap();
        let paths = test_paths(&directory);
        enable_on_start(&client).await;
        let control = start_desktop(&app, &client, &paths, None).await;
        let prior = client
            .build_rpc_with_events(DESKTOP_RPC_CAPABILITIES, EventBus::new())
            .unwrap();

        match occupied {
            Auth => app
                .state::<Arc<RpcHttpAuthenticator>>()
                .install(Arc::new(ChimeraClientHttpAuthenticator::new(&client)))
                .unwrap(),
            Tls => app
                .state::<Arc<RpcHttpTls>>()
                .install(Arc::new(ChimeraClientHttpTls::new(&client)))
                .unwrap(),
            Http => app.state::<Arc<RpcHttpRoutes>>().install(&prior).unwrap(),
            Local => app.state::<Arc<RpcLocalRoutes>>().install(&prior).unwrap(),
            Client => assert!(client.install_rpc(prior.clone())),
        }
        let error = install(&app)
            .await
            .expect_err("the duplicate must stop setup");
        assert!(
            matches!(
                (occupied, &error),
                (
                    Auth,
                    UnifiedRpcError::InstallHttpAuthenticator {
                        source: SetupError::InstallAuthenticator
                    }
                ) | (
                    Tls,
                    UnifiedRpcError::InstallHttpTls {
                        source: SetupError::InstallTlsIdentity
                    }
                ) | (
                    Http,
                    UnifiedRpcError::InstallHttpRoutes {
                        source: SetupError::InstallRoutes
                    }
                ) | (
                    Local,
                    UnifiedRpcError::InstallLocalRoutes {
                        source: SetupError::InstallRoutes
                    }
                ) | (Client, UnifiedRpcError::RegisterState)
            ),
            "{occupied:?}: {error:?}"
        );
        let failure = StartupFailure::from_rpc(&error);
        assert_eq!(failure.stage, StartupStage::Setup);
        assert_eq!(failure.kind, FailureKind::Internal);
        assert!(failure.detail.contains(&error.to_string()));
        assert!(failure.path.is_none());
        assert!(failure.revision.is_none());
        assert!(!client.http_server_status().await.unwrap().enabled);
        let status = control.status().await.unwrap();
        assert!(!status.enabled);
        assert!(status.fault.is_none());
        if matches!(occupied, Client) {
            assert!(Arc::ptr_eq(
                &client.rpc().unwrap().dependencies(),
                &prior.dependencies()
            ));
        }
        drain(&client).await;
    }

    #[tokio::test]
    async fn duplicate_installation_never_starts_a_listener() {
        use Occupied::*;
        const CASE: &str =
            "setup::local_rpc::tests::duplicate_installation_never_starts_a_listener";
        const MARKER: &str = "all five failed installations drained";
        let Some(mode) = test_process::mode(CASE) else {
            test_process::run(CASE, "rpc-duplicates", 0, MARKER).await;
            return;
        };
        assert_eq!(mode, "rpc-duplicates");
        for occupied in [Auth, Tls, Http, Local, Client] {
            reject_duplicate(occupied).await;
        }
        println!("{MARKER}");
    }

    async fn stop(shutdown: CancellationToken, tasks: TaskTracker) {
        shutdown.cancel();
        tasks.close();
        tokio::time::timeout(Duration::from_secs(5), tasks.wait())
            .await
            .unwrap();
    }

    // Match the production AssetResolver adapter, including Tauri's own SPA fallback.
    struct FixtureAssets(std::collections::BTreeMap<String, Vec<u8>>);
    impl tauri::Assets<tauri::test::MockRuntime> for FixtureAssets {
        fn get(&self, key: &tauri::utils::assets::AssetKey) -> Option<std::borrow::Cow<'_, [u8]>> {
            self.0
                .get(key.as_ref().trim_start_matches('/'))
                .map(|bytes| std::borrow::Cow::Borrowed(bytes.as_slice()))
        }
        fn iter(&self) -> Box<tauri::utils::assets::AssetsIter<'_>> {
            Box::new(self.0.iter().map(|(key, bytes)| {
                (
                    std::borrow::Cow::Borrowed(key.as_str()),
                    std::borrow::Cow::Borrowed(bytes.as_slice()),
                )
            }))
        }
        fn csp_hashes(
            &self,
            _: &tauri::utils::assets::AssetKey,
        ) -> Box<dyn Iterator<Item = tauri::utils::assets::CspHash<'_>> + '_> {
            Box::new(std::iter::empty())
        }
    }

    #[tokio::test]
    async fn production_webui_serves_only_exact_assets_with_browser_session() {
        const CASE: &str = "setup::local_rpc::tests::production_webui_serves_only_exact_assets_with_browser_session";
        const MARKER: &str = "rpc-webui owners drained";
        let Some(mode) = test_process::mode(CASE) else {
            test_process::run(CASE, "rpc-webui", 0, MARKER).await;
            return;
        };
        assert_eq!(mode, "rpc-webui");
        use chimera_config::application::{HttpTls, RemoteAccessConfig};
        use chimera_rpc::{audit::RpcTransport, registry::RpcCaller};
        use reqwest::{StatusCode, header};
        use serde_json::json;
        let (client, _) = crate::client::tests::recording_client(false).await;
        let dir = tempfile::tempdir().unwrap();
        let root = camino::Utf8PathBuf::from_path_buf(dir.path().to_owned()).unwrap();
        let paths =
            chimera_paths::PathResolver::with_base_dirs(root.join("config"), root.join("data"));
        let mut assets = std::collections::BTreeMap::from([
            ("index.html".to_string(), b"<!doctype html><html><body><div id=\"root\"></div><script type=\"module\" src=\"/assets/entry.js\"></script></body></html>".to_vec()),
            ("assets/entry.js".to_string(), b"console.log('webui-fixture')".to_vec()),
        ]);
        // Optional smoke validation of a real Vite build, not a requirement for the unit suite.
        if let Some(dist) = std::env::var_os("CHIMERA_HTTP_UI_DIST") {
            fn read_dist(
                root: &std::path::Path,
                path: &std::path::Path,
                out: &mut std::collections::BTreeMap<String, Vec<u8>>,
            ) {
                for entry in std::fs::read_dir(path).unwrap() {
                    let entry = entry.unwrap();
                    let path = entry.path();
                    if entry.file_type().unwrap().is_dir() {
                        read_dist(root, &path, out);
                    } else if entry.file_type().unwrap().is_file() {
                        let key = path
                            .strip_prefix(root)
                            .unwrap()
                            .to_str()
                            .unwrap()
                            .replace('\\', "/");
                        out.insert(key, std::fs::read(path).unwrap());
                    }
                }
            }
            let dist = std::path::PathBuf::from(dist);
            assets.clear();
            read_dist(&dist, &dist, &mut assets);
        }
        let script = assets
            .keys()
            .find(|key| key.starts_with("assets/") && key.ends_with(".js"))
            .unwrap()
            .clone();
        let script_bytes = assets[&script].clone();
        let app = tauri::test::mock_builder()
            .build(tauri::test::mock_context(FixtureAssets(assets)))
            .unwrap();
        let frontend = http_server_frontend(app.handle());
        let Frontend::Embedded(adapter) = &frontend else {
            panic!("mock context must use embedded assets");
        };
        assert!(adapter.get("index.html").is_some());
        assert!(adapter.get("assets/missing.js").is_none());
        start_desktop(&app, &client, &paths, Some(frontend)).await;
        install(&app).await.unwrap();
        let rpc = client.rpc().unwrap();
        let call = |method: &'static str, params: serde_json::Value| async move {
            rpc.call(
                RpcTransport::TauriIpc,
                method,
                RpcCaller::desktop("test"),
                params,
            )
            .await
            .unwrap()
        };
        let mut config = RemoteAccessConfig::default();
        config.http.enabled = true;
        config.http.tls = HttpTls::SelfSigned;
        config.http.serve_webui = true;
        call("set_remote_access", json!({"config": config})).await;
        let status = client.http_server_status().await.unwrap();
        let origin = status.url.unwrap();
        let origin = origin.trim_end_matches('/');
        let authority = client
            .remote_auth()
            .unwrap()
            .tls_certificates()
            .await
            .unwrap()
            .authority
            .unwrap();
        let http = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .add_root_certificate(reqwest::Certificate::from_der(&authority).unwrap())
            .timeout(std::time::Duration::from_secs(5))
            .build()
            .unwrap();
        let index = http
            .get(origin)
            .header(header::ACCEPT, "text/html")
            .send()
            .await
            .unwrap();
        assert!(index.status().is_redirection());
        assert_eq!(index.headers()[header::LOCATION], "/login");
        assert_eq!(
            http.get(format!("{origin}/{script}"))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::UNAUTHORIZED
        );
        let launch = call("create_http_launch_url", json!({}))
            .await
            .as_str()
            .unwrap()
            .to_owned();
        let exchange = http
            .get(&launch)
            .header(header::ACCEPT, "text/html")
            .send()
            .await
            .unwrap();
        assert!(exchange.status().is_redirection());
        assert_eq!(exchange.headers()[header::LOCATION], "/");
        let cookie_header = exchange.headers()[header::SET_COOKIE].to_str().unwrap();
        assert!(
            cookie_header.contains("HttpOnly")
                && cookie_header.contains("Secure")
                && cookie_header.contains("SameSite=Strict")
        );
        let cookie = cookie_header.split(';').next().unwrap().to_owned();
        let request = |path: &str| {
            http.get(format!("{origin}{path}"))
                .header(header::COOKIE, &cookie)
        };
        let home = request("/")
            .header(header::ACCEPT, "text/html")
            .send()
            .await
            .unwrap();
        assert_eq!(home.status(), StatusCode::OK);
        assert!(
            home.headers()[header::CONTENT_TYPE]
                .to_str()
                .unwrap()
                .contains("text/html")
        );
        let html = home.text().await.unwrap();
        assert!(html.contains("root"));
        let deep = request("/main/dashboard")
            .header(header::ACCEPT, "text/html")
            .send()
            .await
            .unwrap();
        assert_eq!(deep.status(), StatusCode::OK);
        assert_eq!(deep.text().await.unwrap(), html);
        let js = request(&format!("/{script}")).send().await.unwrap();
        assert_eq!(js.status(), StatusCode::OK);
        assert!(
            js.headers()[header::CONTENT_TYPE]
                .to_str()
                .unwrap()
                .contains("javascript")
        );
        assert_eq!(js.bytes().await.unwrap().as_ref(), script_bytes.as_slice());
        let head = http
            .head(format!("{origin}/{script}"))
            .header(header::COOKIE, &cookie)
            .send()
            .await
            .unwrap();
        assert_eq!(head.status(), StatusCode::OK);
        assert_eq!(
            head.headers()[header::CONTENT_LENGTH]
                .to_str()
                .unwrap()
                .parse::<usize>()
                .unwrap(),
            script_bytes.len()
        );
        assert!(head.bytes().await.unwrap().is_empty());
        for path in ["/assets/missing.js", "/bridge/missing"] {
            assert_eq!(
                request(path)
                    .header(header::ACCEPT, "text/html")
                    .send()
                    .await
                    .unwrap()
                    .status(),
                StatusCode::NOT_FOUND
            );
        }
        let describe = http
            .post(format!("{origin}/bridge/rpc"))
            .header(header::COOKIE, &cookie)
            .json(&json!({"method":"rpc_describe","params":{}}))
            .send()
            .await
            .unwrap();
        assert_eq!(describe.status(), StatusCode::OK);
        let snapshot: chimera_rpc_protocol::RpcDescribeResponse = describe.json().await.unwrap();
        assert_eq!(snapshot.role, Some(Role::Admin));
        assert!(
            !snapshot
                .commands
                .iter()
                .any(|command| command.name == "create_remote_access_token" && command.allowed)
        );
        let replay = http
            .get(&launch)
            .header(header::ACCEPT, "text/html")
            .send()
            .await
            .unwrap();
        assert!(
            replay.headers().get(header::SET_COOKIE).is_none(),
            "launch code must be single use"
        );
        config.http.serve_webui = false;
        config.http.port = status.port;
        call("set_remote_access", json!({"config": config})).await;
        assert_eq!(
            request("/")
                .header(header::ACCEPT, "text/html")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            request(&format!("/{script}"))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );
        let describe = http
            .post(format!("{origin}/bridge/rpc"))
            .header(header::COOKIE, &cookie)
            .json(&json!({"method":"rpc_describe","params":{}}))
            .send()
            .await
            .unwrap();
        assert_eq!(describe.status(), StatusCode::OK);
        let logout = http
            .post(format!("{origin}/bridge/logout"))
            .header(header::COOKIE, &cookie)
            .send()
            .await
            .unwrap();
        assert_eq!(logout.status(), StatusCode::NO_CONTENT);
        let rejected = http
            .post(format!("{origin}/bridge/rpc"))
            .header(header::COOKIE, &cookie)
            .json(&json!({"method":"rpc_describe","params":{}}))
            .send()
            .await
            .unwrap();
        assert_eq!(rejected.status(), StatusCode::UNAUTHORIZED);
        drain(&client).await;
        println!("{MARKER}");
    }

    #[tokio::test]
    async fn production_remote_rpc_composition_enables_https_and_administration() {
        const CASE: &str = "setup::local_rpc::tests::production_remote_rpc_composition_enables_https_and_administration";
        const MARKER: &str = "rpc-https owners drained";
        let Some(mode) = test_process::mode(CASE) else {
            test_process::run(CASE, "rpc-https", 0, MARKER).await;
            return;
        };
        assert_eq!(mode, "rpc-https");
        use chimera_config::application::{HttpTls, RemoteAccessConfig};
        use chimera_rpc::{audit::RpcTransport, registry::RpcCaller};
        use serde_json::json;
        let (client, _) = crate::client::tests::recording_client(false).await;
        let dir = tempfile::tempdir().unwrap();
        let root = camino::Utf8PathBuf::from_path_buf(dir.path().to_owned()).unwrap();
        let paths =
            chimera_paths::PathResolver::with_base_dirs(root.join("config"), root.join("data"));
        let app = tauri::test::mock_app();
        let socket = start_desktop(&app, &client, &paths, None).await;
        install(&app).await.unwrap();
        assert!(!socket.status().await.unwrap().enabled);
        assert!(!client.http_server_status().await.unwrap().enabled);
        let rpc = client.rpc().unwrap();
        let call = |method: &'static str, params: serde_json::Value| async move {
            rpc.call(
                RpcTransport::TauriIpc,
                method,
                RpcCaller::desktop("test"),
                params,
            )
            .await
            .unwrap()
        };
        assert_eq!(
            call("get_remote_access_certificate", json!({})).await,
            serde_json::Value::Null
        );
        let mut config = RemoteAccessConfig::default();
        config.http.enabled = true;
        config.http.serve_webui = false;
        config.http.tls = HttpTls::SelfSigned;
        call("set_remote_access", json!({"config":config})).await;
        let status = call("get_http_server_status", json!({})).await;
        assert_eq!(status["enabled"], true);
        let origin = status["url"].as_str().unwrap().trim_end_matches('/');
        assert!(origin.starts_with("https://127.0.0.1:"));
        assert_eq!(
            client
                .get_app_config()
                .unwrap()
                .remote_access
                .http
                .port
                .map(u64::from),
            status["port"].as_u64()
        );
        let created = call("create_remote_access_token", json!({"request":{"name":"fixture","grant":Grant::Role(Role::Viewer),"expires_at_ms":null}})).await;
        let token = created["token"].as_str().unwrap();
        let listed = call("list_remote_access_tokens", json!({})).await;
        assert_eq!(listed.as_array().unwrap().len(), 1);
        assert!(!listed.to_string().contains(token));
        let auth = client.remote_auth().unwrap();
        let ca = auth.tls_certificates().await.unwrap().authority.unwrap();
        let http = reqwest::Client::builder()
            .no_proxy()
            .add_root_certificate(reqwest::Certificate::from_der(&ca).unwrap())
            .timeout(std::time::Duration::from_secs(5))
            .build()
            .unwrap();
        let endpoint = format!("{origin}/bridge/rpc");
        let response = http
            .post(&endpoint)
            .bearer_auth(token)
            .json(&json!({"method":"rpc_describe","params":{}}))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), reqwest::StatusCode::OK);
        let denied = http
            .post(&endpoint)
            .bearer_auth(token)
            .json(&json!({"method":"list_remote_access_tokens","params":{}}))
            .send()
            .await
            .unwrap();
        assert!(matches!(
            denied.status(),
            reqwest::StatusCode::FORBIDDEN | reqwest::StatusCode::NOT_IMPLEMENTED
        ));
        call("reset_remote_access_tls", json!({})).await;
        let new_ca = auth.tls_certificates().await.unwrap().authority.unwrap();
        assert_ne!(ca, new_ca);
        let after = call("get_http_server_status", json!({})).await;
        assert_eq!(status["port"], after["port"]);
        assert_ne!(status["tls"]["fingerprint"], after["tls"]["fingerprint"]);
        call(
            "revoke_remote_access_token",
            json!({"id":created["summary"]["id"]}),
        )
        .await;
        assert_eq!(
            call("list_remote_access_tokens", json!({})).await,
            json!([])
        );
        call(
            "set_remote_access",
            json!({"config": RemoteAccessConfig::default()}),
        )
        .await;
        assert!(!client.http_server_status().await.unwrap().enabled);
        drain(&client).await;
        println!("{MARKER}");
    }

    #[tokio::test]
    async fn production_auth_ports_reload_tokens_and_tls_authority() {
        let dir = tempfile::tempdir().unwrap();
        let root = camino::Utf8PathBuf::from_path_buf(dir.path().to_owned()).unwrap();
        let paths =
            chimera_paths::PathResolver::with_base_dirs(root.join("config"), root.join("data"));
        let shutdown = CancellationToken::new();
        let tasks = TaskTracker::new();
        let auth = spawn_remote_auth(&paths, shutdown.clone(), &tasks)
            .await
            .unwrap();
        assert!(!paths.remote_access_secrets_path().exists());
        let token = auth
            .create_access_token(CreateAccessTokenRequest {
                name: TokenName::parse("fixture").unwrap(),
                grant: Grant::Role(Role::Viewer),
                expires_at_ms: None,
            })
            .await
            .unwrap();
        auth.ensure_tls_authority().await.unwrap();
        let authority = auth.tls_certificates().await.unwrap().authority.unwrap();
        assert!(auth.authenticate_token(token.token.clone()).await.is_ok());
        let bytes = std::fs::read(paths.remote_access_secrets_path()).unwrap();
        assert!(
            !bytes
                .windows(token.token.expose_secret().len())
                .any(|chunk| chunk == token.token.expose_secret().as_bytes())
        );
        stop(shutdown, tasks).await;
        let shutdown = CancellationToken::new();
        let tasks = TaskTracker::new();
        let auth = spawn_remote_auth(&paths, shutdown.clone(), &tasks)
            .await
            .unwrap();
        assert!(auth.authenticate_token(token.token).await.is_ok());
        assert_eq!(
            auth.tls_certificates().await.unwrap().authority.as_deref(),
            Some(authority.as_slice())
        );
        assert_eq!(auth.list_access_tokens().await.unwrap().len(), 1);
        stop(shutdown, tasks).await;
    }
}
