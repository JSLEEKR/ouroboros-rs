//! LLM adapter trait and related types.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Error types for LLM provider operations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ProviderError {
    /// The provider is unavailable or unreachable.
    Unavailable(String),
    /// The request was malformed.
    InvalidRequest(String),
    /// Rate limit exceeded.
    RateLimited { retry_after_ms: u64 },
    /// Response could not be parsed.
    ParseError(String),
    /// Provider returned an error.
    ProviderError(String),
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(msg) => write!(f, "LLM unavailable: {msg}"),
            Self::InvalidRequest(msg) => write!(f, "Invalid request: {msg}"),
            Self::RateLimited { retry_after_ms } => {
                write!(f, "Rate limited, retry after {retry_after_ms}ms")
            }
            Self::ParseError(msg) => write!(f, "Parse error: {msg}"),
            Self::ProviderError(msg) => write!(f, "Provider error: {msg}"),
        }
    }
}

impl std::error::Error for ProviderError {}

/// Role in a conversation message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LlmRole {
    System,
    User,
    Assistant,
}

/// Configuration for a completion request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletionConfig {
    /// System prompt.
    pub system: Option<String>,
    /// Conversation messages as (role, content) pairs.
    pub messages: Vec<(LlmRole, String)>,
    /// Maximum tokens to generate.
    pub max_tokens: Option<u32>,
    /// Temperature (0.0 = deterministic, 1.0 = creative).
    pub temperature: Option<f64>,
}

impl CompletionConfig {
    /// Create a simple single-prompt completion config.
    pub fn simple(prompt: &str) -> Self {
        Self {
            system: None,
            messages: vec![(LlmRole::User, prompt.to_string())],
            max_tokens: None,
            temperature: None,
        }
    }

    /// Create a completion config with system prompt.
    pub fn with_system(system: &str, prompt: &str) -> Self {
        Self {
            system: Some(system.to_string()),
            messages: vec![(LlmRole::User, prompt.to_string())],
            max_tokens: None,
            temperature: None,
        }
    }
}

/// Trait for LLM providers — implement this for any LLM backend.
#[async_trait]
pub trait LlmAdapter: Send + Sync {
    /// Send a completion request and return the response text.
    async fn complete(&self, config: CompletionConfig) -> Result<String, ProviderError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_completion_config_simple() {
        let config = CompletionConfig::simple("Hello");
        assert!(config.system.is_none());
        assert_eq!(config.messages.len(), 1);
        assert_eq!(config.messages[0].0, LlmRole::User);
        assert_eq!(config.messages[0].1, "Hello");
    }

    #[test]
    fn test_completion_config_with_system() {
        let config = CompletionConfig::with_system("You are helpful", "Hello");
        assert_eq!(config.system.as_deref(), Some("You are helpful"));
        assert_eq!(config.messages.len(), 1);
    }

    #[test]
    fn test_provider_error_display() {
        let err = ProviderError::Unavailable("timeout".into());
        assert!(err.to_string().contains("timeout"));

        let err = ProviderError::RateLimited { retry_after_ms: 1000 };
        assert!(err.to_string().contains("1000"));
    }

    #[test]
    fn test_provider_error_serialization() {
        let err = ProviderError::ParseError("bad json".into());
        let json = serde_json::to_string(&err).unwrap();
        let deserialized: ProviderError = serde_json::from_str(&json).unwrap();
        match deserialized {
            ProviderError::ParseError(msg) => assert_eq!(msg, "bad json"),
            _ => panic!("Wrong variant"),
        }
    }
}
