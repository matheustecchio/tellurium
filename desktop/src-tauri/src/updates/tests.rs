use super::*;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

const KNOWN: &str = include_str!("fixtures/known.pub");
const UNKNOWN: &str = include_str!("fixtures/unknown.pub");
const SIGNATURE: &str = include_str!("fixtures/payload.sig");
const PAYLOAD: &[u8] = b"Tellurium offline updater fixture. This is not an executable.";

#[test]
fn channel_is_disabled_in_development_and_accepts_only_its_nsis_origin() {
    assert!(DesktopUpdates::from_build().channel.is_none());
    assert!(Channel::new("https://updates.example.test/latest.json", "").is_none());
    assert!(Channel::new("http://updates.example.test/latest.json", KNOWN).is_none());
    assert!(Channel::new("https://update@updates.example.test/latest.json", KNOWN).is_none());
    let channel = Channel::new("https://updates.example.test/latest.json", KNOWN).unwrap();
    assert!(channel.accepts(&Url::parse("https://updates.example.test/app-setup.exe").unwrap()));
    for bad in [
        "http://updates.example.test/app-setup.exe",
        "https://other.example.test/app-setup.exe",
        "https://updates.example.test:8443/app-setup.exe",
        "https://updates.example.test/app.msi",
        "https://updates.example.test/app-setup.exe?token=unreviewed",
    ] {
        assert!(!channel.accepts(&Url::parse(bad).unwrap()));
    }
}

async fn fixture_update(version: &str, key: &str) -> Result<Option<Update>, Error> {
    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = Url::parse(&format!(
        "http://{}/latest.json",
        socket.local_addr().unwrap()
    ))
    .unwrap();
    let body = serde_json::json!({
        "version": version,
        "url": "https://updates.example.test/fictional-setup.exe",
        "signature": SIGNATURE.trim(),
        "notes": "Synthetic release metadata."
    })
    .to_string();
    let server = tokio::spawn(async move {
        let (mut client, _) = socket.accept().await.unwrap();
        let mut input = [0; 4096];
        let received = client.read(&mut input).await.unwrap();
        assert!(input[..received].starts_with(b"GET /latest.json "));
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        client.write_all(response.as_bytes()).await.unwrap();
    });

    let mut context = tauri::generate_context!();
    // This local HTTP exception exists only in this mock app. It serves a
    // manifest and never downloads or starts an installer.
    context.config_mut().plugins.0.insert(
        "updater".into(),
        serde_json::json!({
            "pubkey": key.trim(),
            "requireSignedVersion": true,
            "dangerousInsecureTransportProtocol": true,
        }),
    );
    let app = tauri::test::mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .build(context)
        .unwrap();
    let result = app
        .updater_builder()
        .endpoints(vec![endpoint])?
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()?
        .check()
        .await;
    server.await.unwrap();
    result
}

#[tokio::test]
async fn offline_signed_fixture_verifies_and_rejects_changes_unknown_keys_and_wrong_version() {
    let update = fixture_update("0.2.0", KNOWN).await.unwrap().unwrap();
    assert_eq!(update.version, "0.2.0");
    update.verify(PAYLOAD).unwrap();
    assert!(update.verify(b"Different synthetic package").is_err());
    assert!(fixture_update("0.2.0", UNKNOWN)
        .await
        .unwrap()
        .unwrap()
        .verify(PAYLOAD)
        .is_err());
    assert!(matches!(
        fixture_update("0.3.0", KNOWN)
            .await
            .unwrap()
            .unwrap()
            .verify(PAYLOAD),
        Err(Error::SignedVersionMismatch { .. })
    ));
    assert!(fixture_update("0.1.0", KNOWN).await.unwrap().is_none());
    assert!(fixture_update("not-a-version", KNOWN).await.is_err());
}
