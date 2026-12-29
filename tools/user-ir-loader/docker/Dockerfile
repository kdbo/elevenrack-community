# Builds the Linux (x86_64, glibc) and Windows (x86_64, mingw) User IR Loader.
# Used by scripts/build_ir_loader.py; ALSA headers for midir on Linux.
FROM rust:1-bookworm

RUN apt-get update \
 && apt-get install -y --no-install-recommends gcc-mingw-w64-x86-64 libasound2-dev pkg-config \
 && rm -rf /var/lib/apt/lists/* \
 && rustup target add x86_64-pc-windows-gnu

ENV CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
WORKDIR /work
