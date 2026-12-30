#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod transport;
mod updates;
fn app_navigation(url: &url::Url) -> bool {
    url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && ((url.scheme() == "tauri" && url.host_str() == Some("localhost"))
            || (url.scheme() == "http" && url.host_str() == Some("tauri.localhost")))
}
fn main() {
    let origin =
        std::env::var("TELLURIUM_API_ORIGIN").unwrap_or_else(|_| "http://127.0.0.1:18080".into());
    let transport = transport::Transport::new(&origin).expect("Invalid operator API origin");
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(tokio::sync::Mutex::new(transport))
        .manage(updates::DesktopUpdates::from_build())
        .invoke_handler(tauri::generate_handler![
            transport::api_request,
            transport::open_external,
            updates::desktop_update
        ])
        .setup(|app| {
            let config = app
                .config()
                .app
                .windows
                .first()
                .expect("main window configuration");
            tauri::WebviewWindowBuilder::from_config(app, config)?
                .on_navigation(app_navigation)
                .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
                .on_download(|_, _| false)
                .devtools(false)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Unable to start Tellurium");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packaged_deep_links_resolve_to_reader_index_with_csp() {
        let app = tauri::test::mock_builder()
            .build(tauri::generate_context!())
            .unwrap();
        for path in ["/", "/stories/route-24", "/updates"] {
            let asset = app
                .asset_resolver()
                .get_for_scheme(path.into(), false)
                .unwrap();
            assert!(asset.mime_type.starts_with("text/html"));
            let html = String::from_utf8(asset.bytes).unwrap();
            assert!(html.contains("id=\"root\""));
            assert!(html.contains("/assets/"));
            assert!(asset.csp_header.unwrap().contains("frame-src 'none'"));
        }
    }
    #[test]
    fn navigation_allows_only_packaged_history_routes() {
        for value in [
            "http://tauri.localhost/",
            "http://tauri.localhost/stories/route-24",
            "tauri://localhost/updates",
        ] {
            assert!(app_navigation(&url::Url::parse(value).unwrap()));
        }
        for value in [
            "https://example.com",
            "http://127.0.0.1:18186",
            "http://tauri.localhost:18186/",
            "http://user@tauri.localhost/",
            "file:///secret",
            "javascript:alert(1)",
        ] {
            assert!(!app_navigation(&url::Url::parse(value).unwrap()));
        }
    }
    #[test]
    fn config_keeps_one_unprivileged_window_and_restrictive_csp() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["build"]["frontendDist"], "../../frontend/dist");
        assert_eq!(config["app"]["windows"].as_array().unwrap().len(), 1);
        assert_eq!(config["app"]["windows"][0]["label"], "main");
        assert_eq!(config["app"]["windows"][0]["create"], false);
        let csp = config["app"]["security"]["csp"].as_str().unwrap();
        assert!(csp.contains("connect-src ipc: http://ipc.localhost"));
        for rule in [
            "object-src 'none'",
            "frame-src 'none'",
            "base-uri 'none'",
            "form-action 'none'",
        ] {
            assert!(csp.contains(rule));
        }
        let capability: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/main.json")).unwrap();
        assert_eq!(capability["windows"], serde_json::json!(["main"]));
        assert_eq!(capability["permissions"], serde_json::json!([]));
        assert!(capability.get("remote").is_none());
    }
}
