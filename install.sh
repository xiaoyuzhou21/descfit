#!/bin/sh
# descfit installer for macOS/Linux. Short on purpose: read it before piping to sh.
# Downloads the latest GitHub Release asset, verifies SHA256 against
# SHA256SUMS.txt, installs to ~/.local/bin (no sudo, no telemetry).
# Overrides: DESCFIT_VERSION=vX.Y.Z  DESCFIT_INSTALL_DIR=/path
set -eu
NAME="descfit"
REPO="xiaoyuzhou21/descfit"
command -v curl >/dev/null 2>&1 || { echo "error: curl is required but not found" >&2; exit 1; }
command -v tar >/dev/null 2>&1 || { echo "error: tar is required but not found" >&2; exit 1; }
os=$(uname -s); arch=$(uname -m)
TAG="${DESCFIT_VERSION:-}"
if [ -z "$TAG" ]; then
  TAG=$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest" | sed 's|.*/tag/||') \
    || { echo "error: could not resolve latest release tag" >&2; exit 1; }
fi
[ -n "$TAG" ] || { echo "error: could not resolve latest release tag" >&2; exit 1; }
case "$os-$arch" in
  Darwin-arm64) asset="${NAME}-${TAG}-macos-arm64.tar.gz" ;;
  Darwin-x86_64) asset="${NAME}-${TAG}-macos-x86_64.tar.gz" ;;
  Linux-aarch64|Linux-arm64) asset="${NAME}-${TAG}-linux-arm64.tar.gz" ;;
  Linux-x86_64) asset="${NAME}-${TAG}-linux-x86_64.tar.gz" ;;
  *) echo "error: unsupported platform $os-$arch; see https://github.com/$REPO/releases" >&2; exit 1 ;;
esac
base="https://github.com/$REPO/releases/download/$TAG"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
echo "Downloading $asset ($TAG) ..."
curl -fSL "$base/$asset" -o "$tmp/$asset" \
  || { echo "error: failed to download $base/$asset" >&2; exit 1; }
curl -fSL "$base/SHA256SUMS.txt" -o "$tmp/SHA256SUMS.txt" \
  || { echo "error: failed to download $base/SHA256SUMS.txt" >&2; exit 1; }
expected=$(grep "  $asset\$" "$tmp/SHA256SUMS.txt" | awk '{print $1}' | head -n 1)
[ -n "$expected" ] || { echo "error: $asset not listed in SHA256SUMS.txt" >&2; exit 1; }
if command -v sha256sum >/dev/null 2>&1; then
  actual=$(sha256sum "$tmp/$asset" | awk '{print $1}')
elif command -v shasum >/dev/null 2>&1; then
  actual=$(shasum -a 256 "$tmp/$asset" | awk '{print $1}')
else
  echo "error: neither sha256sum nor shasum found; cannot verify download" >&2; exit 1
fi
[ "$actual" = "$expected" ] || { echo "error: SHA256 mismatch for $asset" >&2; exit 1; }
echo "SHA256 verified."
tar -xzf "$tmp/$asset" -C "$tmp" \
  || { echo "error: failed to unpack $asset" >&2; exit 1; }
bin=$(find "$tmp" -type f -name "$NAME" | head -n 1)
[ -n "$bin" ] || { echo "error: binary $NAME not found in $asset" >&2; exit 1; }
cp "$bin" "$tmp/$NAME.bin" && mv "$tmp/$NAME.bin" "$tmp/$NAME"
dir="${DESCFIT_INSTALL_DIR:-$HOME/.local/bin}"
mkdir -p "$dir"
install -m 755 "$tmp/$NAME" "$dir/$NAME" 2>/dev/null || { cp "$tmp/$NAME" "$dir/$NAME" && chmod 755 "$dir/$NAME"; }
echo "Installed: $dir/$NAME"
case ":$PATH:" in
  *":$dir:"*) ;;
  *) echo "Note: $dir is not on your PATH. Add: export PATH=\"$dir:\$PATH\"" ;;
esac
"$dir/$NAME" --version \
  || { echo "error: installed binary failed --version check" >&2; exit 1; }
