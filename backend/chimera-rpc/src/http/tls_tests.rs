//! TLS transport tests independent of the deferred unified RPC route adapter.
use super::{
    test_support::{StaticTlsIdentity, issued_identity},
    tests::MemoryAuthenticator,
    *,
};
use chimera_contracts::auth::TlsFingerprint;

fn tls_config() -> HttpAccessConfig {
    HttpAccessConfig {
        enabled: true,
        tls: HttpTls::SelfSigned,
        ..Default::default()
    }
}

fn lan_config() -> HttpAccessConfig {
    HttpAccessConfig {
        listen: HttpListen::Lan,
        lan_allow: vec!["10.0.0.0/8".parse().unwrap()],
        ..tls_config()
    }
}

#[test]
fn an_origin_must_match_the_request_scheme_and_authority_exactly() {
    assert!(super::origin_matches(
        "https://LOCALHOST:8443",
        "https",
        "localhost:8443",
        443,
    ));
    assert!(super::origin_matches(
        "https://localhost:8443",
        "https",
        "LOCALHOST:8443",
        443,
    ));
    assert!(super::origin_matches(
        "https://localhost",
        "https",
        "localhost:443",
        443,
    ));
    assert!(super::origin_matches(
        "https://localhost:443",
        "https",
        "localhost",
        443,
    ));
    for refused in [
        "http://localhost:8443",
        "https://localhost:8443/path",
        "https://user@localhost:8443",
        "https://localhost:8443?key=value",
        "https://localhost:8443#fragment",
        "https://localhost:8444",
        "null",
    ] {
        assert!(
            !super::origin_matches(refused, "https", "localhost:8443", 443),
            "{refused}"
        );
    }
}

#[test]
fn a_lan_listener_admits_loopback_and_its_networks_only() {
    let lan = PeerPolicy::of(&HttpAccessConfig {
        listen: HttpListen::Lan,
        lan_allow: vec![
            "192.168.1.0/24".parse().unwrap(),
            "100.64.0.0/10".parse().unwrap(),
        ],
        ..tls_config()
    });
    for admitted in [
        "192.168.1.7",
        "100.101.102.103",
        "127.0.0.1",
        "::1",
        "::ffff:192.168.1.7",
    ] {
        let peer: IpAddr = admitted.parse().unwrap();
        assert!(lan.admits(peer), "{admitted}");
    }
    for refused in [
        "192.168.2.7",
        "10.0.0.1",
        "203.0.113.9",
        "fd00::1",
        "::ffff:10.0.0.1",
    ] {
        let peer: IpAddr = refused.parse().unwrap();
        assert!(!lan.admits(peer), "{refused}");
    }
    let any = PeerPolicy::of(&HttpAccessConfig {
        listen: HttpListen::Any,
        ..lan_config()
    });
    assert!(any.admits("203.0.113.9".parse().unwrap()));
}

#[test]
fn a_host_without_a_port_names_the_default_port_of_the_scheme() {
    // A browser leaves `:443` out of `Host` and `Origin` for an https URL.
    let lan = HttpEndpoint::lan(443, vec!["nyan.local".to_owned()]);
    for allowed in [
        "192.168.1.20",
        "192.168.1.20:443",
        "[::1]",
        "[fd00::5]:443",
        "nyan.local",
        "NYAN.local:443",
    ] {
        assert!(lan.allows(allowed), "{allowed}");
    }
    for refused in [
        "evil.example",
        "192.168.1.20:8443",
        "[::1",
        "[::1]x",
        // An IPv6 address is only valid in brackets.
        "::1",
        "fd00::5:443",
    ] {
        assert!(!lan.allows(refused), "{refused}");
    }

    // On another port the bare host is another port.
    let lan = HttpEndpoint::lan(8443, Vec::new());
    assert!(!lan.allows("192.168.1.20"));
    assert!(lan.allows("192.168.1.20:8443"));

    let https = HttpEndpoint::exact("127.0.0.1:443".into(), true);
    assert!(https.allows("127.0.0.1"));
    assert!(https.allows("127.0.0.1:443"));
    assert!(!https.allows("127.0.0.1:80"));
    let http = HttpEndpoint::exact("127.0.0.1:80".into(), false);
    assert!(http.allows("127.0.0.1"));
    assert!(!HttpEndpoint::exact("127.0.0.1:4000".into(), true).allows("127.0.0.1"));
    assert!(!HttpEndpoint::exact("127.0.0.1:1443".into(), true).allows("127.0.0.1"));
}

