//! One application-facing interface for local and externally hosted analysis.
//! The caller resolves the account, permission, revision, consent and budget
//! before constructing an adapter. Adapters cannot update sessions or reporting.
use super::{
    credentials::Config, external, local, Analysis, AnalysisRequest, ProviderError, Story,
};

pub(super) trait AnalysisProvider {
    async fn interpret(
        &self,
        story: &Story,
        request: &AnalysisRequest,
        language: &str,
    ) -> Result<Analysis, ProviderError>;
}

pub(super) struct Deterministic;

impl AnalysisProvider for Deterministic {
    async fn interpret(
        &self,
        story: &Story,
        request: &AnalysisRequest,
        language: &str,
    ) -> Result<Analysis, ProviderError> {
        Ok(local::interpret(story, request, language))
    }
}

pub(super) struct OpenAiCompatible<'a> {
    pub config: &'a Config,
    pub model: &'a str,
    pub key: &'a str,
}

impl AnalysisProvider for OpenAiCompatible<'_> {
    async fn interpret(
        &self,
        story: &Story,
        request: &AnalysisRequest,
        language: &str,
    ) -> Result<Analysis, ProviderError> {
        external::interpret(self.config, self.model, self.key, story, request, language).await
    }
}
