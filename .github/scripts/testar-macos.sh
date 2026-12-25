#!/usr/bin/env bash
# Confere a imagem de disco: assinatura, arquiteturas e se o app abre.
set -euo pipefail

volume=$(mktemp -d)
hdiutil attach -nobrowse -readonly -mountpoint "$volume" target/universal-apple-darwin/release/pacotes/*.dmg
trap 'hdiutil detach "$volume" -force' EXIT

app="$volume/Tankō.app"
codesign --verify --deep --strict "$app"
lipo "$app/Contents/MacOS/tanko" -verify_arch x86_64 arm64

"$app/Contents/MacOS/tanko" &
processo=$!
sleep 10
kill -0 "$processo" || { echo "::error::O app fechou sozinho"; exit 1; }
kill "$processo"

echo "App do macOS conferido."
