#!/usr/bin/env bash
# Gera os pacotes de Linux ou macOS e os junta, com nomes sem acento, na pasta
# "pacotes". VERSAO vazia usa a do projeto. Os argumentos vão para o tauri build.
set -euo pipefail

versao="${VERSAO:-$(cargo metadata --no-deps --format-version 1 |
  node -p 'JSON.parse(require("fs").readFileSync(0)).packages.find(p => p.name === "tanko").version')}"

saida=target/release
if [[ "$*" == *universal-apple-darwin* ]]; then saida=target/universal-apple-darwin/release; fi
# O cache do CI pode trazer pacotes de uma versão anterior.
rm -rf "$saida/bundle" "$saida/pacotes"

npx tauri build "$@" \
  --config "{\"version\":\"$versao\",\"bundle\":{\"createUpdaterArtifacts\":${ASSINAR:-false}}}"

mkdir -p "$saida/pacotes"
shopt -s nullglob
if [[ "$(uname)" == Darwin ]]; then
  cp "$saida"/bundle/dmg/*.dmg "$saida/pacotes/Tanko_${versao}_universal.dmg"
  # O que o atualizador baixa no macOS é o app compactado, não o .dmg.
  for arquivo in "$saida"/bundle/macos/*.app.tar.gz; do
    cp "$arquivo" "$saida/pacotes/Tanko_${versao}_universal.app.tar.gz"
    cp "$arquivo.sig" "$saida/pacotes/Tanko_${versao}_universal.app.tar.gz.sig"
  done
else
  cp "$saida"/bundle/appimage/*.AppImage "$saida/pacotes/Tanko_${versao}_amd64.AppImage"
  cp "$saida"/bundle/deb/*.deb "$saida/pacotes/Tanko_${versao}_amd64.deb"
  cp "$saida"/bundle/rpm/*.rpm "$saida/pacotes/Tanko_${versao}_x86_64.rpm"
  for arquivo in "$saida"/bundle/appimage/*.AppImage.sig; do
    cp "$arquivo" "$saida/pacotes/Tanko_${versao}_amd64.AppImage.sig"
  done
fi
