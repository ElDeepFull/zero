//! Zéro anonymous transport.
//!
//! The only door out of the device. Every byte the app sends to or receives from the network goes
//! through [`AnonymityTransport`], and the trait has no method that could reach the network
//! directly.
//!
//! ```text
//! app ──▶ Client ──▶ AnonymityTransport (isolated per OperationClass) ──▶ relay
//!                        │
//!                        └── when unavailable: Offline, and nothing else happens
//! ```
//!
//! # The rule that makes or breaks the product
//!
//! There is no fallback. If the anonymous transport is unavailable, the app is offline. It is not
//! "degraded", it does not try the direct route "just for this request", and it does not retry in
//! the background through another path. One silent fallback would make the entire threat model a
//! fiction for exactly the user who needs it most.
//!
//! The rule is structural, not a policy comment: [`Client`] holds a `Box<dyn AnonymityTransport>`
//! and nothing else. There is no second egress to fall back to, and adding one would require
//! editing this file.
//!
//! # Feature flags
//!
//! - default: no Arti. The crate builds and tests in seconds, which keeps CI honest and lets
//!   contributors work without a Tor network.
//! - `arti`: the real Tor implementation, [`arti::ArtiTransport`].

#![deny(unsafe_code)]
#![warn(missing_docs)]
#![forbid(unsafe_op_in_unsafe_fn)]

pub mod class;
pub mod padding;

#[cfg(feature = "arti")]
pub mod arti;

pub use class::OperationClass;
pub use padding::{pad, unpad, PaddingError};

use async_trait::async_trait;
use std::sync::atomic::{AtomicU64, Ordering};

/// Where a request is going: a relay, identified by host name and port.
///
/// This is not a secret. Relays are public infrastructure; hiding *which relay* is not the
/// goal. Hiding *which client* is.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Endpoint {
    /// Host name, for example `relay1.example.org`. Never an address literal: the user never
    /// types one, and pinning a relay to an address would make it easier to block.
    pub host: String,
    /// Port.
    pub port: u16,
}

impl Endpoint {
    /// Build an endpoint from a host and a port.
    pub fn new(host: impl Into<String>, port: u16) -> Self {
        Self {
            host: host.into(),
            port,
        }
    }
}

/// Why a transport request failed.
#[derive(Debug, PartialEq, Eq)]
pub enum TransportError {
    /// The transport is not up. The caller must surface this, never route around it.
    Offline,
    /// The anonymity layer refused or dropped the connection.
    Unavailable {
        /// Short static reason, safe to display.
        reason: String,
    },
    /// The response exceeded the caller's limit.
    ResponseTooLarge {
        /// Bytes received before the limit was hit.
        received: usize,
        /// Limit that was configured.
        limit: usize,
    },
    /// The relay answered with something the caller could not parse.
    MalformedResponse,
}

impl core::fmt::Display for TransportError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            TransportError::Offline => f.write_str("offline: anonymous transport unavailable"),
            TransportError::Unavailable { reason } => write!(f, "transport unavailable: {reason}"),
            TransportError::ResponseTooLarge { received, limit } => {
                write!(f, "response too large: {received} > {limit}")
            }
            TransportError::MalformedResponse => f.write_str("malformed response"),
        }
    }
}

impl std::error::Error for TransportError {}

/// The only egress.
///
/// Implementations must ensure the underlying connection is anonymous with respect to the
/// caller's network location. They must not retry on a plain connection, and they must not
/// accept a caller supplied "use direct" flag, because there is no such flag.
#[async_trait]
pub trait AnonymityTransport: Send + Sync {
    /// Send one request over a circuit isolated for `class`, and read one response.
    async fn request(
        &self,
        class: OperationClass,
        endpoint: &Endpoint,
        request: &[u8],
        response_limit: usize,
    ) -> Result<Vec<u8>, TransportError>;

    /// Human readable state, for the UI banner. Must not reveal anything specific about the
    /// user: "connecting", "ready", "offline".
    fn state(&self) -> TransportState;
}

/// Coarse transport state, safe to display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportState {
    /// Building circuits.
    Connecting,
    /// Ready to carry requests.
    Ready,
    /// Not available. The app is offline by design; the UI must say so plainly.
    Offline,
}

/// A transport that is never available.
///
/// Used when bootstrap failed, when the platform forbids the network, and in tests that assert
/// the client surfaces offline rather than doing something clever.
pub struct OfflineTransport;

#[async_trait]
impl AnonymityTransport for OfflineTransport {
    async fn request(
        &self,
        _class: OperationClass,
        _endpoint: &Endpoint,
        _request: &[u8],
        _response_limit: usize,
    ) -> Result<Vec<u8>, TransportError> {
        Err(TransportError::Offline)
    }

    fn state(&self) -> TransportState {
        TransportState::Offline
    }
}

/// A client that owns exactly one transport and can never look elsewhere.
pub struct Client {
    transport: Box<dyn AnonymityTransport>,
    /// Counts attempts, so tests can prove that an offline result stops everything.
    attempts: AtomicU64,
}

impl Client {
    /// Build a client around a transport. There is deliberately no `with_direct_fallback`.
    pub fn new(transport: Box<dyn AnonymityTransport>) -> Self {
        Self {
            transport,
            attempts: AtomicU64::new(0),
        }
    }

    /// A client that is always offline.
    pub fn offline() -> Self {
        Self::new(Box::new(OfflineTransport))
    }

    /// The transport state.
    pub fn state(&self) -> TransportState {
        self.transport.state()
    }

