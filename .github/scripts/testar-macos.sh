#!/usr/bin/env bash
# Confere a imagem de disco: assinatura, arquitetura e se o app abre.
set -euo pipefail

volume=$(mktemp -d)
hdiutil attach -nobrowse -readonly -mountpoint "$volume" target/release/pacotes/*.dmg
trap 'hdiutil detach "$volume" -force' EXIT

app="$volume/Tankō.app"
codesign --verify --deep --strict "$app"
arquiteturas=$(lipo -archs "$app/Contents/MacOS/tanko")
[[ "$arquiteturas" == arm64 ]] || { echo "::error::Esperava só arm64, veio: $arquiteturas"; exit 1; }

"$app/Contents/MacOS/tanko" &
processo=$!
sleep 10
kill -0 "$processo" || { echo "::error::O app fechou sozinho"; exit 1; }
kill "$processo"

echo "App do macOS conferido."
