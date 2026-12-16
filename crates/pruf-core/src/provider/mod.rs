pub mod middleware;

use crate::PrufError;
use serde::{Deserialize, Serialize};
use std::{future::Future, pin::Pin};

#[derive(Debug, Clone)]
pub struct ProviderRequest {
    pub prompt: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProviderResponse {
    pub output: String,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
    pub latency_ms: u64,
    pub cost_usd: Option<f64>,
}

pub type ProviderFuture<'a> =
    Pin<Box<dyn Future<Output = Result<ProviderResponse, PrufError>> + Send + 'a>>;

pub trait Provider: Send + Sync {
    fn call<'a>(&'a self, request: &'a ProviderRequest) -> ProviderFuture<'a>;
}
