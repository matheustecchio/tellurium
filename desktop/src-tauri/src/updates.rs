use reqwest::{redirect::Policy, Client};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use tauri::{AppHandle, State, WebviewWindow};
use tauri_plugin_updater::{Error, Update, UpdaterExt};
use tokio::sync::{oneshot, Mutex};
use url::Url;

const CHECK_TIMEOUT: Duration = Duration::from_secs(15);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(120);
const OFFER_TTL: Duration = Duration::from_secs(600);
const PACKAGE_LIMIT: usize = 64 * 1024 * 1024;
const NOTES_LIMIT: usize = 3000;

struct Channel {
    manifest: Url,
    public_key: &'static str,
}

impl Channel {
    fn new(manifest: &str, public_key: &'static str) -> Option<Self> {
        let manifest = Url::parse(manifest).ok()?;
        (secure(&manifest) && !public_key.trim().is_empty() && public_key.len() <= 4096).then_some(
            Self {
                manifest,
                public_key,
            },
        )
    }

    fn accepts(&self, url: &Url) -> bool {
        secure(url) && url.origin() == self.manifest.origin() && url.path().ends_with("-setup.exe")
    }
}

fn secure(url: &Url) -> bool {
    url.scheme() == "https"
        && url.domain().is_some()
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
}

#[derive(Clone, Default, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum Progress {
    Disabled,
    #[default]
    Idle,
    Current,
    Available {
        version: String,
        notes: String,
    },
    Downloading,
    Cancelling,
    Installing,
    Cancelled,
    Offline,
    Failed,
    Unverified,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    Status,
    Check,
    Install { version: String },
    Cancel,
}

#[derive(Serialize)]
pub struct Snapshot {
    channel: Option<String>,
    #[serde(flatten)]
    progress: Progress,
}

#[derive(Default)]
struct Pending {
    progress: Progress,
    offer: Option<(Update, Instant)>,
    cancellation: Option<oneshot::Sender<()>>,
}

pub struct DesktopUpdates {
    channel: Option<Channel>,
    pending: Mutex<Pending>,
}

impl DesktopUpdates {
    pub fn from_build() -> Self {
        let channel = match (
            option_env!("TELLURIUM_UPDATER_MANIFEST"),
            option_env!("TELLURIUM_UPDATER_PUBLIC_KEY"),
        ) {
            (Some(manifest), Some(key))
                if cfg!(all(
                    target_os = "windows",
                    target_arch = "x86_64",
                    not(debug_assertions)
                )) =>
            {
                Channel::new(manifest, key)
            }
            _ => None,
        };
        Self {
            channel,
            pending: Mutex::default(),
        }
    }

    async fn perform(&self, app: &AppHandle, action: Action) -> Snapshot {
        let Some(channel) = &self.channel else {
            return Snapshot {
                channel: None,
                progress: Progress::Disabled,
            };
        };
        let progress = match action {
            Action::Status => self.pending.lock().await.progress.clone(),
            Action::Check => self.check(app, channel).await,
            Action::Install { version } => self.install(&version).await,
            Action::Cancel => self.cancel().await,
        };
        Snapshot {
            channel: channel.manifest.host_str().map(str::to_owned),
            progress,
        }
    }

    async fn check(&self, app: &AppHandle, channel: &Channel) -> Progress {
        let mut pending = self.pending.lock().await;
        if matches!(
            pending.progress,
            Progress::Downloading | Progress::Cancelling | Progress::Installing
        ) {
            return pending.progress.clone();
        }
        pending.offer = None;
        let result = async {
            app.updater_builder()
                .endpoints(vec![channel.manifest.clone()])?
                .pubkey(channel.public_key)
                .timeout(CHECK_TIMEOUT)
                .configure_client(|client| {
                    client
                        .https_only(true)
                        .min_tls_version(reqwest::tls::Version::TLS_1_2)
                        .no_proxy()
                        .redirect(Policy::none())
                })
                .build()?
                .check()
                .await
        }
        .await;
        pending.progress = match result {
            Ok(Some(update)) if channel.accepts(&update.download_url) => {
                let progress = Progress::Available {
                    version: update.version.clone(),
                    notes: update
                        .body
                        .as_deref()
                        .unwrap_or("")
                        .chars()
                        .take(NOTES_LIMIT)
                        .collect(),
                };
                pending.offer = Some((update, Instant::now()));
                progress
            }
            Ok(Some(_)) => Progress::Failed,
            Ok(None) => Progress::Current,
            Err(Error::Reqwest(error)) => transport_error(error),
            Err(_) => Progress::Failed,
        };
        pending.progress.clone()
    }

