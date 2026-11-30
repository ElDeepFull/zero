//! Real Tor smoke test. Ignored by default: it reaches the Tor network and takes seconds.
//!
//! Run it deliberately:
//!     cargo test -p zero-transport --features arti -- --ignored --nocapture
#![cfg(feature = "arti")]

use zero_transport::arti::ArtiTransport;
use zero_transport::{
    AnonymityTransport, Endpoint, OperationClass, TransportError, TransportState,
};

#[tokio::test]
#[ignore = "reaches the Tor network"]
async fn bootstraps_and_reaches_the_network() {
    let transport = ArtiTransport::bootstrap(arti_client::TorClientConfig::default())
        .await
        .expect("bootstrap must succeed on a network that does not block Tor");

    assert_eq!(transport.state(), TransportState::Ready);

    // example.com does not speak the relay framing (4 byte length prefix), so a successful
    // circuit shows up as MalformedResponse once bytes start flowing. A circuit failure shows up
    // as Unavailable, and that is the case this test is meant to catch.
    let result = transport
        .request(
            OperationClass::Read,
            &Endpoint::new("example.com", 80),
            b"GET / HTTP/1.0\r\nHost: example.com\r\n\r\n",
            4096,
        )
        .await;

    match result {
        Ok(_) => {}
        Err(TransportError::MalformedResponse) => {}
        Err(other) => panic!("circuit did not carry the request: {other}"),
    }

    assert_eq!(transport.requests(), 1);
}
