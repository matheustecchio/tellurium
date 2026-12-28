# syntax=docker/dockerfile:1
FROM rust:1.100-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d AS build
WORKDIR /src
COPY backend/ ./
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --locked --release --bins && \
    mkdir /out && cp target/release/api target/release/worker target/release/fixture target/release/admin target/release/migrate target/release/source_rights target/release/rotate_provider_keys target/release/editorial_import /out/

FROM debian:bookworm-slim@sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl libssl3 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --no-create-home --shell /usr/sbin/nologin reader
COPY --from=build /out/ /usr/local/bin/
USER reader
WORKDIR /tmp
EXPOSE 8080
CMD ["api"]
