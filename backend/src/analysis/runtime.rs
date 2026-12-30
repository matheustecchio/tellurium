//! A single operator-configured runtime on the API process's loopback interface.
use super::{
    credentials, dispatch_guard, external, validate, AnalysisProvider, ModelDestination,
    ProviderError,
};
use crate::dto::{Analysis, AnalysisRequest, Story};
use serde::Serialize;
use sqlx::PgPool;
use std::{env, time::Duration};
use tokio::sync::Semaphore;

const PROVIDER: &str = "local-runtime";
const TIMEOUT: Duration = Duration::from_secs(20);
static SLOT: Semaphore = Semaphore::const_new(1);

#[derive(Serialize)]
pub struct Runtime {
    model: String,
    endpoint: String,
    #[serde(skip)]
    disable_thinking: bool,
}

impl Runtime {
    pub(super) fn load() -> Option<Self> {
        let port = env::var("AI_LOCAL_PORT").ok()?.trim().parse::<u16>().ok()?;
        let model = env::var("AI_LOCAL_MODEL").ok()?;
        let mut runtime = Self::new(port, &model)?;
        runtime.disable_thinking = env::var("AI_LOCAL_DISABLE_THINKING").as_deref() == Ok("true");
        Some(runtime)
    }

    fn new(port: u16, model: &str) -> Option<Self> {
        (port != 0 && credentials::valid_model(model)).then(|| Self {
            model: model.to_owned(),
            endpoint: format!("http://127.0.0.1:{port}/v1"),
            disable_thinking: false,
        })
    }
}

pub(super) async fn analyze(
    pool: &PgPool,
    reader: Option<&str>,
    story: &Story,
    request: &AnalysisRequest,
    language: &str,
    runtime: Option<Runtime>,
) -> Result<Analysis, ProviderError> {
    let runtime = runtime
        .filter(|_| reader.is_some())
        .ok_or(ProviderError::Disabled)?;
    validate(story, request, language)?;
    if !request.consent {
        return Err(ProviderError::Consent);
    }
    if request.revision != Some(story.summary.revision)
        || request.model.as_deref() != Some(&runtime.model)
        || request.endpoint.as_deref() != Some(&runtime.endpoint)
    {
        return Err(ProviderError::Conflict);
    }
    let _slot = SLOT.try_acquire().map_err(|_| ProviderError::Limited)?;
    let result = tokio::time::timeout(TIMEOUT, async {
        let gate = dispatch_guard(pool, story, ModelDestination::Loopback).await?;
        let result = runtime.interpret(story, request, language).await;
        gate.rollback().await?;
        result
    })
    .await
    .unwrap_or(Err(ProviderError::Timeout));
    if matches!(
        result,
        Err(ProviderError::Unavailable
            | ProviderError::Response
            | ProviderError::ModelMissing
            | ProviderError::Timeout)
    ) {
        crate::ops::provider_failure();
    }
    result
}

impl AnalysisProvider for Runtime {
    async fn interpret(
        &self,
        story: &Story,
        request: &AnalysisRequest,
        language: &str,
    ) -> Result<Analysis, ProviderError> {
        let client = reqwest::Client::builder()
            .no_proxy()
            .retry(reqwest::retry::never())
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(2))
            .build()
            .map_err(|_| ProviderError::Unavailable)?;
        let destination = client.post(format!("{}/chat/completions", self.endpoint));
        // This path never opens the credential store or attaches authentication.
        let mut result = external::exchange_request(
            destination,
            &self.model,
            "",
            story,
            request,
            language,
            self.disable_thinking,
        )
        .await?;
        result.provider = PROVIDER.into();
        Ok(result)
    }
}

#[cfg(test)]
mod tests;
