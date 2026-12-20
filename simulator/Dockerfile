# Pin the official Rust build environment independently of the runtime.
FROM rust:1.99.0-slim-bookworm AS builder
RUN rustup component add clippy rustfmt llvm-tools-preview
ENV CARGO_HOME=/cargo CARGO_INCREMENTAL=0
WORKDIR /work
COPY Cargo.toml Cargo.lock ./
COPY core/ core/
COPY api/ api/
COPY node/ node/
COPY simulator/ simulator/
RUN --mount=type=cache,id=lots-registry,target=/cargo/registry,sharing=locked \
    --mount=type=cache,id=lots-rust-bookworm,target=/work/target,sharing=locked \
    rustc --version | grep -F 'rustc 1.99.0 ' && \
    cargo build --locked --release -p lotsofus-simulator && \
    install -m 755 target/release/lotsofus-simulator /usr/local/bin/lotsofus-simulator

# Formatting, linting and executable tests run against the same source snapshot.
FROM builder AS checks
RUN --network=none --mount=type=cache,id=lots-registry,target=/cargo/registry,sharing=locked \
    --mount=type=cache,id=lots-rust-bookworm,target=/work/target,sharing=locked \
    cargo fmt -p lotsofus-simulator -- --check && \
    cargo clippy --offline --locked --release -p lotsofus-simulator --all-targets -- -D warnings && \
    cargo test --offline --locked --release -p lotsofus-simulator && \
    bash simulator/coverage.sh

# No build inputs, Rust toolchain, archives or credentials enter the runtime image.
FROM ubuntu:26.04 AS simulation
COPY --from=checks /usr/local/bin/lotsofus-simulator /usr/local/bin/lotsofus-simulator
USER 65532:65532
ENTRYPOINT ["/usr/local/bin/lotsofus-simulator"]
