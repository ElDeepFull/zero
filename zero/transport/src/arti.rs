//! The real transport: Tor through Arti, one circuit family per operation class.
//!
//! # Framing
//!
//! The anonymity layer carries bytes, so the relay protocol defines when a response ends: the
//! relay writes a four byte big endian length, then exactly that many bytes. This module reads the
//! prefix, refuses a length above the caller's limit before allocating, and then reads the body.
//! Without a length prefix a client would have to read until EOF, which makes a slow or hostile
//! relay able to hold a connection open indefinitely.
//!
//! # Isolation
//!
//! One [`IsolationToken`] per [`OperationClass`], created at bootstrap and reused for the life of
//! the process. Requests of different classes therefore never share a circuit, so a relay that
//! sees a publish never sees the matching read.
//!
//! # State
//!
//! A client is constructed only when bootstrap succeeded, so `state()` returns
//! [`TransportState::Ready`]. If bootstrap fails, the caller builds a client around
//! [`OfflineTransport`](crate::OfflineTransport) instead. There is no partially working state and
//! no fallback: see the crate docs.

use crate::{AnonymityTransport, Endpoint, OperationClass, TransportError, TransportState};
use arti_client::{ErrorKind, HasKind, IsolationToken, StreamPrefs, TorClient, TorClientConfig};
use async_trait::async_trait;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tor_rtcompat::PreferredRuntime;

/// Bytes of length prefix on every relay response.
pub const RESPONSE_LENGTH_PREFIX: usize = 4;

/// Tor transport.
pub struct ArtiTransport {
    client: TorClient<PreferredRuntime>,
    tokens: [IsolationToken; 5],
    requests: AtomicU64,
}

impl ArtiTransport {
    /// Bootstrap Tor and return a ready transport.
    ///
    /// This reaches the Tor directory and builds circuits, which takes seconds and needs network.
    /// On failure the caller must surface offline rather than retry through another path.
    pub async fn bootstrap(config: TorClientConfig) -> Result<Self, TransportError> {
        let client = TorClient::create_bootstrapped(config)
            .await
            .map_err(map_arti_error)?;
        Ok(Self {
            client,
            tokens: std::array::from_fn(|_| IsolationToken::new()),
            requests: AtomicU64::new(0),
        })
    }

    /// How many requests this transport has carried, for diagnostics.
    pub fn requests(&self) -> u64 {
        self.requests.load(Ordering::Relaxed)
    }

    fn token_for(&self, class: OperationClass) -> IsolationToken {
        self.tokens[class.index()].clone()
    }
}

#[async_trait]
impl AnonymityTransport for ArtiTransport {
    async fn request(
        &self,
        class: OperationClass,
        endpoint: &Endpoint,
        request: &[u8],
        response_limit: usize,
    ) -> Result<Vec<u8>, TransportError> {
        if response_limit < RESPONSE_LENGTH_PREFIX {
            return Err(TransportError::ResponseTooLarge {
                received: 0,
                limit: response_limit,
            });
        }

        let mut prefs = StreamPrefs::new();
        prefs.set_isolation(self.token_for(class));

        let mut stream = self
            .client
            .connect_with_prefs((endpoint.host.as_str(), endpoint.port), &prefs)
            .await
            .map_err(map_arti_error)?;

        self.requests.fetch_add(1, Ordering::Relaxed);

        stream
            .write_all(request)
            .await
            .map_err(|_| TransportError::Unavailable {
                reason: "write failed".into(),
            })?;
        stream
            .flush()
            .await
            .map_err(|_| TransportError::Unavailable {
                reason: "flush failed".into(),
            })?;

        // Length prefix first, so a hostile relay cannot make us allocate without a bound.
        let mut prefix = [0u8; RESPONSE_LENGTH_PREFIX];
        stream
            .read_exact(&mut prefix)
            .await
            .map_err(|_| TransportError::MalformedResponse)?;
        let declared = u32::from_be_bytes(prefix) as usize;

        if declared + RESPONSE_LENGTH_PREFIX > response_limit {
            return Err(TransportError::ResponseTooLarge {
                received: declared + RESPONSE_LENGTH_PREFIX,
                limit: response_limit,
            });
        }

        let mut body = vec![0u8; declared];
        stream
            .read_exact(&mut body)
            .await
            .map_err(|_| TransportError::MalformedResponse)?;
        Ok(body)
    }

    fn state(&self) -> TransportState {
        TransportState::Ready
    }
}

/// Map an Arti error to a transport error without leaking anything about the user.
///
/// Only the error *kind* is kept: the detailed message can contain relay identities, directory
/// timestamps, and paths, which are noise in a UI banner and unhelpful in a crash report sent by a
/// user who values their privacy.
fn map_arti_error(err: arti_client::Error) -> TransportError {
    TransportError::Unavailable {
        reason: error_kind_label(err.kind()),
    }
}

/// Non sensitive label for an Arti error kind.
///
/// The kind's own description names the failure class ("error connecting to Tor", "network
/// directory is expired") and nothing else: no relay identity, no path, no timestamp. Matching on
/// variants would break on every Arti release and buy nothing, since the text is already safe.
fn error_kind_label(kind: ErrorKind) -> String {
    format!("tor: {kind}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_labels_are_plain_and_carry_no_paths() {
        for kind in [ErrorKind::TorAccessFailed, ErrorKind::BootstrapRequired] {
            let label = error_kind_label(kind);
            assert!(label.starts_with("tor: "), "{label}");
            assert!(!label.contains('/'), "labels must not carry paths: {label}");
        }
    }
}