    /// How many requests this client has attempted.
    pub fn attempts(&self) -> u64 {
        self.attempts.load(Ordering::Relaxed)
    }

    /// Send a request through the anonymous transport.
    ///
    /// On [`TransportError::Offline`] this returns immediately. It does not retry, does not try
    /// another transport, and does not queue the request for a later direct attempt.
    pub async fn send(
        &self,
        class: OperationClass,
        endpoint: &Endpoint,
        request: &[u8],
        response_limit: usize,
    ) -> Result<Vec<u8>, TransportError> {
        self.attempts.fetch_add(1, Ordering::Relaxed);
        if self.transport.state() == TransportState::Offline {
            return Err(TransportError::Offline);
        }
        self.transport
            .request(class, endpoint, request, response_limit)
            .await
    }
}

impl core::fmt::Debug for Client {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "Client({:?}, attempts={})",
            self.state(),
            self.attempts()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct CountingTransport {
        state: TransportState,
        calls: AtomicUsize,
        fail_with: Option<TransportError>,
    }

    impl CountingTransport {
        fn new(state: TransportState) -> Self {
            Self {
                state,
                calls: AtomicUsize::new(0),
                fail_with: None,
            }
        }

        fn failing(err: TransportError) -> Self {
            Self {
                state: TransportState::Ready,
                calls: AtomicUsize::new(0),
                fail_with: Some(err),
            }
        }
    }

    #[async_trait]
    impl AnonymityTransport for CountingTransport {
        async fn request(
            &self,
            _class: OperationClass,
            _endpoint: &Endpoint,
            request: &[u8],
            _limit: usize,
        ) -> Result<Vec<u8>, TransportError> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            if let Some(err) = &self.fail_with {
                return Err(match err {
                    TransportError::Offline => TransportError::Offline,
                    TransportError::Unavailable { reason } => TransportError::Unavailable {
                        reason: reason.clone(),
                    },
                    TransportError::ResponseTooLarge { received, limit } => {
                        TransportError::ResponseTooLarge {
                            received: *received,
                            limit: *limit,
                        }
                    }
                    TransportError::MalformedResponse => TransportError::MalformedResponse,
                });
            }
            Ok(request.to_vec())
        }

        fn state(&self) -> TransportState {
            self.state
        }
    }

    fn endpoint() -> Endpoint {
        Endpoint::new("relay.example.org", 443)
    }

    #[tokio::test]
    async fn offline_client_refuses_without_attempting_io() {
        let client = Client::offline();
        let err = client
            .send(OperationClass::Publish, &endpoint(), b"x", 1024)
            .await
            .unwrap_err();
        assert_eq!(err, TransportError::Offline);
        assert_eq!(client.state(), TransportState::Offline);
    }

    #[tokio::test]
    async fn ready_client_forwards_exactly_one_request() {
        let client = Client::new(Box::new(CountingTransport::new(TransportState::Ready)));
        let out = client
            .send(OperationClass::Read, &endpoint(), b"hi", 1024)
            .await
            .unwrap();
        assert_eq!(out, b"hi");
        assert_eq!(client.attempts(), 1);
    }

    #[tokio::test]
    async fn an_offline_transport_stops_everything() {
        // The transport exists but reports offline: the client must not try it.
        let transport = std::sync::Arc::new(CountingTransport::new(TransportState::Offline));
        struct Shared(std::sync::Arc<CountingTransport>);
        #[async_trait]
        impl AnonymityTransport for Shared {
            async fn request(
                &self,
                class: OperationClass,
                endpoint: &Endpoint,
                request: &[u8],
                limit: usize,
            ) -> Result<Vec<u8>, TransportError> {
                self.0.request(class, endpoint, request, limit).await
            }
            fn state(&self) -> TransportState {
                self.0.state()
            }
        }
        let client = Client::new(Box::new(Shared(transport.clone())));
        assert_eq!(
            client
                .send(OperationClass::Publish, &endpoint(), b"x", 8)
                .await
                .unwrap_err(),
            TransportError::Offline
        );
        assert_eq!(transport.calls.load(Ordering::Relaxed), 0);
    }

    #[tokio::test]
    async fn a_failure_is_not_retried_elsewhere() {
        let transport =
            std::sync::Arc::new(CountingTransport::failing(TransportError::Unavailable {
                reason: "circuit failed".into(),
            }));
        struct Shared(std::sync::Arc<CountingTransport>);
        #[async_trait]
        impl AnonymityTransport for Shared {
            async fn request(
                &self,
                class: OperationClass,
                endpoint: &Endpoint,
                request: &[u8],
                limit: usize,
            ) -> Result<Vec<u8>, TransportError> {
                self.0.request(class, endpoint, request, limit).await
            }
            fn state(&self) -> TransportState {
                self.0.state()
            }
        }
        let client = Client::new(Box::new(Shared(transport.clone())));
        assert!(client
            .send(OperationClass::Publish, &endpoint(), b"x", 8)
            .await
            .is_err());
        // Exactly one call: no retry, no second path.
        assert_eq!(transport.calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn client_debug_does_not_expose_the_transport() {
        let client = Client::offline();
        assert_eq!(format!("{client:?}"), "Client(Offline, attempts=0)");
    }

    #[test]
    fn endpoint_builder_keeps_host_and_port() {
        let e = Endpoint::new("relay", 9001);
        assert_eq!(e.host, "relay");
        assert_eq!(e.port, 9001);
    }
}