#[test]
fn a_loopback_endpoint_matches_only_its_authority() {
    let endpoint = HttpEndpoint::exact("127.0.0.1:4000".into(), true);
    assert!(endpoint.allows("127.0.0.1:4000"));
    assert!(!endpoint.allows("localhost:4000"));
    assert!(!endpoint.allows("127.0.0.1:4001"));
}

#[test]
fn a_secure_loopback_endpoint_also_matches_localhost() {
    let endpoint = HttpEndpoint::secure_loopback("127.0.0.1:4000".into());
    assert!(endpoint.allows("127.0.0.1:4000"));
    assert!(endpoint.allows("localhost:4000"));
    assert!(endpoint.allows("LOCALHOST:4000"));
    assert!(!endpoint.allows("localhost:4001"));
    assert!(!endpoint.allows("localhost.example:4000"));

    let endpoint = HttpEndpoint::secure_loopback("127.0.0.1:443".into());
    assert!(endpoint.allows("localhost"));
    assert!(endpoint.allows("localhost:443"));
}

#[tokio::test]
async fn https_presents_identity_and_sets_secure_cookie() {
    let identity = issued_identity(&[]);
    let fingerprint = identity.fingerprint();
    let source = Arc::new(StaticTlsIdentity::new(identity));
    let auth = Arc::new(MemoryAuthenticator::new());
    let server = HttpServerClient::spawn_with_tls(
        None,
        Arc::new(|| Ok(Router::new().route("/bridge/test", get(|| async { "ok" })))),
        auth.clone(),
        Some(source),
    )
    .await
    .unwrap();
    let status = server.configure(&tls_config()).await.unwrap();
    assert!(status.enabled);
    let url = status.url.unwrap();
    assert!(url.starts_with("https://127.0.0.1:"));
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .tls_danger_accept_invalid_certs(true)
        .tls_info(true)
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    // Test-only certificate acceptance; verify the exact presented certificate, not just the response.
    let response = client
        .get(auth.issue_launch_url(&url))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    let presented = response
        .extensions()
        .get::<reqwest::tls::TlsInfo>()
        .unwrap()
        .peer_certificate()
        .unwrap();
    assert_eq!(TlsFingerprint::of_certificate(presented), fingerprint);
    let cookie = response.headers()["set-cookie"].to_str().unwrap();
    assert!(cookie.contains("HttpOnly; SameSite=Strict"));
    assert!(cookie.ends_with("; Secure"));
    let anonymous = client
        .get(format!("{}/bridge/test", url.trim_end_matches('/')))
        .send()
        .await
        .unwrap();
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
    let foreign = client
        .get(format!("{}/bridge/test", url.trim_end_matches('/')))
        .header("origin", "https://foreign.example")
        .send()
        .await
        .unwrap();
    assert_eq!(foreign.status(), StatusCode::FORBIDDEN);
    server.shutdown().await.unwrap();
}

#[tokio::test]
async fn unavailable_certificate_and_cleartext_network_scope_never_bind() {
    let server = HttpServerClient::spawn(
        None,
        Arc::new(|| Ok(Router::new())),
        Arc::new(MemoryAuthenticator::new()),
    )
    .await
    .unwrap();
    for config in [
        tls_config(),
        HttpAccessConfig {
            enabled: true,
            listen: HttpListen::Any,
            tls: HttpTls::Http,
            ..Default::default()
        },
    ] {
        let status = server.configure(&config).await.unwrap();
        assert!(!status.enabled);
        assert_eq!(status.fault, Some(HttpServerFault::TlsUnavailable));
        assert_eq!(status.port, None);
        assert_eq!(status.url, None);
    }
    server.shutdown().await.unwrap();
}
