use super::*;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
#[test]
fn rejects_untrusted_inputs() {
    for origin in [
        "http://example.com",
        "http://localhost:18186",
        "https://user:pass@example.com",
        "https://example.com/path",
        "file:///x",
    ] {
        assert!(Transport::new(origin).is_err());
    }
    for (method, path, body) in [
        ("PATCH", "/api/v1/stories", None),
        ("GET", "https://example.com", None),
        ("GET", "/api/v1/../session", None),
        ("GET", "/api/v1/%73ession", None),
        ("POST", "/api/v1/stories", None),
        ("GET", "/api/v1/session", Some("{}")),
        ("PUT", "/api/v1/provider", Some("invalid")),
        ("GET", "/api/v1/session#x", None),
    ] {
        assert!(validate(method, path, body).is_err());
    }
    assert!(validate("PUT", "/api/v1/provider", Some(&"x".repeat(MAX_BODY + 1))).is_err());
    assert!(validate("GET", "/api/v1/stories?lang=pt-BR&q=route%2024", None).is_ok());
    assert!(validate("GET", "/api/v1/stories?view=updates", None).is_ok());
    for (method, path) in [
        ("GET", "/api/v1/session"),
        ("PUT", "/api/v1/account"),
        ("PUT", "/api/v1/topics/transport/follow"),
        ("PUT", "/api/v1/stories/route-24/read"),
        ("PUT", "/api/v1/stories/route-24/bookmark"),
        ("POST", "/api/v1/stories/route-24/analysis"),
        ("PUT", "/api/v1/sources/source-1"),
        ("DELETE", "/api/v1/provider"),
    ] {
        assert!(validate(method, path, None).is_ok());
    }
    let mut transport = Transport::new("http://127.0.0.1:18186").unwrap();
    assert!(transport.external("https://example.com/source").is_err());
    collect_links(
        &serde_json::json!({"sources":[{"url":"https://example.com/source"},{"url":"file:///secret"}]}),
        &mut transport.links,
    );
    assert!(transport.external("https://example.com/source").is_ok());
    collect_source_links(
        &serde_json::json!({"sources": [
            {"review_status":"approved", "terms_url":"https://example.com/terms", "license_url":"https://example.com/license"},
            {"review_status":"pending", "terms_url":"https://example.com/pending"}
        ]}),
        &mut transport.links,
    );
    assert!(transport.external("https://example.com/terms").is_ok());
    assert!(transport.external("https://example.com/license").is_ok());
    assert!(transport.external("https://example.com/pending").is_err());
    for url in [
        "https://example.com/other",
        "http://example.com/source",
        "file:///secret",
        "https://user@example.com/source",
    ] {
        assert!(transport.external(url).is_err());
    }
}
#[tokio::test]
async fn sessions_buffering_redirects_and_isolation() {
    let listener = TcpListener::bind("127.0.0.1:18186").await.unwrap();
    let server = tokio::spawn(async move {
        let responses = [
            (
                "200 OK",
                "Set-Cookie: tellurium_session=secret-test-token; HttpOnly; Path=/\r\n",
                "{}",
            ),
            ("200 OK", "", "{\"user\":null}"),
            ("200 OK", "", "{}"),
            (
                "302 Found",
                "Location: http://127.0.0.1:18186/stolen\r\n",
                "",
            ),
            ("200 OK", "Content-Length: 4194305\r\n", ""),
            (
                "204 No Content",
                "Set-Cookie: tellurium_session=; Max-Age=0\r\n",
                "",
            ),
            ("200 OK", "", "{}"),
        ];
        for (index, (status, headers, body)) in responses.into_iter().enumerate() {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut input = vec![0; 8192];
            let size = socket.read(&mut input).await.unwrap();
            let input = String::from_utf8_lossy(&input[..size]);
            let expected = match index {
                0 => "POST /api/v1/auth/login ",
                5 => "POST /api/v1/auth/logout ",
                _ => "GET /api/v1/session ",
            };
            assert!(input.starts_with(expected));
            assert_eq!(
                input.contains("tellurium_session=secret-test-token"),
                matches!(index, 1 | 3..=5)
            );
            if index == 0 || index == 5 {
                assert!(input.to_lowercase().contains("x-tellurium-client: 1"));
            }
            let length = if index == 4 {
                String::new()
            } else {
                format!("Content-Length: {}\r\n", body.len())
            };
            socket
                .write_all(
                    format!(
                        "HTTP/1.1 {status}\r\n{headers}{length}Connection: close\r\n\r\n{body}"
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
        }
        listener
    });
    let mut first = Transport::new("http://127.0.0.1:18186").unwrap();
    let mut second = Transport::new("http://127.0.0.1:18186").unwrap();
    let result = first
        .request("POST", "/api/v1/auth/login", Some("{}".into()))
        .await
        .unwrap();
    assert_eq!(result.status, 200);
    assert!(!result.body.contains("secret-test-token"));
    assert_eq!(
        first
            .request("GET", "/api/v1/session", None)
            .await
            .unwrap()
            .body,
        "{\"user\":null}"
    );
    second
        .request("GET", "/api/v1/session", None)
        .await
        .unwrap();
    assert_eq!(
        first.request("GET", "/api/v1/session", None).await.err(),
        Some(ERROR)
    );
    assert_eq!(
        first.request("GET", "/api/v1/session", None).await.err(),
        Some(ERROR)
    );
    assert_eq!(
        first
            .request("POST", "/api/v1/auth/logout", None)
            .await
            .unwrap()
            .body,
        ""
    );
    first.request("GET", "/api/v1/session", None).await.unwrap();
    let listener = server.await.unwrap();

    // Close-delimited responses exercise the streaming bound without Content-Length.
    let server = tokio::spawn(async move {
        for body in [
            format!("{{\"text\":\"{}\"}}", "x".repeat(128 * 1024)),
            "x".repeat(MAX_RESPONSE + 1),
            "not JSON".to_owned(),
        ] {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut input = [0; 8192];
            let size = socket.read(&mut input).await.unwrap();
            assert!(size > 0);
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n")
                .await
                .unwrap();
            // A client enforcing its bound can close before the final chunk.
            let _ = socket.write_all(body.as_bytes()).await;
        }
    });
    assert!(
        first
            .request("GET", "/api/v1/session", None)
            .await
            .unwrap()
            .body
            .len()
            > 128 * 1024
    );
    assert_eq!(
        first.request("GET", "/api/v1/session", None).await.err(),
        Some(ERROR)
    );
    assert_eq!(
        first.request("GET", "/api/v1/session", None).await.err(),
        Some(ERROR)
    );
    server.await.unwrap();
}
