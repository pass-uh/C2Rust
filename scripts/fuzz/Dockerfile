FROM ubuntu:24.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      afl++ clang-18 libclang-rt-18-dev llvm-18 lld-18 build-essential binutils valgrind python3 git curl ca-certificates \
      unzip xz-utils lzip rsync pkg-config libssl-dev autoconf automake bison flex texinfo gawk && \
    ln -sf /usr/bin/clang-18 /usr/bin/clang && ln -sf /usr/bin/clang++-18 /usr/bin/clang++ && \
    rm -rf /var/lib/apt/lists/*

ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo XDG_DATA_HOME=/opt/share PATH=/opt/cargo/bin:$PATH
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.96.1 && \
    rustup toolchain install nightly-2023-09-05 nightly-2024-12-18 nightly-2026-07-02 --profile minimal -c rust-src && \
    ln -s /opt/rustup/toolchains/nightly-2026-07-02-x86_64-unknown-linux-gnu /opt/rustup/toolchains/nightly-x86_64-unknown-linux-gnu

RUN cargo install cargo-afl --version 0.18.2 --locked && \
    for t in nightly nightly-2024-12-18 nightly-2023-09-05; do cargo +$t afl config --build || exit 1; done && \
    chmod -R a+rX /opt/cargo /opt/rustup && chmod -R a+rwX /opt/share

RUN for t in nightly-2023-09-05 nightly-2024-12-18 nightly-2026-07-02; do rustup component add llvm-tools --toolchain $t || exit 1; done && \
    chmod -R a+rX /opt/rustup
