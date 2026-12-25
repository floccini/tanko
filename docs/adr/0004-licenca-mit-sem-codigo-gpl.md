# Licença MIT, sem código GPL

O repositório será público a partir da v0.1, sob licença MIT. Por isso não copiamos nem portamos código do Calibre (GPL-3) nem dos arquivos do KCC com cabeçalho GPL-3 (`image.py`, `dualmetafix.py`), mesmo sendo as referências mais completas para este problema. Dependências novas precisam ter licença compatível.

## Exceção: UnRAR (2026-12-25)

Para abrir RAR e CBR usamos o código oficial do UnRAR, pelas bibliotecas `unrar` e `unrar_sys` (MIT ou Apache-2.0). O UnRAR não é GPL nem código aberto no sentido da OSI: pode ser usado e distribuído de graça dentro de qualquer programa que leia RAR, mas não pode servir para criar um compactador RAR. O código do Tankō continua MIT; essa parte do executável segue a licença em `licencas/unrar.txt`, que vai junto do instalador.

As opções em Rust puro foram descartadas: `rar-reader` (BSD) não lê os arquivos seguintes de um RAR4 sólido, e `rars` (Apache-2.0) e `rar-rs` (BSD) são recentes demais para receber arquivos de origem desconhecida.
