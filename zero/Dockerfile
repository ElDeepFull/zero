# Reproducible build and test environment for Zéro.
#
# Two reasons this file exists rather than "just run cargo":
#   1. a security product must build identically on every machine, and the toolchain is
#      pinned in rust-toolchain.toml so the image and the host agree;
#   2. CI must not inherit whatever the host happens to have installed.
#
# rustls instead of native-tls, and SQLite compiled from source instead of a system library:
# no OpenSSL and no libsqlite3 in the image, which is also what mobile targets require.
FROM rust:1.92-slim-bookworm AS base

WORKDIR /src

# Dependency manifests first, so a source only change does not re-resolve the crate graph.
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY client/Cargo.toml client/
COPY crypto-core/Cargo.toml crypto-core/
COPY relay/Cargo.toml relay/
COPY transport/Cargo.toml transport/
RUN mkdir -p client/src crypto-core/src relay/src transport/src \
    && : > client/src/lib.rs \
    && : > crypto-core/src/lib.rs \
    && : > relay/src/lib.rs \
    && : > transport/src/lib.rs \
    && cargo fetch --locked

COPY . .

# Tests use default features, so the suite runs without a Tor network.
FROM base AS test
CMD ["cargo", "test", "--workspace", "--locked"]

# Lint gate, separate stage so CI can report it distinctly. Warnings are errors.
FROM base AS lint
RUN rustup component add rustfmt clippy
CMD ["sh", "-c", "cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings"]

# The Tor implementation. It pulls ~250 crates and compiles SQLite from source, so it is
# deliberately not part of the default test path.
FROM base AS arti
CMD ["cargo", "check", "-p", "zero-transport", "--features", "arti"]
