#!/usr/bin/env bash
# Builds the release files. Used by .github/workflows/build-release.yml and
# works the same on any x86_64 Ubuntu 24.04.
#   tools/release_build.sh setup   install the pinned toolchain
#   tools/release_build.sh build   build and pack into dist/
set -euo pipefail
cd "$(dirname "$0")/.."

RUST_ESP=1.93.0.0
ESPUP=v0.16.0
ESPFLASH=v4.3.0
LDPROXY=0.3.4
BIN="$HOME/.cargo/bin"
export PATH="$BIN:$PATH"

fetch() { # url
    local t; t=$(mktemp -d)
    curl -fsSL --retry 5 -o "$t/a.zip" "$1"
    unzip -qo "$t/a.zip" -d "$BIN"
}

case "${1:-}" in
setup)
    mkdir -p "$BIN"
    H=x86_64-unknown-linux-gnu
    fetch "https://github.com/esp-rs/espup/releases/download/$ESPUP/espup-$H.zip"
    fetch "https://github.com/esp-rs/espflash/releases/download/$ESPFLASH/espflash-$H.zip"
    chmod +x "$BIN/espup" "$BIN/espflash"
    cargo +stable install ldproxy --version "$LDPROXY" --locked
    espup install --targets esp32s3 --toolchain-version "$RUST_ESP" --export-file "$HOME/export-esp.sh"
    ;;
build)
    . "$HOME/export-esp.sh"
    # ESP-IDF wants an absolute path to the partition table
    sed -i "s|FILENAME=.*|FILENAME=\"$PWD/partitions.csv\"|" sdkconfig.defaults
    cargo build --release --locked
    V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
    ELF=target/xtensa-esp32s3-espidf/release/igigi
    rm -rf dist; mkdir dist
    pack() { espflash save-image --skip-update-check --chip esp32s3 --flash-size 16mb \
        --partition-table partitions.csv "$@"; }
    # Everything from 0x0. Blanks the settings area, so first install only.
    pack --merge --skip-padding "$ELF" "dist/igigi-v$V-heltec-v4-install.bin"
    # The app alone, for 0x10000. Leaves identity and settings in place.
    pack "$ELF" "dist/igigi-v$V-heltec-v4-update.bin"
    cp LICENSE THIRD-PARTY-NOTICES.md dist/
    (cd dist && sha256sum ./*.bin | sed 's|\./||' > SHA256SUMS.txt)
    python3 - "$V" <<'P'
import sys
d = "dist/igigi-v%s-heltec-v4-" % sys.argv[1]
full, app = open(d + "install.bin", "rb").read(), open(d + "update.bin", "rb").read()
assert full[0] == 0xE9 and app[0] == 0xE9, "not an ESP image"
assert full[0x8000:0x8002] == b"\xaa\x50", "no partition table"
assert full[0x10000:0x10000 + len(app)] == app, "app is not at 0x10000"
assert ("Igigi v" + sys.argv[1]).encode() in app, "version string mismatch"
print("images OK,", len(app), "bytes")
P
    cat dist/SHA256SUMS.txt
    ;;
*)  sed -n '2,6p' "$0"; exit 2 ;;
esac
