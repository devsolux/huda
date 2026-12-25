# The Linux build and checks on a Mac, in the CPU's own architecture (scripts/linux.sh). The
# release does not use this image: its runners are Ubuntu 24.04 themselves.
# RUST_VERSION and PYTHON_VERSION come from rust-toolchain.toml and .python-version.
ARG PYTHON_VERSION
FROM public.ecr.aws/docker/library/python:${PYTHON_VERSION}-slim-bookworm AS python

FROM public.ecr.aws/docker/library/ubuntu:24.04@sha256:541f4bc68ba6724c7bbf055e3f8e9fd1be134f690a5521a22e7904249ed82f09
ARG RUST_VERSION
# git, jq and the libraries are for the checks and Python.
RUN apt-get update -q && DEBIAN_FRONTEND=noninteractive apt-get install -qy --no-install-recommends \
      ca-certificates curl git jq libbz2-1.0 libexpat1 libffi8 liblzma5 libsqlite3-0 libssl3t64 \
      libuuid1
COPY prerequisites.sh /tmp/prerequisites.sh
RUN sh /tmp/prerequisites.sh
COPY --from=python /usr/local /usr/local
RUN ldconfig
RUN useradd --create-home builder && install -d -o builder /target
USER builder
ENV PATH=/home/builder/.cargo/bin:/usr/local/bin:/usr/bin:/bin CARGO_TARGET_DIR=/target \
    PYTHONDONTWRITEBYTECODE=1
RUN set -eu; \
    case "$(uname -m)" in \
      aarch64) sum=62688ed6e38d7331725d3d7d6029811188350be85d74f07f6edf22929a8a9125;; \
      x86_64) sum=dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13;; \
    esac; \
    cd /tmp; \
    curl -fsSLO "https://static.rust-lang.org/rustup/archive/1.29.4/$(uname -m)-unknown-linux-gnu/rustup-init"; \
    echo "$sum  rustup-init" | sha256sum --check --strict; \
    chmod +x rustup-init; \
    ./rustup-init -y --no-modify-path --profile minimal --component rustfmt --component clippy \
      --default-toolchain "$RUST_VERSION"; \
    rm rustup-init; \
    mkdir -p /home/builder/.cargo/registry
WORKDIR /src
