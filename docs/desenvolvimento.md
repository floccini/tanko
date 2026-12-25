# CI e releases

## CI e instaladores

Cada PR, e cada merge na main, confere no Windows que o app compila e que o lint e os testes passam (`.github/workflows/ci.yml`). Os instaladores não são gerados aí.

Para testar um instalador antes de lançar: **Actions > Gerar o app > Run workflow**, escolha o branch e o sistema (`windows`, `linux`, `macos` ou `todos`) e baixe o arquivo na página da execução. Pela linha de comando:

```sh
gh workflow run build.yml --ref main -f sistema=windows
```

O código que só existe no Linux ou no macOS só é compilado aí e na release: antes de lançar, vale rodar com `todos`.

## Lançar uma versão

```sh
git tag v0.1.0 origin/main
git push origin v0.1.0
```

O GitHub Actions roda os testes, gera os instaladores de Windows, Linux e macOS e publica a release. Se algo falhar, nada é publicado. A versão do app vem da tag, sem precisar editar arquivo.

As atualizações são assinadas com os segredos `TAURI_SIGNING_PRIVATE_KEY` e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, e a chave pública fica em `src-tauri/tauri.conf.json`. Sem a chave privada não dá mais para atualizar os apps já instalados: guarde uma cópia fora do GitHub.

