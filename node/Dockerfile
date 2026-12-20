# Build the standalone archive process without Flutter or the simulator executable.
FROM rust:1.99.0-slim-bookworm AS builder
WORKDIR /work
ENV CARGO_HOME=/cargo CARGO_INCREMENTAL=0
COPY Cargo.toml Cargo.lock ./
COPY api api
COPY core core
COPY node node
COPY simulator simulator
RUN --mount=type=cache,id=lots-registry,target=/cargo/registry,sharing=locked \
    --mount=type=cache,id=lots-node,target=/work/target,sharing=locked \
    cargo build --locked --release -p lotsofus-node && \
    install -m 755 target/release/lotsofus-node /usr/local/bin/lotsofus-node

FROM ubuntu:26.04
COPY --from=builder /usr/local/bin/lotsofus-node /usr/local/bin/lotsofus-node
RUN install -d -o 65532 -g 65532 -m 700 /archive
USER 65532:65532
STOPSIGNAL SIGINT
ENTRYPOINT ["/usr/local/bin/lotsofus-node"]
CMD ["--serve","/archive"]
