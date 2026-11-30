//! The behavioural proof of AC-3 and AC-4: following produces no network attempt.
//!
//! The follow list does not even know a transport exists, so the strongest test is architectural
//! (read the source) plus a behavioural control. The control matters: a counter that always read
//! zero would prove nothing. So this test first proves the counter *works* by making one real
//! request through the transport, then resets and shows a hundred follows and unfollows leave it
//! at zero.

use async_trait::async_trait;
use std::sync::atomic::{AtomicUsize, Ordering};
use zero_client::{AccountRef, FollowList};
use zero_transport::{AnonymityTransport, Client, Endpoint, OperationClass, TransportState};

/// A transport that counts requests and answers them. The count is what the test asserts on: the
/// follow list has no handle to it, so it stays at zero until the test itself makes a request.
struct CountingTransport {
    calls: AtomicUsize,
}

#[async_trait]
impl AnonymityTransport for CountingTransport {
    async fn request(
        &self,
        _class: OperationClass,
        _endpoint: &Endpoint,
        request: &[u8],
        _limit: usize,
    ) -> Result<Vec<u8>, zero_transport::TransportError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(request.to_vec())
    }

    fn state(&self) -> TransportState {
        TransportState::Ready
    }
}

fn endpoint() -> Endpoint {
    Endpoint::new("relay.example.org", 443)
}

#[tokio::test]
async fn following_produces_zero_network_attempts() {
    // A live transport sits in the same process, fully reachable. The follow list still never
    // touches it, because the follow API does not accept it.
    let client = Client::new(Box::new(CountingTransport {
        calls: AtomicUsize::new(0),
    }));

    let mut list = FollowList::new();
    for i in 0..100u32 {
        let label = format!("account-{i}");
        let public_key = format!("key-{label}").into_bytes();
        let account = AccountRef::new(public_key, &label).unwrap();
        list.follow(account);
    }
    for id in list.iter().map(|a| a.id()).collect::<Vec<_>>() {
        list.unfollow(&id);
    }

    // The counter is untouched: following and unfollowing did not even attempt a request.
    assert_eq!(client.attempts(), 0, "follow must not touch the transport");

    // Control: prove the counter is not stuck at zero by making one real request.
    let _ = client
        .send(OperationClass::Read, &endpoint(), b"probe", 8)
        .await;
    assert_eq!(
        client.attempts(),
        1,
        "the counter itself must be trustworthy"
    );
}

#[test]
fn follows_and_account_source_never_import_the_transport() {
    // Architectural proof: the module that owns the graph has no path to the network.
    for (file, source) in [
        ("src/lib.rs", include_str!("../src/lib.rs")),
        ("src/follows.rs", include_str!("../src/follows.rs")),
        ("src/account.rs", include_str!("../src/account.rs")),
    ] {
        for token in [
            "zero_transport",
            "AnonymityTransport",
            "async fn follow",
            ".await",
        ] {
            assert!(
                !source.contains(token),
                "{file} must not mention {token}; the follow list is synchronous and offline"
            );
        }
    }
}
