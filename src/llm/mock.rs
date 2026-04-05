//! Mock LLM adapter for testing.

use async_trait::async_trait;
use std::collections::VecDeque;
use std::sync::Mutex;

use super::traits::{CompletionConfig, LlmAdapter, ProviderError};

/// A mock LLM adapter that returns pre-configured responses.
///
/// Responses are returned in FIFO order. If no responses remain,
/// returns a default response or an error based on configuration.
pub struct MockLlmAdapter {
    responses: Mutex<VecDeque<Result<String, ProviderError>>>,
    default_response: Option<String>,
    call_count: Mutex<u32>,
    captured_prompts: Mutex<Vec<CompletionConfig>>,
}

impl MockLlmAdapter {
    /// Create a new mock adapter with no pre-configured responses.
    pub fn new() -> Self {
        Self {
            responses: Mutex::new(VecDeque::new()),
            default_response: None,
            call_count: Mutex::new(0),
            captured_prompts: Mutex::new(Vec::new()),
        }
    }

    /// Create a mock that always returns the same response.
    pub fn with_default(response: &str) -> Self {
        Self {
            responses: Mutex::new(VecDeque::new()),
            default_response: Some(response.to_string()),
            call_count: Mutex::new(0),
            captured_prompts: Mutex::new(Vec::new()),
        }
    }

    /// Queue a successful response.
    pub fn queue_response(&self, response: &str) {
        self.responses
            .lock()
            .unwrap()
            .push_back(Ok(response.to_string()));
    }

    /// Queue an error response.
    pub fn queue_error(&self, error: ProviderError) {
        self.responses.lock().unwrap().push_back(Err(error));
    }

    /// Get the number of times `complete` was called.
    pub fn call_count(&self) -> u32 {
        *self.call_count.lock().unwrap()
    }

    /// Get all captured prompts.
    pub fn captured_prompts(&self) -> Vec<CompletionConfig> {
        self.captured_prompts.lock().unwrap().clone()
    }
}

impl Default for MockLlmAdapter {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl LlmAdapter for MockLlmAdapter {
    async fn complete(&self, config: CompletionConfig) -> Result<String, ProviderError> {
        *self.call_count.lock().unwrap() += 1;
        self.captured_prompts.lock().unwrap().push(config);

        if let Some(response) = self.responses.lock().unwrap().pop_front() {
            return response;
        }

        if let Some(ref default) = self.default_response {
            return Ok(default.clone());
        }

        Err(ProviderError::Unavailable(
            "Mock: no responses queued".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_mock_default_response() {
        let mock = MockLlmAdapter::with_default("hello");
        let result = mock.complete(CompletionConfig::simple("test")).await;
        assert_eq!(result.unwrap(), "hello");
    }

    #[tokio::test]
    async fn test_mock_queued_responses() {
        let mock = MockLlmAdapter::new();
        mock.queue_response("first");
        mock.queue_response("second");

        let r1 = mock.complete(CompletionConfig::simple("a")).await.unwrap();
        let r2 = mock.complete(CompletionConfig::simple("b")).await.unwrap();
        assert_eq!(r1, "first");
        assert_eq!(r2, "second");
    }

    #[tokio::test]
    async fn test_mock_error_response() {
        let mock = MockLlmAdapter::new();
        mock.queue_error(ProviderError::RateLimited {
            retry_after_ms: 500,
        });

        let result = mock.complete(CompletionConfig::simple("test")).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_mock_call_count() {
        let mock = MockLlmAdapter::with_default("ok");
        assert_eq!(mock.call_count(), 0);
        mock.complete(CompletionConfig::simple("a")).await.unwrap();
        mock.complete(CompletionConfig::simple("b")).await.unwrap();
        assert_eq!(mock.call_count(), 2);
    }

    #[tokio::test]
    async fn test_mock_captures_prompts() {
        let mock = MockLlmAdapter::with_default("ok");
        mock.complete(CompletionConfig::simple("question1")).await.unwrap();
        mock.complete(CompletionConfig::with_system("sys", "question2"))
            .await
            .unwrap();

        let prompts = mock.captured_prompts();
        assert_eq!(prompts.len(), 2);
        assert_eq!(prompts[0].messages[0].1, "question1");
        assert_eq!(prompts[1].system.as_deref(), Some("sys"));
    }

    #[tokio::test]
    async fn test_mock_no_responses_no_default() {
        let mock = MockLlmAdapter::new();
        let result = mock.complete(CompletionConfig::simple("test")).await;
        assert!(result.is_err());
    }
}
