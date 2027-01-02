# Modo Foco em Rust

Versão atual do aplicativo, publicada desde a v2.0.0.3. A versão
anterior, em Python (v1.14), continua no repositório como referência
histórica das regras. Os dados moram em `%APPDATA%\ModoFoco`
(perfis, prioridades, configurações, estado e cache do catálogo):
atualizar não perde perfil nenhum.

São 9 abas: Foco, Perfis, Conexões, Prioridade, Limitador de CPU,
Válvula de escape, Configurações, Novidades e Ajuda. Salvar é
automático. A lista separa Conhecidos de Desconhecidos:
desconhecido nasce desmarcado, só fecha o que a pessoa marcar e
confirmar na caixinha — reconhecer não autoriza fechar. Serviço em
segundo plano de launcher nunca fecha, mas pode ser limitado e
priorizado. Ao ativar, quem tem janela recebe o pedido de fechar,
tem cerca de 3 segundos para salvar e, se continuar aberto, é
encerrado mesmo com a janela de "Salvar?" aberta, com o histórico
explicando.

## Estrutura

- `crates/core` — núcleo portável: catálogo (126 conhecidos, 136
  protegidos que nunca fecham, 14 serviços de launcher que não
  fecham mas limitam/priorizam, 42 de aviso forte, 2 renascentes
  fora de oferta), perfis, vínculos, exibição, validação,
  exportar/importar, dados/migração, WebView2 por dono, grupos,
  limitador, válvula de escape, assistente, novidades, Ajuda e
  catálogo de jogos. Sem API de sistema.
- `crates/win` — camada Windows: processos, janelas, Job Object,
  afinidade, disco, bandeja, atalho global, energia, barra de
  tarefas, Lixeira, rede para atualização e catálogo.
- `crates/app` — interface Win32 nativa desenhada à mão, sem
  navegador embutido, ponte dona do estado e thread trabalhadora
  (vigilância, limitador, limpeza de fundo, válvula, ofertas).
  Os textos da tela ficam em `crates/app/src/textos.rs` e no
  núcleo; a Ajuda e as Novidades são do núcleo.

Decisões: Win32 nativo, atualização sempre com permissão e
conferida por SHA-256, catálogo de jogos fora do executável
(baixado do site do projeto só com permissão, uma única vez, sem
baixar durante o foco) e nenhum gancho de teste no binário de
produção.

## Compilar e testar

```
cargo test --workspace
cargo check --workspace --all-targets --target x86_64-pc-windows-msvc
```

O workflow de testes roda `cargo test --workspace` no Linux, a
suíte histórica do Python e o `cargo check` no alvo Windows em push
e pull request. O porteiro da release vai além: executa os testes
do Rust e a suíte do Python no Windows de verdade
(`windows-latest`), e a release só começa com ele verde. A
toolchain do CI é fixada em versão (1.85.0) nos workflows.

Gerar o executável:

- No Windows: `powershell -ExecutionPolicy Bypass -File scripts\compilar-windows.ps1`
  (testa, compila e deixa `ModoFoco.exe` de teste na raiz de
  `rust/`, dizendo-se `<versão do Cargo>.0-teste`, ex.:
  2.1.0.0-teste — nunca a versão da release, para não se confundir
  com o publicado nem a atualização oferecer ele a si mesmo).
- Por CI: push na branch principal em `rust/`, nota de release,
  catálogo, script de publicação ou no workflow de release roda os
  testes no Windows como porteiro, publica a release e atualiza o
  site e o catálogo (`.github/workflows/release-rust.yml`). O
  commit do site não redispara a esteira e disparo manual fora da
  branch principal é recusado. A nota de release é revisada e
  versionada em `docs/notas-v<versão>.md`, abrindo com o
  parágrafo-resumo que vai para o histórico do site; sem nota, sem
  release. Se o passo do site falhar depois da release criada,
  reexecutar a esteira completa site e catálogo sem duplicar a
  release, com hash dos anexos conferido e nota reeditada mesmo
  quando a release já está completa. O workflow
  `Build Windows (Rust)` só compila o executável de teste
  (`.0-teste`) e guarda como artefato, sem publicar. Publicar é
  decisão do dono: nada sai sem o push dele; checklist em
  `docs/PUBLICACAO.md`.

O ícone é gerado do `modo_foco.ico.b64` da raiz do repositório pelo
`build.rs` da crate `app`, que compila o recurso com VERSIONINFO
(versão de `MODO_FOCO_VERSAO`) e o ícone usando o `rc.exe` do
Windows SDK (MSVC) ou o `windres` (GNU). Por isso o `.ico` gerado
não fica versionado aqui. O `build.rs` sozinho segue sem recurso se
não achar compilador de recurso, mas a esteira de release, o Build
Windows e o `compilar-windows.ps1` conferem VERSIONINFO e ícone
embutidos depois de compilar e falham alto se faltarem: executável
publicado ou de teste sem metadado certo não passa calado.

Fora do Windows, `cargo test --workspace` roda o núcleo e o que não
depende da janela; a conferência do código Windows é o
`cargo check` no alvo `x86_64-pc-windows-msvc` acima. Rodar o
aplicativo é só no Windows 10/11.
