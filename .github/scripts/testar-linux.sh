#!/usr/bin/env bash
# Instala o .deb e abre o app instalado e o AppImage. Só para o CI: mexe no
# sistema de quem roda.
set -euo pipefail

pacotes=target/release/pacotes

# O app tem de continuar aberto depois de alguns segundos.
abrir() {
  local codigo=0
  xvfb-run -a timeout 15 "$@" || codigo=$?
  [[ $codigo == 124 ]] || { echo "::error::$1 fechou sozinho (código $codigo)"; exit 1; }
}

sudo apt-get install -y "./$(echo "$pacotes"/*.deb)"
abrir /usr/bin/tanko

appimage=$(echo "$pacotes"/*.AppImage)
chmod +x "$appimage"
# O runner não tem FUSE.
APPIMAGE_EXTRACT_AND_RUN=1 abrir "$appimage"

echo "Pacotes de Linux conferidos."
