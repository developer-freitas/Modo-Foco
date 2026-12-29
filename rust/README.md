# Modo Foco v2 em Rust (migração em andamento)

Python continua oficial publicado (v1.14.0.43). O Rust é a **v2.0.0**,
na pasta `rust/` do mesmo repositório, sem release até a paridade
ser provada rodando na Jolyne. Mesmos arquivos de dados do Python em
`%APPDATA%\ModoFoco` (perfis, prioridades, configurações, estado):
abrir o Rust não perde perfil nenhum, e voltar ao Python também não.

## Estrutura

- `crates/core` — núcleo portável: catálogo (116 conhecidos, 47
  protegidos), perfis, vínculos, exibição +N, validação,
  exportar/importar, dados/migração, WebView2 por dono, grupos,
  limitador (famílias, gatilho, histórico), válvula de escape,
  assistente, novidades e textos das explicações. Sem unsafe, sem
  API de sistema.
- `crates/win` — camada Windows (crate `windows` oficial): processos,
  janelas, Job Object, afinidade, disco, bandeja, atalho global,
  energia, barra de tarefas, Lixeira, WinHTTP para atualização.
- `crates/app` — interface Win32 nativa (7 abas, páginas com rolagem
  em janela mínima 520x560, cartão do assistente/atalho dentro da
  janela, ícone real embutido), ponte dona do estado e thread
  trabalhadora (vigilância, limitador, fundo, válvula, ofertas).

Decisões: Win32 nativo, zero regex, zero chrono, DEFAULT_PROFILES
como fonte (perfis.json antigo do repositório ignorado), nenhum
gancho de teste no binário de produção, teste de um clique externo
em `scripts/`. Atualização prefere o asset `.exe` direto (binário
único, sem descompactador embutido) e sempre pede permissão.

## Compilar e testar

```
cargo test --workspace
cargo check --workspace --target x86_64-pc-windows-gnu
```

Gerar o executável:

- No Windows: `powershell -ExecutionPolicy Bypass -File scripts\compilar-windows.ps1`
  (testa, compila release e deixa `ModoFoco.exe` na raiz).
- Por CI: workflow `Build Windows (Rust)`
  (`.github/workflows/build-windows.yml` na raiz do repositório;
  testes primeiro, executável como artefato `ModoFoco-exe`, sem
  release). O ícone é gerado do `modo_foco.ico.b64` da raiz do
  repositório, por isso o `.ico` não fica versionado aqui.

O front end fica em `crates/app/src/win_ui/` (GDI puro com duplo buffer,
`DrawTextW` para medir todo texto, caixas de texto nativas só para
digitar). O ícone é embutido pelo `build.rs` da crate `app`: ele gera o
`.ico` a partir do `modo_foco.ico.b64` e compila `resources/modo_foco.rc`
com o `rc.exe` do Windows SDK (MSVC) ou com o `windres` (GNU). Sem nenhum
dos dois o executável compila e roda, só sem o ícone na janela.

Fora do Windows, a conferência é `cargo check` nos alvos
`x86_64-pc-windows-gnu` e `x86_64-pc-windows-msvc`, sem warnings. Para
linkar um `.exe` no Linux é preciso um toolchain mingw (ex.: llvm-mingw)
e o alvo GNU instalado; rodar é só no Windows.

## Estado honesto

Ponte ligada inteira: ativar/desativar de verdade, vigilância,
limitador, válvula, afinidade/disco com restauração, perfis e
configurações nos arquivos do Python, importar/exportar, limpar,
desinstalar e atualização com permissão. Testes automatizados verdes
e compilação Windows limpa. O que falta é a prova no Windows real:
rodar na Jolyne com o teste externo de um clique (ativar/desativar
restaurando tudo, limitador, válvula ignorando 9 e desligando na
10ª, disco 2 → 1 → 2). Python continua oficial até lá.

Release automatica: push em rust/ publica e atualiza o site.
