# Linux e macOS junto do Windows

A spec (#1) previa só Windows. Em 2026-12-24 passamos a publicar também Linux, que é a prioridade entre os dois novos, e macOS. O Windows continua sendo o sistema onde o app é usado e conferido à mão; nos outros dois a garantia é a do CI, que roda para eles na release e quando pedido (`build.yml`), não em cada PR.

| Sistema | Pacotes | Arquitetura |
|---|---|---|
| Windows | instalador NSIS | x86_64 |
| Linux | AppImage, deb e rpm, gerados no Ubuntu 22.04 | x86_64 |
| macOS | dmg | Apple Silicon (M1 ou mais novo) |

- O macOS é só Apple Silicon: Macs com Intel ficam de fora.
- O app do macOS leva só a assinatura local ("ad-hoc"), sem notarização: não há conta paga de desenvolvedor da Apple. Quem instala precisa liberar o app uma vez.
- No Linux o `productName` é `Tanko`, porque o nome de um pacote deb não aceita "ō". A janela e o menu continuam com "Tankō".
- O job do macOS roda em todo envio, como os do Windows e do Linux. Enquanto o repositório era privado, ele rodava só na main e nas releases, porque os minutos custavam caro; com o repositório público, os runners padrão não gastam cota.
- Para a atualização automática (#18): o atualizador do Tauri troca o AppImage no Linux e o `.app` no macOS. Os dois já são gerados; faltam as chaves e os arquivos do atualizador. Quem instala por deb ou rpm precisa de outra decisão lá.

## O que muda entre os sistemas

| | Windows | Linux | macOS |
|---|---|---|---|
| Pasta padrão dos Livros | `Documentos\Tankō` | pasta de documentos do XDG, ou `~/Documents`, mais `Tankō` | `~/Documents/Tankō` |
| Fila e configurações | `%APPDATA%\io.github.floccini.tanko` | `~/.local/share/io.github.floccini.tanko` | `~/Library/Application Support/io.github.floccini.tanko` |
| "Abrir pasta" | Explorer, com o arquivo selecionado | gerenciador de arquivos por D-Bus, ou o portal do desktop | Finder, com o arquivo selecionado |
| Instância única | plugin do Tauri | o mesmo, por D-Bus | o mesmo |

Arraste de arquivos usa o mesmo evento do Tauri nos três. No Linux, arraste, conversão, Fila salva e instância única foram conferidos em um servidor gráfico virtual (X11); o pedido de "Abrir pasta" foi conferido no D-Bus. Wayland e macOS não foram conferidos à mão. No macOS, sair por Cmd+Q provavelmente não passa pela confirmação de fechamento durante uma conversão; a Fila continua salva.
