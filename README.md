# Modo Foco

**O máximo possível. O mínimo necessário.**

Feito por **Josué Gabriel Freitas da Silva**, desenvolvedor backend de Manaus. Construo a parte do sistema que não pode quebrar: API, banco de dados, transação e dado em tempo real.

Contato: [freitascontactdev@gmail.com](mailto:freitascontactdev@gmail.com) · [GitHub](https://github.com/developer-freitas) · [LinkedIn](https://linkedin.com/in/dev-freitas) · [Portfólio](https://portfolio-freitasdev.vercel.app)

Aplicativo para Windows que fecha os aplicativos de fundo enquanto você joga ou estuda, para RAM e processador sobrarem para o que importa. O diferencial é a regra de segurança: ele só fecha aplicativo **conhecido de uma lista fechada** ou **desconhecido que você marcar para fechar** (desconhecido nasce desmarcado e a confirmação pede uma caixinha a mais: reconhecer não autoriza fechar). Serviço do Windows, driver, licença, antivírus, anticheat e acessibilidade nunca são fechados nem aparecem. Banco, sincronização, VPN, senha, Docker, OBS e automação fecham só com aviso forte na confirmação. Na dúvida, ele não toca.

São **9 abas**: Foco, Perfis, Conexões, Prioridade, Limitador de CPU, Válvula de escape, Configurações, Novidades e Ajuda. **Salvar é automático**: marcação, prioridade, configuração, vínculo e conexão salvam sozinhos na hora, no mesmo perfil, sem botão de salvar; se não der para gravar, ele avisa.

Sem conta, sem telemetria, sem anúncio. Seus perfis ficam no seu computador.

**[Baixar o Modo Foco](https://developer-freitas.github.io/Modo-Foco/)** · [Baixar o executável direto](https://github.com/developer-freitas/Modo-Foco/releases/latest/download/ModoFoco.exe) · Versão atual para baixar: **v2.0.0.3** · Próxima versão, **v2.1.0.0**, em preparação — ainda não saiu.

<img src="docs/prints/foco.jpg" alt="Aba Foco do Modo Foco: escolha do perfil, lista do que pode rodar e botão de ativar o foco" width="520">

## Como ele é por dentro

As nove abas. A aba Foco é o print acima; as outras oito vêm a seguir.

### Perfis

<img src="docs/prints/perfis.jpg" alt="Aba Perfis do Modo Foco: perfis de foco, prioridade, CPU e configuração reunidos num lugar só, com exportar, importar e backup" width="520">

### Conexões

<img src="docs/prints/conexoes.jpg" alt="Aba Conexões do Modo Foco: o que ativa junto com cada perfil de foco, ligando e desligando com salvamento automático" width="520">

### Prioridade

<img src="docs/prints/prioridade.jpg" alt="Aba Prioridade do Modo Foco: aplicativos conhecidos e desconhecidos com o nível de prioridade de cada um" width="520">

### Limitador de CPU

<img src="docs/prints/limitador.jpg" alt="Aba Limitador de CPU do Modo Foco: limite de processador, núcleos e disco para os aplicativos de fundo durante o foco" width="520">

### Válvula de escape

<img src="docs/prints/valvula.jpg" alt="Aba Válvula de escape do Modo Foco: proteção que ignora o que ia dar errado e avisa depois, sem roubar a tela" width="520">

### Configurações

<img src="docs/prints/configuracoes.jpg" alt="Aba Configurações do Modo Foco: opções do aplicativo, atualização, limpar perfis e desinstalar" width="520">

### Novidades

<img src="docs/prints/novidades.jpg" alt="Aba Novidades do Modo Foco: o que mudou nas últimas versões, dentro do próprio aplicativo" width="520">

### Ajuda

<img src="docs/prints/ajuda.jpg" alt="Aba Ajuda do Modo Foco: explicação de cada aba e de cada opção, dentro do próprio aplicativo" width="520">

## Como funciona

1. Escolha um perfil (já vêm Battlefield solo, Battlefield + WhatsApp e Estudo) ou crie o seu, marcando o que **pode** rodar.
2. Clique no botão azul **ATIVAR FOCO**. Antes de fechar qualquer coisa, ele mostra a lista do que vai fechar e quanta memória isso libera. Nada fecha sem você confirmar.
3. Para voltar ao normal, clique no mesmo botão, agora vermelho: **DESATIVAR FOCO**. Ele restaura o plano de energia, a barra de tarefas e as prioridades, conferido um por um, e reabre o que tinha fechado se a opção de reabrir estiver ligada.

**Como ele nasce na instalação nova:** agressivo, do jeito que o autor usa — limitador de CPU ligado em **1%** esperando 1 segundo, fechar de novo quem voltar usando mais de **1 MB**, fundo em **1 núcleo**, prioridade de disco **ligada**, válvula ligada com limite de **10%** para o próprio Modo Foco, reabrir ao desativar **desligado**, oferecer foco ao abrir jogo **desligado** e minimizar para os ícones ocultos **desligado**. Quem já usava não recebe esse padrão por cima: o que você salvou vence sempre, e o que faltava numa configuração antiga entra desligado, como era. Padrão novo é só para instalação nova.

Na primeira abertura, um assistente dentro da própria janela explica cada coisa, aba por aba e item a item. Dá para pular uma aba inteira ou o assistente todo, e reapresentar depois em Configurações. Quem atualiza de uma versão anterior vê só o que chegou de novo.

## O que ele faz

### Foco

- **Perfis salvos** com o que pode rodar. Nome de perfil pode ser tão longo quanto você quiser; na tela ele corta no que cabe e mostra quantas palavras ficaram fora, no estilo `Discord + Battlefield +50`.
- **Lista em tempo real, Conhecidos e Desconhecidos**: em Conhecidos, marque o que pode rodar; em Desconhecidos, marque só o que quer fechar. Desconhecido nasce desmarcado, mesmo quando o catálogo de jogos, a pasta ou a janela ajudam a reconhecer o que ele é. Memória somada, editora, janela aberta ou segundo plano, pesquisa por nome, executável, caminho e editora, e ordenação. Atualiza sozinha, preservando suas marcações; o rodapé soma exatamente as linhas exibidas.
- **Ajudantes vão junto**: marcar um aplicativo marca os ajudantes dele, e a caixinha do ajudante fica travada enquanto o principal estiver marcado. A **setinha** ao lado mostra quem vai junto, sem ocupar espaço quando fechada.
- **Páginas dentro de aplicativos (WebView2)**: alguns programas mostram página da internet por dentro usando uma parte do Edge. Ela aparece com o nome do aplicativo principal, por exemplo "WebView2 do Muse", e só fecha junto com ele ou órfã na limpeza de fundo, nunca sozinha com o dono aberto dentro do perfil. A parte usada pelo próprio Windows não aparece nem fecha.
- **Limpeza de fundo**: fora do perfil fecham Widgets, feed de notícias, Game Assist, Ferramenta de Captura, coautoria, Cross Device e WebView2 órfão ou de dono fora do perfil. Dentro do perfil, ficam. A Pesquisa do Windows não é oferecida porque renasce em segundos.
- **Catálogo de jogos**: 151.482 jogos e 137.625 executáveis únicos fora do executável, para ajudar a reconhecer jogo em Desconhecidos. Sem catálogo, o jogo ainda pode aparecer em Desconhecidos por outros sinais, como a pasta e a janela — desmarcado do mesmo jeito. Baixa do site do projeto só com a sua permissão, uma única vez, com cache em `%APPDATA%\ModoFoco`, conferência SHA-256 e sem baixar durante o foco.
- **Pede para salvar, depois encerra**: quem tem janela recebe o pedido de fechar e tem cerca de 3 segundos para salvar. Quem continuar aberto depois disso é encerrado mesmo com a janela de "Salvar?" aberta, e o histórico explica quem foi encerrado assim. Salve antes de ativar o foco.
- **Vigilância durante o foco**: aplicativo conhecido fora do perfil que voltar usando mais que o limite escolhido fecha de novo. Na instalação nova o limite nasce em 1 MB; quem já tinha valor salvo mantém o seu.
- **Prioridade alta** para o que pode rodar, **plano de energia em desempenho máximo** e **barra de tarefas quieta** durante o foco, tudo restaurado ao desativar. O Explorer nunca é tocado nem aberto.
- **Foco ativa mesmo sem nada para fechar**: se já estiver tudo limpo, liga do mesmo jeito.
- **Aplicativo vinculado ao perfil**: vincule um aplicativo a um perfil; quando ele abrir com o Modo Foco aberto, ele oferece o perfil vinculado — perguntando toda vez, porque você pode querer um perfil diferente. Na oferta dá para escolher também o perfil de prioridade, e o perfil marcado puxa junto a prioridade ligada a ele. Nada ativa sem você aceitar.
- **Desativar sozinho** quando o aplicativo vinculado ao perfil em uso fechar, se a opção estiver ligada.
- **Atalho global Ctrl+Alt+F** liga e desliga o foco de qualquer lugar, sem abrir a janela na cara do jogo.
- **Medidor de RAM** no topo e registro da memória livre antes e depois, medida de verdade.

### Perfis e Conexões

- **Aba Perfis**: todos os perfis num lugar só — foco (em pastas), prioridade, CPU e configuração do app — com exportar os selecionados, backup de tudo, importar com prévia, agrupar, duplicar com (1), (2) e Detalhes no botão direito. É aqui que fica o "Quando abrir um aplicativo".
- **Aba Conexões**: o que ativa junto com cada perfil de foco (prioridade, CPU e configuração), ligando e desligando com salvamento automático. Excluir perfil não deixa ligação morta.

### Prioridade

- Os **mesmos aplicativos da aba Foco**, Conhecidos e Desconhecidos, mais os serviços em segundo plano de launcher (que não fecham, mas podem ser limitados e receber nível), na mesma ordem padrão, com a mesma pesquisa e ordenação, e o nível de cada um (Tempo real, Alta, Acima do normal, Normal, Abaixo do normal e Baixa). Desconhecido nasce desmarcado.
- **Perfis de prioridade nomeados**, vinculados aos perfis de foco: ao ativar o foco, os níveis vinculados valem juntos e são reaplicados durante o foco. Sem foco, nada é reaplicado.

### Limitador de CPU, núcleos e disco

Só durante o foco. Na instalação nova nasce **ligado**: limitador em 1%, fundo em 1 núcleo e disco ligado (quem já tinha configuração salva mantém a sua). Quem está no perfil nunca é afetado; aviso forte, serviço comum e parte do Windows também não tomam teto. Serviço em segundo plano de launcher é a exceção: não fecha, mas pode tomar teto, e na dúvida o Modo Foco não mexe e escreve o motivo na lista.

- **Limite por aplicativo**: aplicativo fora do perfil que passar do limite pelo tempo escolhido fica segurado nele. O limite soma o aplicativo com os ajudantes dele; cópias do mesmo programa desconhecido têm limite próprio, nunca dividem um só.
- **Limite em núcleos ou porcentagem**: meio, um ou dois núcleos (núcleo é uma parte do processador), ou porcentagem personalizada de todo o processador, de 0,1% a 100%, com o equivalente na sua máquina ao lado. Para a média ficar no limite escolhido, o Windows recebe um valor um pouco menor: numa medição bem curta o uso pode passar um pouco, mas a média fica no limite.
- **Esperar antes de limitar**, incluindo **zero**: só limita quem ficar acima do limite por esse tempo seguido, e libera quando o uso acalmar.
- **Núcleos do fundo**: manda o aplicativo de fundo morar só em poucos núcleos durante o foco, deixando os outros livres para o que está no perfil. Você escolhe quantos, pelas opções da sua máquina.
- **Prioridade de disco do fundo**: o fundo passa atrás na fila do disco durante o foco.
- Tudo é restaurado ao desativar. **Sem notificação durante o foco**: o limitador trabalha em silêncio, igual ao não perturbe.

### Compartilhar perfil

- **Exportar** na aba Perfis: marque perfis de foco, prioridade, CPU e configuração e exporte os selecionados num arquivo só, ou faça **backup de tudo** (perfis, configurações, vínculos, seleções e última ativação).
- **Importar** mostra prévia e valida tudo antes de tocar nos seus perfis: em perfil de foco só entra aplicativo conhecido; aplicativo reconhecido em Desconhecidos entra em perfil de prioridade, com nível que existe. Arquivo quebrado ou fora do padrão é recusado inteiro, com o motivo, sem importar metade. Nome repetido entra como (1), sem sobrescrever.

### Novidades

Aba dentro do aplicativo com o que mudou nas últimas três versões (v2.1, v2.0 e v1.14), curto e sem consultar a internet. Cada versão e cada assunto têm uma setinha: fechado, só o nome aparece. O histórico completo das versões antigas fica no [site do projeto](https://developer-freitas.github.io/Modo-Foco/).

## O que ele nunca faz

- Nunca fecha serviço, driver, licença, antivírus, áudio, vídeo, anticheat ou processo do Windows. Serviço de launcher pode ser limitado e priorizado, mas nunca fechado.
- Nunca fecha desconhecido que você não marcou para fechar. Jogo novo roda livre até você marcar ele em Desconhecidos e confirmar a caixinha.
- Nunca atualiza calado: atualização sempre pede permissão.
- Nunca apaga perfil sem confirmação. Limpar e desinstalar explicam o que sai, pedem confirmação e mandam para a Lixeira, recuperável.
- Nunca notifica no meio do foco. Modo foco é para não ser atrapalhado, nem por aviso na tela.
- Não coleta, não envia e não vende dado nenhum. As únicas conexões são conferir/baixar versão nova no GitHub com a sua permissão e baixar o catálogo de jogos do site do projeto com a sua permissão, sem mandar informação sua.

## Segurança e válvula de escape

A regra central nasceu de uma auditoria real: a primeira versão fechava quase tudo que não fosse protegido, e a lista incluía serviço de hardware, licença de software de engenharia e driver de automação industrial. Fechar aquilo poderia bagunçar ventoinha, modo de desempenho e licenças. A regra foi invertida: em vez de "fecha tudo que não for protegido", virou **"só fecha o que está na lista conhecida, ou o desconhecido que você marcou e confirmou"** — hoje são 126 aplicativos conhecidos, 136 protegidos que nunca fecham nem são limitados/priorizados, 14 serviços de launcher que nunca fecham mas podem ser limitados e priorizados, 42 de aviso forte e 2 renascentes fora de oferta, pelo nome exato do processo e com identidade conferida (caminho, sessão e não-serviço) antes de fechar.

Por cima disso existe a **válvula de escape**, aba própria ligada por padrão. Se algo der problema — erro interno repetido, aplicativo que abre de novo sem parar, o Windows recusando o limite em massa, tentativa de fechar fora da lista — ela **ignora o que ia dar errado, continua rodando sem roubar sua tela e deixa o aviso esperando** para você ver depois, dizendo o que tentou acontecer e não conseguiu. Só na **décima vez do mesmo problema** ela desliga a parte com problema e avisa, porque continuar ignorando viraria esconder defeito.

A exceção é o peso do próprio Modo Foco: depois de ligar o foco, ele espera 1 minuto e verifica o próprio uso de processador por 30 segundos, a cada segundo. Passando do limite em 10 das 30 verificações, desliga o foco na hora e avisa. O limite nasce em 10% e dá para mudar de 1% a 50% na aba da válvula.

O risco que sobra é fechar aplicativo com trabalho não salvo. Por isso há confirmação prévia com a lista: ao ativar, ele pede para fechar, espera cerca de 3 segundos e encerra quem continuar aberto, mesmo com "Salvar?" na tela, explicando no histórico. Salve antes de ativar.

## Instalação

Baixe e abra o `ModoFoco.exe`: é **um arquivo só, sem extrair nada** e sem instalar nada. Quem prefere o pacote encontra o `.zip` da mesma versão como opção secundária na página de download e na release.

- Na pasta visível fica só o executável, um programa nativo leve de verdade: janela própria, sem navegador embutido pesando na memória. Perfis, prioridades e configurações moram na pasta de dados do usuário do Windows, `%APPDATA%\ModoFoco`. Mover só o executável para outro computador funciona; os perfis ficam onde estavam.
- Se o Windows mostrar "aplicativo não reconhecido", clique em **Mais informações → Executar assim mesmo**. É o aviso padrão para programa sem assinatura paga.
- **Minimizar fica na barra de tarefas; fechar vai para os ícones ocultos** e o Modo Foco continua rodando. Duplo clique no ícone abre de volta; botão direito tem Abrir, Configurações, Ativar/Desativar foco e Fechar, que é sair de verdade. Quem preferir o outro jeito muda em Configurações.
- Se não houver atalho na Área de Trabalho nem fixado na barra, ele pergunta ao abrir, com Sim, Não e Não perguntar novamente. Atalho existente é corrigido para o executável atual.
- Windows 10/11. Não roda em macOS, Linux ou Android; levar para outros sistemas é plano futuro, não está pronto.

## Atualização, limpar e desinstalar

- **Atualização com permissão**: ao abrir, pergunta se quer atualizar quando sai versão nova; com o aplicativo aberto, pergunta no intervalo que você escolher, com opção de silenciar aquela versão. Ao aceitar, baixa, troca o executável e reabre, preservando perfis e configurações — eles moram fora das peças, então atualizar nunca apaga perfil nenhum.
- **Limpar perfis e configurações** (botão vermelho em Configurações): apaga só perfis e configurações e deixa o aplicativo como novo, continuando instalado.
- **Desinstalar o Modo Foco** (botão vermelho em Configurações): tira de vez peças internas, atalhos, perfis, configurações e o executável visível.
- Os dois pedem confirmação e mandam tudo para a Lixeira. Apagar só o executável pela pasta não apaga perfil nenhum; para sair de vez, use o Desinstalar.

## Perguntas frequentes

**Ele fecha o Discord no meio da chamada?**
Só se o Discord estiver fora do perfil que você ativou — e ele mostra a lista antes, para você confirmar. Se o Discord faz parte da partida, marque ele no perfil e ele fica.

**E se tiver trabalho não salvo?**
Salve antes de ativar. Ao fechar, o Modo Foco pede para salvar, espera cerca de 3 segundos e encerra quem continuar aberto, mesmo com a janela de "Salvar?" aberta. O histórico explica quem foi encerrado assim.

**Meu jogo não está na lista. Ele fecha?**
Não sozinho. Ele pode aparecer desmarcado em Desconhecidos — pelo catálogo de jogos, pela pasta, pela janela ou sem reconhecimento nenhum — e só fecha se você marcar e confirmar a caixinha. Sem catálogo, ele ainda pode aparecer pelos outros sinais. Você também pode vincular ele a um perfil para o Modo Foco oferecer o perfil certo quando ele abrir.

**Atualizar apaga meus perfis?**
Não. Perfis e configurações moram em `%APPDATA%\ModoFoco`, fora da pasta do aplicativo.

**Preciso deixar o limitador de CPU ligado?**
Não. Na instalação nova ele nasce ligado em 1%, com fundo em 1 núcleo e disco ligado, mas desligar salva sozinho e o seu salvo vence o padrão para sempre. Quem já usava mantém o que tinha salvo.

**Por que o Windows diz que o aplicativo não é reconhecido?**
Porque ele não tem assinatura paga. Clique em **Mais informações → Executar assim mesmo**. O código é aberto e fica neste repositório para quem quiser ler antes.

**Como saio de verdade?**
Botão direito no ícone nos ícones ocultos → **Fechar**. Fechar a janela no X só esconde; minimizar fica na barra de tarefas.

**Os Widgets do Windows continuam comendo memória. Por quê?**
Fora do perfil, Widgets e feed fecham na limpeza de fundo durante o foco. A Pesquisa do Windows não fecha porque renasce em segundos; a parte do Edge do próprio Windows não é tocada.

## Desenvolvimento

A versão atual é escrita em **Rust**, com janela nativa do Windows feita à mão, sem navegador embutido: leve na memória e rápida para abrir. O código fica em `rust/`, dividido em três partes: regras puras testáveis sem Windows, chamadas do sistema e a janela.

```text
cd rust
cargo test --workspace
cargo build --release -p modo-foco-app
```

A suíte automatizada do Rust roda junto da histórica do Python em `tests/`. O catálogo gerado em 2027-01-01 tem **6.752.341 bytes**, 151.482 jogos e SHA-256 `e4c9bb06e12ef34802f7dea40471bfc5070502e5a0faf3a0ae09bc2ba0aa80d9`. Os números da tabela abaixo são da v2.0.0.3, medidos em 2026-12-29; versão nova só ganha número novo com medição nova. Teste vermelho, release nem começa: o porteiro da release executa os testes do Rust e a suíte histórica do Python no Windows de verdade (`windows-latest`), e o workflow de testes roda `cargo test` no Linux mais `cargo check` no alvo Windows em push e pull request. Subiu na branch principal código Rust, nota de release, catálogo, script de publicação ou o workflow de release, a esteira compila no Windows, publica a release com o executável e o zip da mesma versão (o zip leva só o executável; a licença vai na nota da release e no rodapé do site) e atualiza o site e o catálogo sozinha. O commit que ela faz no site (`docs/index.html`, lote do catálogo e este README) não redispara a esteira, e disparo manual fora da branch principal é recusado. Se o passo do site falhar depois da release criada, reexecutar a esteira completa site e catálogo sem duplicar a release: anexo só conta como completo com hash conferido, e correção só de nota reedita a nota e o histórico do site sem recompilar. Publicar continua sendo decisão do autor: nada sai sem o push dele. O passo a passo e os arquivos que precisam entrar no commit estão em `docs/PUBLICACAO.md`.

A versão anterior, em Python, continua no repositório como referência histórica das regras: `modo_foco.pyw` e `lancador.py`, com a esteira dela desarmada (`.github/workflows/release.yml` é só registro histórico, sem gatilho de push e com os jobs desligados: push no Python não publica mais nada, para o download mais novo nunca voltar a ser a v1.14). Quem estava nela recebe a oferta de atualizar para a versão Rust ao abrir, com os perfis preservados.

Estrutura principal:

- `rust/` — o aplicativo atual, em Rust.
- `modo_foco.pyw` e `lancador.py` — a versão Python anterior, referência das regras.
- `tests/` — testes automatizados e, em `tests/manuais/`, as provas manuais de um clique.
- `docs/index.html` — página de download com seletor de versão e histórico.
- `docs/notas-v<versão>.md` — nota de release revisada, em português, obrigatória para publicar.
- `catalogo/` — catálogo de jogos versionado, com manifesto e SHA-256; `docs/catalogo/` é a cópia que o site entrega.
- `scripts/atualizar_site.py` — atualiza a página a cada release, com o botão sempre baixando o executável da versão selecionada.
- `scripts/publicar_catalogo_site.py` — confere o trio do catálogo (manifesto, `.sha256`, formato e contagens) e gera o lote que o site entrega; `scripts/gerar_catalogo_jogos.py` gera o trio versionado do catálogo.
- `docs/PUBLICACAO.md` — checklist de publicação: arquivos que precisam entrar no commit, gerados dispensáveis, o que nunca entra e decisões pendentes do autor.
- `.github/workflows/` — robôs de testes e de release, com versionamento de quatro números e nota de release revisada em `docs/`. A esteira Python antiga está desarmada, só como histórico.

## Privacidade

O Modo Foco não coleta, não envia e não vende dado nenhum. Sem conta, sem telemetria e sem anúncio. Perfis, prioridades, configurações, estado e cache do catálogo ficam em `%APPDATA%\ModoFoco`, no seu computador; na pasta visível fica só o `ModoFoco.exe`. As únicas conexões de rede são: conferir e, com a sua permissão, baixar versão nova no GitHub (arquivo oficial conferido por SHA-256 antes de trocar); e, com a sua permissão uma única vez, baixar o catálogo de jogos do site do projeto, sem baixar durante o foco. Nenhuma manda informação sua.

## Python x Rust

Medido na mesma máquina, com o mesmo teste geral automatizado: processos descartáveis, foco ativado de verdade, limitador, disco, afinidade e válvula. Números do Rust são da v2.0.0.3, medidos em 2026-12-29.

| | Python v1.14 | Rust v2 |
|---|---|---|
| Linguagem | Python 3 + tkinter | Rust, janela nativa Win32 |
| Executável para baixar | 21,6 MB | 1,6 MB |
| Peças internas em `%APPDATA%` | Sim, `_internal` com o Python junto | Não, só perfis e configurações |
| Memória, janela aberta | 50,7 MB | 26,8 MB |
| CPU em repouso, janela aberta | 0,12% | 0,8% |
| CPU do próprio aplicativo durante o foco | 1,05% (média de 3 amostras de 5 s) | Cerca de 1% em 5 s |
| Limitador, teto de 6,25% por queimador | Média de 8,33% | Média de 5,90% |
| Teste geral na máquina real | 12 de 14 itens | 14 de 14 itens |
| Primeira abertura | Extraía e montava as peças | Abre direto |
| Navegador embutido | Não | Não |
| Testes automatizados | Suíte histórica em `tests/` | Suíte do Rust + a histórica do Python |
| Release | Esteira desarmada: push no `modo_foco.pyw` não publica mais (só histórico) | Push na branch principal em `rust/`, nota, catálogo, script de publicação ou workflow publica e atualiza o site |
| Regras de segurança | Lista conhecida + válvula de escape | Lista conhecida + desconhecido marcado e confirmado + aviso forte + válvula |
| Atualização | Pede permissão, perfis preservados | Pede permissão, perfis preservados |

## Licença

Uso pessoal e sem fins comerciais é grátis. O código fica aberto para ler, estudar, contribuir e compartilhar sem fins comerciais, nos termos da [PolyForm Noncommercial 1.0.0](LICENSE) (https://polyformproject.org/licenses/noncommercial/1.0.0).

Required Notice: Copyright (c) 2026 Josué Gabriel Freitas da Silva (https://github.com/developer-freitas)

Empresa ou qualquer uso comercial — vender, cobrar pelo uso ou lançar produto baseado neste código — só com licença comercial escrita do autor. Para pedir, fale com o autor pelo [GitHub](https://github.com/developer-freitas).

O catálogo de jogos reúne nomes de jogos e executáveis para ajudar a reconhecer jogo na lista de Desconhecidos. Nome de jogo é marca de quem o fez, e o Modo Foco não tem afiliação com as editoras dos jogos listados. Reconhecer não autoriza fechar: desconhecido nasce desmarcado.
