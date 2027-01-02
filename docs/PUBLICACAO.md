# Checklist de publicação do Modo Foco

Publicar é decisão do dono: nada sai sem o push dele na branch
principal. Este arquivo é o checklist para esse momento — o que
precisa entrar no commit, o que a esteira gera sozinha, o que nunca
entra e o que ainda depende de decisão. Ele não é a vitrine: quem
baixa o Modo Foco não precisa ler isto.

## Como a esteira dispara

Push na branch principal em qualquer um destes caminhos roda os
testes no Windows como porteiro, publica a release e atualiza site
e catálogo (`.github/workflows/release-rust.yml`):

- `rust/**`
- `docs/notas-*.md`
- `catalogo/**`
- `scripts/publicar_catalogo_site.py`, `scripts/atualizar_site.py`
- `modo_foco.ico.b64`
- `.github/workflows/release-rust.yml`

Correção só de nota, catálogo ou script de publicação redispara a
esteira: nota é reeditada e o histórico do site atualizado sem
recompilar; catálogo corrigido recompila e reenvia os anexos da
mesma versão com hash conferido. Texto nunca promete versão cujo
código não está na branch principal: nota e catálogo vão junto com
o código ou depois dele.

`docs/index.html`, `README.md` e `docs/catalogo/catalogo-lote.txt` /
`catalogo-manifesto.json` **não** são gatilho de propósito: é o
commit que o passo do site faz, e ele não pode criar laço.
Disparo manual fora da branch principal é recusado pela esteira.
A esteira Python antiga (`.github/workflows/release.yml`) está
desarmada, só como histórico: push em `modo_foco.pyw` não publica
mais nada.

## Arquivos novos que precisam entrar (17)

Na leva da v2.1, estes 17 arquivos ainda não estavam versionados.
Sem eles no commit, a publicação quebra no meio ou sai incompleta.
A esteira confere os pré-requisitos e falha alto antes de compilar,
mas conferir aqui evita a viagem perdida.

### Obrigatórios (15)

Código Rust novo:

- [ ] `rust/crates/app/src/ponte/catalogo.rs`
- [ ] `rust/crates/app/src/ponte/perfis_extras.rs`
- [ ] `rust/crates/core/src/atualizacao_catalogo.rs`
- [ ] `rust/crates/core/src/catalogo_jogos.rs`
- [ ] `rust/crates/core/src/identidade.rs`
- [ ] `rust/crates/core/src/limpeza.rs`
- [ ] `rust/crates/core/src/prateleiras.rs`
- [ ] `rust/crates/win/src/identificacao.rs`

Catálogo versionado (o trio inteiro, sempre junto):

- [ ] `catalogo/catalogo-jogos-v1.parte-1.txt` a `parte-4.txt` (o arquivo inteiro é montado das partes pela esteira e conferido por hash)
- [ ] `catalogo/catalogo-jogos-v1.manifesto.json`
- [ ] `catalogo/catalogo-jogos-v1.txt.sha256`

Nota, catálogo e scripts:

- [ ] `docs/notas-v2.1.0.0.md` (nota revisada em português, abrindo
      com o parágrafo-resumo que vai para o histórico do site e
      fechando com a licença e o Required Notice)
- [ ] `docs/catalogo/ORIGEM.md`
- [ ] `scripts/gerar_catalogo_jogos.py`
- [ ] `scripts/publicar_catalogo_site.py`

Este próprio checklist (`docs/PUBLICACAO.md`) também é arquivo
novo desta correção: entra no commit se o dono quiser o checklist
no repositório.

### Gerados dispensáveis (2)

- `docs/catalogo/catalogo-lote.txt`
- `docs/catalogo/catalogo-manifesto.json`

São gerados do trio versionado por `scripts/publicar_catalogo_site.py`
e o passo do site da esteira regera e commita os dois. Não precisam
entrar no commit do dono; se entrarem, a esteira confere o hash e
não duplica nada. Não vão para o `.gitignore` justamente porque a
esteira precisa conseguir commitá-los.

## Nunca entra no commit

- Relatórios internos de revisão/análise (`revisao-*.md`,
  `analise-*.md`, `*-interno*.md`, na raiz ou em subpasta) — o
  `.gitignore` já barra, mas conferir o `git status` antes do push
  continua valendo: documento interno não vai num `git add .`.
- Dados do usuário: `perfis.json`, `prioridades.json`,
  `configuracoes.json`, `estado.json`, `ultima-ativacao.json`,
  `catalogo-jogos.txt` (cache), registros `*.log`,
  `mostrar-janela.txt`, exportações de perfil.
- Gerados locais: `rust/target/`, `*.exe`, `*.zip`, `dist/`,
  ícone gerado (`modo_foco.ico`,
  `rust/crates/app/resources/modo_foco.ico`), `version_info.txt`,
  `__pycache__/`, `*.pyc`, `teste-geral-rust.txt`.

## Antes do push que publica

- [ ] Versão em `rust/Cargo.toml` é a da nota
      (`docs/notas-v<versão>.md` existe e é a revisada, nunca a
      mensagem crua do commit; nota nunca em inglês).
- [ ] Trio do catálogo conferido: manifesto, `.sha256`, bytes,
      jogos e cabeçalho batendo (a esteira e
      `scripts/publicar_catalogo_site.py` conferem e falham alto).
      Catálogo gerado de novo pede `--data` nova em
      `scripts/gerar_catalogo_jogos.py` e atualização de data,
      jogos, bytes e SHA-256 em README, site, nota e `ORIGEM.md`
      no mesmo commit.
- [ ] README e site ainda dizem a versão publicada anterior até a
      esteira atualizar: botão do site baixa o executável direto da
      versão mais nova publicada, e o zip leva só o executável
      (licença vai na nota e no rodapé do site, não no zip).
- [ ] Testes verdes: porteiro da esteira executa Rust e a suíte
      histórica do Python no Windows; workflow de testes roda
      `cargo test` e `cargo check` no alvo Windows.

## Decisões pendentes do dono

- [ ] **Catálogo de jogos.** Decisão do dono sobre o catálogo
      registrada fora do repositório; o público descreve o
      catálogo de forma neutra em `docs/catalogo/ORIGEM.md`, sem
      declarar fonte. Ninguém decide isso pelo dono, e nada sobre
      a decisão entra neste checklist.
- [ ] **Prints das abas.** Prints novos das nove abas sendo
      refeitos na máquina real, incluindo Perfis e Conexões;
      conferir os nove arquivos em `docs/prints/` antes do push.
      Print não se inventa.
