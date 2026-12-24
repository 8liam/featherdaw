#!/usr/bin/env bash
set -euo pipefail

# Puts cargo-nextest on PATH for the CI test job. The release archive is pinned
# by version and checksum. To upgrade, copy the new SHA-256 digests from
# https://github.com/nextest-rs/nextest/releases.
version=0.9.154

case "$RUNNER_OS" in
Linux)
    target=x86_64-unknown-linux-gnu
    sha256=4168dffaa1d41dd9490c7027e4f59fe654d0a139cebcc96bf418d42c7c4b0e31
    ;;
macOS)
    target=universal-apple-darwin
    sha256=0418664e66de28e13d9e2cf8c3e0db947b2f59c6d5133c593538aef4e23f4ca8
    ;;
Windows)
    target=x86_64-pc-windows-msvc
    sha256=f87b8ed439cdcee1a9d623a9535babf964ab02854904c8a25380d8bded267b40
    ;;
*)
    echo "No cargo-nextest build is pinned for $RUNNER_OS" >&2
    exit 1
    ;;
esac

cd "$RUNNER_TEMP"
curl --fail --silent --show-error --location --retry 3 --output nextest.tar.gz \
    "https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-$version/cargo-nextest-$version-$target.tar.gz"
echo "$sha256  nextest.tar.gz" >nextest.sha256
# The macOS sha256sum only knows the short option.
sha256sum -c nextest.sha256
mkdir -p nextest
tar -xzf nextest.tar.gz -C nextest
echo "$RUNNER_TEMP/nextest" >>"$GITHUB_PATH"
