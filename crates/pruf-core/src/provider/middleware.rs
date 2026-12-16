use super::{Provider, ProviderFuture, ProviderRequest};
use crate::PrufError;
use backon::{ExponentialBuilder, Retryable};
use governor::{DefaultDirectRateLimiter, Quota, RateLimiter};
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

fn is_retryable(err: &PrufError) -> bool {
    match err {
        PrufError::Provider {
            status, transient, ..
        } => match status {
            Some(429 | 500 | 502 | 503 | 504) => true,
            Some(_) => false,
            None => *transient,
        },
        _ => false,
    }
}

pub struct ResilientProvider {
    inner: Arc<dyn Provider>,
    limiter: Option<DefaultDirectRateLimiter>,
    max_retries: usize,
}

impl ResilientProvider {
    pub fn new(
        inner: Arc<dyn Provider>,
        requests_per_second: Option<NonZeroU32>,
        max_retries: usize,
    ) -> Self {
        Self {
            inner,
            limiter: requests_per_second.map(|rps| RateLimiter::direct(Quota::per_second(rps))),
            max_retries,
        }
    }
}

impl Provider for ResilientProvider {
    fn call<'a>(&'a self, request: &'a ProviderRequest) -> ProviderFuture<'a> {
        Box::pin(async move {
            let backoff = ExponentialBuilder::default()
                .with_min_delay(Duration::from_millis(200))
                .with_max_delay(Duration::from_secs(10))
                .with_max_times(self.max_retries)
                .with_jitter();
            let inner = self.inner.as_ref();
            (|| async {
                if let Some(limiter) = &self.limiter {
                    limiter.until_ready().await;
                }
                inner.call(request).await
            })
            .retry(backoff)
            .sleep(tokio::time::sleep)
            .when(is_retryable)
            .notify(|err: &PrufError, dur: Duration| {
                tracing::warn!(
                    error = %err,
                    delay_ms = dur.as_millis(),
                    "retrying provider call"
                );
            })
            .await
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PrufError;
    use crate::provider::ProviderResponse;
    use std::time::{Duration, Instant};
    use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

    struct Endpoint(String);

    impl Provider for Endpoint {
        fn call<'a>(&'a self, _request: &'a ProviderRequest) -> ProviderFuture<'a> {
            Box::pin(async move {
                let response = reqwest::get(&self.0).await.unwrap();
                if response.status().is_success() {
                    Ok(ProviderResponse::default())
                } else {
                    Err(PrufError::Provider {
                        message: response.status().to_string(),
                        status: Some(response.status().as_u16()),
                        transient: false,
                    })
                }
            })
        }
    }

    #[tokio::test]
    async fn retries_only_transient_statuses_and_bounds_attempts() {
        for (status, failures, retries, success, limit) in [
            (429, 2, 2, true, None),
            (429, 1, 1, true, Some(NonZeroU32::MIN)),
            (503, 1, 1, true, None),
            (401, 1, 3, false, None),
            (400, 1, 3, false, None),
            (500, 2, 1, false, None),
        ] {
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .respond_with(ResponseTemplate::new(status))
                .up_to_n_times(failures)
                .expect(failures)
                .mount(&server)
                .await;
            Mock::given(method("GET"))
                .respond_with(ResponseTemplate::new(200))
                .expect(u64::from(success))
                .mount(&server)
                .await;
            let provider = ResilientProvider::new(Arc::new(Endpoint(server.uri())), limit, retries);
            let start = Instant::now();
            let result = provider
                .call(&ProviderRequest {
                    prompt: String::new(),
                })
                .await;
            assert_eq!(result.is_ok(), success, "{status}");
            if limit.is_some() {
                assert!(start.elapsed() >= Duration::from_millis(900));
            }
        }
    }

    #[tokio::test]
    async fn shared_limit_applies_to_concurrent_requests() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200))
            .expect(2)
            .mount(&server)
            .await;
        let provider =
            ResilientProvider::new(Arc::new(Endpoint(server.uri())), Some(NonZeroU32::MIN), 0);
        let req = ProviderRequest {
            prompt: String::new(),
        };
        let start = Instant::now();
        let (a, b) = tokio::join!(provider.call(&req), provider.call(&req));
        a.unwrap();
        b.unwrap();
        assert!(start.elapsed() >= Duration::from_millis(900));
    }
}
