use super::*;

const WATCHDOG: Duration = Duration::from_secs(5);

fn unavailable_routes() -> Arc<dyn LocalRoutes> {
    Arc::new(|| -> Result<UnifiedRpc> { anyhow::bail!("fixture: routes not installed") })
}

#[tokio::test]
async fn starts_disabled_and_shutdown_does_not_require_routes() {
    let directory = tempfile::tempdir().unwrap();
    let client = LocalSocketClient::spawn(
        directory.path().to_owned(),
        None,
        unavailable_routes(),
        crate::events::EventBus::new(),
    )
    .await
    .unwrap();
    assert_eq!(client.status().await.unwrap(), LocalSocketStatus::default());
    assert_eq!(
        client
            .configure(&LocalSocketAccessConfig::default())
            .await
            .unwrap(),
        LocalSocketStatus::default()
    );
    tokio::time::timeout(WATCHDOG, client.shutdown())
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn missing_routes_release_endpoint_and_report_bind_fault() {
    let directory = tempfile::tempdir().unwrap();
    let endpoint = Endpoint::discover(ENDPOINT_NAMESPACE, directory.path(), None).unwrap();
    let client = LocalSocketClient::spawn(
        directory.path().to_owned(),
        None,
        Arc::new(RpcLocalRoutes::default()),
        crate::events::EventBus::new(),
    )
    .await
    .unwrap();
    for _ in 0..2 {
        let status = client
            .configure(&LocalSocketAccessConfig { enabled: true })
            .await
            .unwrap();
        assert!(!status.enabled);
        assert_eq!(status.endpoint, None);
        assert_eq!(status.fault, Some(LocalSocketFault::BindFailed));
        let listener = EndpointListener::bind(&endpoint)
            .await
            .expect("failed route construction must release its endpoint");
        drop(listener);
    }
    assert_eq!(
        client
            .configure(&LocalSocketAccessConfig::default())
            .await
            .unwrap(),
        LocalSocketStatus::default()
    );
    tokio::time::timeout(WATCHDOG, client.shutdown())
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn bind_conflict_never_displaces_existing_listener() {
    let directory = tempfile::tempdir().unwrap();
    let endpoint = Endpoint::discover(ENDPOINT_NAMESPACE, directory.path(), None).unwrap();
    let existing = EndpointListener::bind(&endpoint).await.unwrap();
    let client = LocalSocketClient::spawn(
        directory.path().to_owned(),
        None,
        unavailable_routes(),
        crate::events::EventBus::new(),
    )
    .await
    .unwrap();
    let status = client
        .configure(&LocalSocketAccessConfig { enabled: true })
        .await
        .unwrap();
    assert_eq!(status.fault, Some(LocalSocketFault::BindFailed));
    assert!(!status.enabled);
    let (connected, accepted) = tokio::time::timeout(WATCHDOG, async {
        tokio::join!(endpoint.connect(), existing.accept())
    })
    .await
    .unwrap();
    assert!(connected.is_ok());
    assert!(accepted.is_ok());
    client.shutdown().await.unwrap();
}
