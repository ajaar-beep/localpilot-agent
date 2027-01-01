#!/bin/bash
# Build LocalPilot fully offline.  bash build.sh
set -e
cd "$(dirname "$0")"; K=$(pwd)
[ -d rust ] || { tar xf rust-*.tar.xz; ./rust-*-linux-gnu/install.sh --prefix="$K/rust" --disable-ldconfig --components=rustc,cargo,rust-std-x86_64-unknown-linux-gnu >/dev/null; }
[ -d tc ] || { mkdir tc; tar xf x86-64--glibc--stable-*.tar.xz -C tc --strip-components=1; tc/relocate-sdk.sh >/dev/null; }
[ -d source ] || { mkdir source; tar xzf source-offline.tar.gz -C source; }
gcc=$(ls "$K"/tc/bin/x86_64-*-linux-gnu-gcc | head -n 1); [ -x "$gcc" ] || gcc="$K/tc/bin/x86_64-linux-gcc"
export PATH="$K/rust/bin:$PATH" CARGO_HOME="$K/cargo-home" CC="$gcc" AR="${gcc%gcc}ar"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$gcc"
cd source && cargo build --release --offline
echo "DONE: $(pwd)/target/release/localpilot"