    async fn install(&self, version: &str) -> Progress {
        let (update, cancel) = {
            let mut pending = self.pending.lock().await;
            if matches!(
                pending.progress,
                Progress::Downloading | Progress::Cancelling | Progress::Installing
            ) {
                return pending.progress.clone();
            }
            let Some((update, checked)) = pending.offer.take() else {
                return pending.progress.clone();
            };
            if update.version != version || checked.elapsed() >= OFFER_TTL {
                pending.progress = Progress::Idle;
                return Progress::Idle;
            }
            let (send, receive) = oneshot::channel();
            pending.cancellation = Some(send);
            pending.progress = Progress::Downloading;
            (update, receive)
        };
        let downloaded = tokio::select! {
            biased;
            _ = cancel => Err(Progress::Cancelled),
            result = download(&update) => result,
        };
        {
            let mut pending = self.pending.lock().await;
            pending.cancellation = None;
            if matches!(pending.progress, Progress::Cancelling) {
                pending.progress = Progress::Cancelled;
                return Progress::Cancelled;
            }
            pending.progress = Progress::Installing;
        }
        let progress = match downloaded {
            Ok(bytes) => match tokio::task::spawn_blocking(move || update.install(bytes)).await {
                Ok(Ok(())) => Progress::Current,
                _ => Progress::Failed,
            },
            Err(progress) => progress,
        };
        self.pending.lock().await.progress = progress.clone();
        progress
    }

    async fn cancel(&self) -> Progress {
        let mut pending = self.pending.lock().await;
        if matches!(pending.progress, Progress::Downloading) {
            if let Some(cancel) = pending.cancellation.take() {
                let _ = cancel.send(());
            }
            pending.progress = Progress::Cancelling;
        } else if !matches!(
            pending.progress,
            Progress::Cancelling | Progress::Installing
        ) {
            pending.offer = None;
            pending.progress = Progress::Cancelled;
        }
        pending.progress.clone()
    }
}

async fn download(update: &Update) -> Result<Vec<u8>, Progress> {
    let client = Client::builder()
        .https_only(true)
        .min_tls_version(reqwest::tls::Version::TLS_1_2)
        .no_proxy()
        .redirect(Policy::none())
        .timeout(DOWNLOAD_TIMEOUT)
        .build()
        .map_err(transport_error)?;
    let mut response = client
        .get(update.download_url.clone())
        .send()
        .await
        .map_err(transport_error)?;
    if !response.status().is_success()
        || response
            .content_length()
            .is_some_and(|size| size > PACKAGE_LIMIT as u64)
    {
        return Err(Progress::Failed);
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(transport_error)? {
        if bytes.len() + chunk.len() > PACKAGE_LIMIT {
            return Err(Progress::Failed);
        }
        bytes.extend(chunk);
    }
    update.verify(&bytes).map_err(|_| Progress::Unverified)?;
    Ok(bytes)
}

fn transport_error(error: reqwest::Error) -> Progress {
    if error.is_connect() || error.is_timeout() {
        Progress::Offline
    } else {
        Progress::Failed
    }
}

#[tauri::command]
pub async fn desktop_update(
    app: AppHandle,
    window: WebviewWindow,
    updates: State<'_, DesktopUpdates>,
    action: Action,
) -> Result<Snapshot, &'static str> {
    if window.label() != "main" {
        return Err("unavailable");
    }
    Ok(updates.perform(&app, action).await)
}

#[cfg(test)]
mod tests;
