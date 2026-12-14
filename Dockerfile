# syntax=docker/dockerfile:1.28
#
# Three stages: build the UI, build the server with the UI embedded in it, then
# ship the single resulting binary on a distroless base — no shell, no package
# manager, and a non-root user by default.

# ── 1. Web UI ────────────────────────────────────────────────────────────────
FROM node:26-trixie-slim AS ui

WORKDIR /ui

# Dependencies first, so a source-only change does not reinstall them.
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci --no-audit --no-fund

COPY frontend/ ./
RUN npm run build


# ── 2. Server ────────────────────────────────────────────────────────────────
# The manifests the dependency tree is built from below, with this crate's own
# version set to nought: a release changes nothing else in them, and must not
# send six hundred crates to be compiled again — the layer is kept by the
# content of these two files. The build of the sources takes the real ones.
FROM rust:1.100-trixie AS manifests

WORKDIR /m
COPY Cargo.toml Cargo.lock ./
RUN sed -i '0,/^version = /s/^version = .*/version = "0.0.0"/' Cargo.toml \
 && sed -i '/^name = "arr-metadata-server"$/{n;s/^version = .*/version = "0.0.0"/}' Cargo.lock

FROM rust:1.100-trixie AS server

WORKDIR /src

# `cargo auditable` writes the list of crates a binary was built from into the
# binary itself. That is how a scanner, or `cargo audit bin`, can say what is
# inside a container that has no package database for Rust, and how the SBOM
# the registry keeps beside the image lists them. Installed ahead of everything
# that changes, so that it is compiled once and the layer kept; the version is
# named because this runs in every build, and `--locked` keeps its own
# dependencies to the ones it was released with.
RUN cargo install --locked --version 0.7.7 cargo-auditable

# NASM assembles rav1e's x86_64 assembly, which makes an AVIF copy in less
# than half the time (the `avif-asm` feature; docs/media.md has the figures).
# On arm64 the C compiler already here assembles it, and NASM goes unused.
# The build stage's alone: nothing of it reaches the image. Unpinned: it
# comes from the base image's Debian release, and a pinned revision would
# break the build at Debian's next point release.
# hadolint ignore=DL3008
RUN apt-get update \
 && apt-get install --yes --no-install-recommends nasm \
 && rm -rf /var/lib/apt/lists/*

# The release profile optimises the whole program at once (`lto = "fat"`),
# which wants some 4 GB for its last step: CI's runners have it, and the
# published image is built so. A machine short of memory — a Docker VM
# shared with other containers — asks for thin LTO instead, which cargo takes
# from this variable: `docker build --build-arg CARGO_PROFILE_RELEASE_LTO=thin .`
ARG CARGO_PROFILE_RELEASE_LTO=fat

# Compile the dependency tree against a stub so it caches independently of the
# application sources, which change far more often.
#
# The bundled SQLite is compiled without its memory statistics, whose global
# mutex was the ceiling under many searches at once — the same flag
# `.cargo/config.toml` sets for a local build, which this stage does not copy.
ENV LIBSQLITE3_FLAGS="-DSQLITE_DEFAULT_MEMSTATUS=0"
COPY --from=manifests /m/Cargo.toml /m/Cargo.lock ./
COPY build.rs ./
RUN mkdir -p src \
 && echo 'fn main() {}' > src/main.rs \
 && cargo auditable build --release --locked --features avif-asm \
 && rm -rf src

COPY Cargo.toml Cargo.lock ./
COPY src/ ./src/
COPY migrations/ ./migrations/
# Served to the clients as the way to trust the authority; embedded at
# compile time, so the build needs it beside the sources.
COPY docker/trust-ca.sh ./docker/trust-ca.sh
COPY --from=ui /ui/dist/ ./frontend/dist/

# `touch` defeats the stale mtime left by the stub build.
RUN touch src/main.rs build.rs \
 && cargo auditable build --release --locked --features avif-asm \
 && strip target/release/arr-metadata-server \
 && mkdir -p /out/data

# The dependency list has to have come through the strip above: without it the
# image would say nothing about what is inside, and nothing would complain.
RUN readelf -S target/release/arr-metadata-server > /tmp/sections \
 && if ! grep -q '\.dep-v0' /tmp/sections; then \
      echo 'the dependency list (.dep-v0) is not in the binary' >&2; exit 1; \
    fi


# ── 3. Runtime ───────────────────────────────────────────────────────────────
FROM gcr.io/distroless/cc-debian13:nonroot AS runtime

COPY --from=server /src/target/release/arr-metadata-server /usr/local/bin/arr-metadata-server

# uid 65532 is distroless's `nonroot`, and /data is its from the start: a named
# volume takes that ownership over when it is made, and a bind-mounted directory
# must be given it — `chown 65532:65532 ./data` on the host.
COPY --from=server --chown=65532:65532 /out/data /data
WORKDIR /data
# By number, so that a host or an orchestrator that checks for a non-root
# user can tell without the image's passwd file.
USER 65532:65532

# Everything the server keeps, under the one directory a volume mounts:
# the relative defaults would land under /data/data otherwise.
ENV AMS_BIND_ADDRESS=0.0.0.0:8080 \
    AMS_DATABASE_URL=sqlite:///data/ams.db?mode=rwc \
    AMS_TLS_DIR=/data/tls \
    AMS_MEDIA_DIR=/data/media \
    AMS_LOG=info

# What the allocator frees goes back to the system at once, in pages of the
# system's own size. The pictures' copies are made in buffers of tens of
# megabytes, freed and made again all day; mimalloc kept what was freed a
# second before giving it back, and where the kernel hands every process
# huge pages (transparent_hugepage set to `always`, as Docker Desktop's is)
# gave back nothing a block still sat in two megabytes of. Under a library's
# import the server held twice what it does with neither, for the same
# work: docs/perf/memory.md. Either is undone by setting it on the container.
ENV MIMALLOC_PURGE_DELAY=0 \
    MIMALLOC_ALLOW_THP=0

EXPOSE 8080 443

# There is no shell here; the binary probes itself.
HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
    CMD ["/usr/local/bin/arr-metadata-server", "healthcheck"]

ENTRYPOINT ["/usr/local/bin/arr-metadata-server"]
