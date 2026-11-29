#!/usr/bin/env bash
set -euo pipefail

if [[ ! "$RELEASE_TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[A-Za-z][A-Za-z0-9]*)?$ ]]; then
  echo "Unsupported release tag: $RELEASE_TAG" >&2
  exit 1
fi

version="${RELEASE_TAG#v}"
pkgver="${version/-/}"
target_dir="/tmp/aur-assets"
mkdir -p "$target_dir"
binary_url="https://github.com/ChTPwner/SnITCH/releases/download/${RELEASE_TAG}/SnITCH-linux-x86_64"
for attempt in $(seq 1 30); do
  if curl --fail --location --silent --show-error \
    "$binary_url" \
    --output "$target_dir/SnITCH-linux-x86_64"; then
    break
  fi
  if [[ "$attempt" -eq 30 ]]; then
    echo "Release asset did not become available: $binary_url" >&2
    exit 1
  fi
  echo $binary_url
  echo "Waiting for release asset ($attempt/30)..."
  sleep 10
done
cp dist/arch/SnITCH.desktop "$target_dir/SnITCH.desktop"
cp images/icon.png "$target_dir/SnITCH.png"

python dist/arch/render-pkgbuild-metadata.py "$pkgver" "$RELEASE_TAG"
