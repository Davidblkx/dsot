# syntax=docker/dockerfile:1

# The builders run on the platform of the computer, also for images of another.
FROM --platform=$BUILDPLATFORM docker.io/library/node:22-slim AS web-builder
WORKDIR /app/apps/web
COPY apps/web/package.json apps/web/package-lock.json ./
RUN npm ci
COPY apps/web ./
RUN npm run build

# The newest stable toolchain; the workspace needs one with the 2024 edition.
FROM --platform=$BUILDPLATFORM docker.io/library/rust:1-bookworm AS rust-builder
ARG TARGETARCH
RUN case "$TARGETARCH" in \
        amd64) triple=x86_64-linux-gnu package=x86-64-linux-gnu ;; \
        arm64) triple=aarch64-linux-gnu package=aarch64-linux-gnu ;; \
        *) echo "unsupported platform: $TARGETARCH" >&2; exit 1 ;; \
    esac \
    && if ! command -v "$triple-gcc" >/dev/null; then \
        apt-get update \
        && apt-get install -y --no-install-recommends "gcc-$package" "libc6-dev-$TARGETARCH-cross" \
        && rm -rf /var/lib/apt/lists/*; \
    fi \
    && rustup target add "${triple%%-*}-unknown-linux-gnu"
WORKDIR /src
COPY Cargo.toml Cargo.lock clippy.toml ./
COPY crates crates
COPY apps/cli apps/cli
# The caches keep dependencies between builds. They are not part of the image,
# so the program has to be copied out. `sharing=locked` prevents parallel
# multi-arch builds from racing while unpacking crates into the shared registry.
# A server has no speakers: `--no-default-features` leaves out `dsot play`, which
# would need ALSA.
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/src/target,id=dsot-target-${TARGETARCH},sharing=locked \
    case "$TARGETARCH" in amd64) arch=x86_64 ;; arm64) arch=aarch64 ;; esac \
    && export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc \
        CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
    && cargo build --release --locked -p dsot-cli --no-default-features --target "$arch-unknown-linux-gnu" \
    && cp "target/$arch-unknown-linux-gnu/release/dsot" /usr/local/bin/dsot

FROM docker.io/library/debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 1000 --create-home dsot \
    && mkdir -p /data /music /opt/dsot/web \
    && chown -R dsot:dsot /data /music /opt/dsot
COPY --from=rust-builder /usr/local/bin/dsot /usr/local/bin/dsot
COPY --from=web-builder /app/apps/web/dist /opt/dsot/web

# The configuration is in /data/config/dsot/config.toml, so that changes made
# through the API are kept.
ENV DSOT_DATA_DIR=/data \
    DSOT_HTTP_ENABLED=true \
    DSOT_HTTP_BIND=0.0.0.0:8080 \
    DSOT_HTTP_WEB_DIR=/opt/dsot/web \
    XDG_CONFIG_HOME=/data/config
USER dsot
VOLUME ["/data", "/music"]
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s \
    CMD curl -fsS http://127.0.0.1:8080/api/v1/health || exit 1
ENTRYPOINT ["dsot"]
CMD ["serve"]
