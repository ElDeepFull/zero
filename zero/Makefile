# One way to do each thing, so a command that works locally also works in CI.
#
# Host builds use the toolchain pinned in rust-toolchain.toml. Container builds use the
# Dockerfile, which pins the same version and needs no OpenSSL or system SQLite.

CARGO_HOME ?= $(CURDIR)/../.cargohome
# buildx keeps an activity file here; on a locked down machine ~/.docker is read only.
DOCKER_CONFIG ?= $(CURDIR)/../.docker-config
export CARGO_HOME DOCKER_CONFIG

IMAGE ?= zero-test:local
REGISTRY_VOLUME ?= zero-cargo-registry
TARGET_VOLUME ?= zero-target

DOCKER_RUN = docker run --rm \
	-v $(REGISTRY_VOLUME):/usr/local/cargo/registry \
	-v $(TARGET_VOLUME):/src/target

.PHONY: help test test-docker test-docker-live lint lint-docker arti arti-docker fmt audit image

help:
	@echo "make test             workspace tests, host toolchain"
	@echo "make test-docker      workspace tests, inside the pinned image"
	@echo "make test-docker-live same but mounting the working tree, no rebuild"
	@echo "make lint             fmt check and clippy, warnings are errors"
	@echo "make lint-docker      same inside the image"
	@echo "make arti             check the transport crate with the Tor implementation"
	@echo "make arti-docker      same inside the image (no host system deps needed)"
	@echo "make image            build the test image"
	@echo "make audit            cargo audit inside the image"

test:
	cargo test --workspace

image:
	mkdir -p $(DOCKER_CONFIG)
	docker build --target test -t $(IMAGE) .

test-docker: image
	$(DOCKER_RUN) $(IMAGE) cargo test --workspace --locked

# Mounts the working tree so a source edit does not need an image rebuild. Slower to start,
# faster to iterate.
test-docker-live:
	mkdir -p $(DOCKER_CONFIG)
	docker build --target test -t $(IMAGE) .
	docker run --rm \
		-v $(CURDIR):/src \
		-v $(REGISTRY_VOLUME):/usr/local/cargo/registry \
		-v $(TARGET_VOLUME):/src/target \
		$(IMAGE) cargo test --workspace --locked

lint:
	cargo fmt --check
	cargo clippy --workspace --all-targets -- -D warnings

lint-docker: image
	$(DOCKER_RUN) $(IMAGE) sh -c 'cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings'

arti:
	cargo check -p zero-transport --features arti

arti-docker:
	mkdir -p $(DOCKER_CONFIG)
	docker build --target arti -t $(IMAGE)-arti .
	$(DOCKER_RUN) $(IMAGE)-arti cargo check -p zero-transport --features arti

fmt:
	cargo fmt

audit:
	mkdir -p $(DOCKER_CONFIG)
	docker run --rm -v $(CURDIR):/src -w /src rust:1.92-slim-bookworm \
		sh -c 'cargo install cargo-audit --locked && cargo audit'
