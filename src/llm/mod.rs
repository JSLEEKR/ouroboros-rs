//! LLM abstraction layer — trait-based interface with mock for testing.

mod mock;
mod traits;

pub use mock::MockLlmAdapter;
pub use traits::{CompletionConfig, LlmAdapter, LlmRole, ProviderError};
