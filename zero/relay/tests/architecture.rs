//! Architecture tests: the properties that a unit test cannot reach.
//!
//! AC-2 of spec 0002 says a relay never receives, stores, or logs the address of a publisher or
//! reader. You cannot assert that by calling a function, because the point is that the capability
//! does not exist. So this test does the next best thing: it reads this crate's own source at
//! compile time and fails if an address shaped identifier or a logging macro ever appears in code.
//!
//! Comment lines are ignored, so the documentation can discuss the concept it forbids.

/// Every source file of the crate, as it is compiled.
const SOURCES: &[(&str, &str)] = &[
    ("src/lib.rs", include_str!("../src/lib.rs")),
    ("src/handle.rs", include_str!("../src/handle.rs")),
    ("src/pow.rs", include_str!("../src/pow.rs")),
    ("src/store.rs", include_str!("../src/store.rs")),
    ("src/transport.rs", include_str!("../src/transport.rs")),
];

/// Identifiers that would mean the relay can hold or emit an address.
const FORBIDDEN_ADDRESS: &[&str] = &[
    "SocketAddr",
    "IpAddr",
    "ip_addr",
    "ipaddr",
    "peer_addr",
    "remote_addr",
    "local_addr",
    "sockaddr",
    "user_agent",
    "x_forwarded_for",
];

/// Macros and modules that would mean the relay keeps a record it could later be made to produce.
const FORBIDDEN_LOGGING: &[&str] = &[
    "println!",
    "eprintln!",
    "print!",
    "dbg!",
    "log::",
    "tracing::",
    "env_logger",
    "slog",
    "std::fs",
    "std::net",
];

/// Strip comment-only lines so documentation may name what the code may not use.
fn code_lines(source: &str) -> impl Iterator<Item = (usize, &str)> {
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            let t = line.trim_start();
            !(t.starts_with("//") || t.is_empty())
        })
        .map(|(i, line)| (i + 1, line))
}

#[test]
fn no_address_shaped_identifier_in_code() {
    let mut hits = Vec::new();
    for (file, source) in SOURCES {
        for (line_no, line) in code_lines(source) {
            for token in FORBIDDEN_ADDRESS {
                if line.contains(token) {
                    hits.push(format!("{file}:{line_no} uses {token}: {}", line.trim()));
                }
            }
        }
    }
    assert!(
        hits.is_empty(),
        "the relay must be unable to hold an address, but found:\n{}",
        hits.join("\n")
    );
}

#[test]
fn no_logging_in_code() {
    let mut hits = Vec::new();
    for (file, source) in SOURCES {
        for (line_no, line) in code_lines(source) {
            for token in FORBIDDEN_LOGGING {
                if line.contains(token) {
                    hits.push(format!("{file}:{line_no} uses {token}: {}", line.trim()));
                }
            }
        }
    }
    assert!(
        hits.is_empty(),
        "the relay must keep no request record, but found:\n{}",
        hits.join("\n")
    );
}

#[test]
fn dependencies_stay_minimal() {
    let manifest = include_str!("../Cargo.toml");
    // A relay operator must be able to audit this crate in one sitting. Anything beyond a hash
    // function and a memory wiper is a smell, and any logging or networking crate is a defect.
    for forbidden in [
        "log =",
        "tracing =",
        "env_logger",
        "slog",
        "hyper",
        "axum",
        "actix",
        "tokio-postgres",
        "sqlx",
        "reqwest",
        "openssl",
    ] {
        assert!(
            !manifest.contains(forbidden),
            "relay manifest must not depend on {forbidden}"
        );
    }
}

#[test]
fn store_records_only_the_documented_fields() {
    // The record is (class, bytes, expires_at). If a fourth field ever appears in `StoredBlob`,
    // this test forces the author to justify it here, in the open.
    let store = include_str!("../src/store.rs");
    let struct_start = store
        .find("pub struct StoredBlob {")
        .expect("StoredBlob must exist");
    let struct_end = store[struct_start..]
        .find('}')
        .map(|i| struct_start + i)
        .expect("StoredBlob must be closed");
    let body = &store[struct_start..struct_end];

    let fields: Vec<&str> = body
        .lines()
        // Skip the opening line, which is `pub struct StoredBlob {` and not a field.
        .filter(|l| !l.contains("struct "))
        .filter_map(|l| l.trim().strip_prefix("pub "))
        .filter_map(|l| l.split(':').next())
        .collect();

    assert_eq!(
        fields,
        vec!["class", "bytes", "expires_at"],
        "StoredBlob grew a field: every new field is a new thing a relay could be forced to hand over"
    );
}
