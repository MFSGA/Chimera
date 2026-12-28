//! Cache hits retain the original icon bytes without another network operation.
//! See docs/testing/contracts/icon-cache-readback.md.

use std::sync::Arc;

use bytes::Bytes;
use chimera_contracts::net::MockIconFetcher;
use sha2::Digest as _;

use super::IconService;

#[tokio::test]
async fn fetches_and_caches_icons_with_the_callers_port() {
    let temp = tempfile::tempdir().unwrap();
    let paths = chimera_paths::PathResolver::with_base_dirs(
        camino::Utf8PathBuf::from_path_buf(temp.path().to_path_buf()).unwrap(),
        camino::Utf8PathBuf::from_path_buf(temp.path().join("data")).unwrap(),
    );
    let mut fetcher = MockIconFetcher::new();
    fetcher
        .expect_fetch()
        .times(1)
        .withf(|url, port| url.as_str() == "https://icons.example/icon.png" && *port == 7891)
        .return_once(|_, _| Ok(("image/png".into(), Bytes::from_static(b"cached icon"))));
    let service = IconService::new(paths, Arc::new(fetcher));

    for port in [7891, 7892] {
        assert_eq!(
            service
                .get_cached_icon("https://icons.example/icon.png", port)
                .await
                .unwrap(),
            ("image/png".into(), Bytes::from_static(b"cached icon"))
        );
    }
}

#[tokio::test]
async fn write_completes_before_get_cached_icon_returns() {
    let temp = tempfile::tempdir().unwrap();
    let paths = chimera_paths::PathResolver::with_base_dirs(
        camino::Utf8PathBuf::from_path_buf(temp.path().to_path_buf()).unwrap(),
        camino::Utf8PathBuf::from_path_buf(temp.path().join("data")).unwrap(),
    );
    let cache_dir = paths.cache_dir().join("icons").into_std_path_buf();
    let payload = Bytes::from(vec![0x5a; 64 * 1024]);
    let expected = payload.clone();
    let mut fetcher = MockIconFetcher::new();
    fetcher
        .expect_fetch()
        .times(16)
        .returning(move |_, _| Ok(("image/png".into(), payload.clone())));
    let service = IconService::new(paths, Arc::new(fetcher));

    for i in 0..16 {
        let url = format!("https://icons.example/icon-{i}.png");
        let first = service.get_cached_icon(&url, 7891).await.unwrap();
        assert_eq!(first, ("image/png".into(), expected.clone()));

        let hash = sha2::Sha256::digest(url.as_bytes());
        let cache_file = cache_dir.join(format!("{}.bin", hex::encode(hash)));
        let on_disk = std::fs::read(&cache_file).unwrap();
        let cached: super::CacheFile<'static> = postcard::from_bytes(&on_disk).unwrap();
        assert_eq!(cached.mime, "image/png");
        assert_eq!(cached.bytes, expected);

        let second = service.get_cached_icon(&url, 7891).await.unwrap();
        assert_eq!(second, ("image/png".into(), expected.clone()));
    }
}

#[tokio::test]
async fn replaces_an_incomplete_cache_entry_before_returning() {
    let temp = tempfile::tempdir().unwrap();
    let paths = chimera_paths::PathResolver::with_base_dirs(
        camino::Utf8PathBuf::from_path_buf(temp.path().to_path_buf()).unwrap(),
        camino::Utf8PathBuf::from_path_buf(temp.path().join("data")).unwrap(),
    );
    let url = "https://icons.example/incomplete.png";
    let hash = sha2::Sha256::digest(url.as_bytes());
    let cache_dir = paths.cache_dir().join("icons").into_std_path_buf();
    std::fs::create_dir_all(&cache_dir).unwrap();
    let cache_file = cache_dir.join(format!("{}.bin", hex::encode(hash)));
    std::fs::write(&cache_file, [0x09, b'i']).unwrap();

    let mut fetcher = MockIconFetcher::new();
    fetcher
        .expect_fetch()
        .times(1)
        .withf(move |requested, port| requested.as_str() == url && *port == 7891)
        .return_once(|_, _| Ok(("image/png".into(), Bytes::from_static(b"recovered"))));
    let service = IconService::new(paths, Arc::new(fetcher));
    let expected = ("image/png".to_owned(), Bytes::from_static(b"recovered"));
    assert_eq!(service.get_cached_icon(url, 7891).await.unwrap(), expected);

    let on_disk = std::fs::read(&cache_file).unwrap();
    let cached: super::CacheFile<'static> = postcard::from_bytes(&on_disk).unwrap();
    assert_eq!((cached.mime.into_owned(), cached.bytes), expected);
    assert_eq!(service.get_cached_icon(url, 7892).await.unwrap(), expected);
}
