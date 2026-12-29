# Modo Foco

**O máximo possível. O mínimo necessário.**

Aplicativo para Windows que fecha os aplicativos de fundo enquanto você joga ou estuda, para RAM e processador sobrarem para o que importa. O diferencial é a regra de segurança: ele só fecha aplicativo de uma **lista conhecida**. Serviço do Windows, driver, licença, antivírus, anticheat e qualquer programa desconhecido nunca são fechados — nem aparecem na lista. Na dúvida, ele não toca.

Sem conta, sem telemetria, sem anúncio. Seus perfis ficam no seu computador.

**[Baixar o Modo Foco](https://developer-freitas.github.io/Modo-Foco/)** · [Baixar o executável direto](https://github.com/developer-freitas/Modo-Foco/releases/latest/download/ModoFoco.exe) · Versão atual: **v2.0.0.3**

<img src="docs/prints/foco.jpg" alt="Aba Foco do Modo Foco" width="520">

## Como ele é por dentro

Cada aba, separada para ler sem esforço:

### Prioridade

<img src="docs/prints/prioridade.jpg" alt="Aba Prioridade" width="520">

### Limitador de CPU

<img src="docs/prints/limitador.jpg" alt="Aba Limitador de CPU" width="520">

### Válvula de escape

<img src="docs/prints/valvula.jpg" alt="Aba Válvula de escape" width="520">

### Configurações

<img src="docs/prints/configuracoes.jpg" alt="Aba Configurações" width="520">

### Novidades

<img src="docs/prints/novidades.jpg" alt="Aba Novidades" width="520">

### Ajuda

<img src="docs/prints/ajuda.jpg" alt="Aba Ajuda" width="520">

## Como funciona

1. Escolha um perfil (já vêm Battlefield solo, Battlefield + WhatsApp e Estudo) ou crie o seu, marcando o que **pode** rodar.
2. Clique no botão azul **ATIVAR FOCO**. Antes de fechar qualquer coisa, ele mostra a lista do que vai fechar e quanta memória isso libera. Nada fecha sem você confirmar.
3. Para voltar ao normal, clique no mesmo botão, agora vermelho: **DESATIVAR FOCO**. Ele restaura o plano de energia, a barra de tarefas e as prioridades, e reabre o que tinha fechado, se você quiser.

Na primeira abertura, um assistente dentro da própria janela explica cada coisa, aba por aba e item a item. Dá para pular uma aba inteira ou o assistente todo, e reapresentar depois em Configurações. Quem atualiza de uma versão anterior vê só o que chegou de novo.

## O que ele faz

### Foco

- **Perfis salvos** com o que pode rodar. Nome de perfil pode ser tão longo quanto você quiser; na tela ele corta no que cabe e mostra quantas palavras ficaram fora, no estilo `Discord + Battlefield +50`.
- **Lista em tempo real** dos aplicativos que podem fechar, com memória somada, editora e se estão com janela aberta ou em segundo plano. Atualiza sozinha, preservando suas marcações.
- **Ajudantes vão junto**: marcar um aplicativo marca os ajudantes dele, e a caixinha do ajudante fica travada enquanto o principal estiver marcado. A **setinha** ao lado mostra quem vai junto, sem ocupar espaço quando fechada.
- **Páginas dentro de aplicativos (WebView2)**: alguns programas mostram página da internet por dentro usando uma parte do Edge. Ela aparece com o nome do aplicativo principal, por exemplo "WebView2 do Muse", e só fecha junto com ele, nunca sozinha com ele aberto. A parte usada pelo próprio Windows (Widgets, pesquisa) não aparece nem fecha.
- **Fechamento educado primeiro**: quem tem janela recebe o pedido de fechar e pode salvar o trabalho antes. Só depois o que sobrou é encerrado.
- **Vigilância durante o foco**: aplicativo conhecido fora do perfil que tentar voltar pode ser fechado de novo se passar do limite de memória que você escolher. O padrão é desligado: quem decide é você.
- **Prioridade alta** para o que pode rodar, **plano de energia em desempenho máximo** e **barra de tarefas quieta** durante o foco, tudo restaurado ao desativar. O Explorer nunca é tocado nem aberto.
- **Foco ativa mesmo sem nada para fechar**: se já estiver tudo limpo, liga do mesmo jeito.
- **Aplicativo vinculado ao perfil**: vincule um aplicativo a um perfil; quando ele abrir com o Modo Foco aberto, ele oferece o perfil vinculado — perguntando toda vez, porque você pode querer um perfil diferente. Na oferta dá para escolher também o perfil de prioridade, e o perfil marcado puxa junto a prioridade ligada a ele. Nada ativa sem você aceitar.
- **Desativar sozinho** quando o aplicativo vinculado ao perfil em uso fechar, se a opção estiver ligada.
- **Atalho global Ctrl+Alt+F** liga e desliga o foco de qualquer lugar, sem abrir a janela na cara do jogo.
- **Medidor de RAM** no topo e registro da memória livre antes e depois, medida de verdade.

### Prioridade

- Aba com os aplicativos conhecidos rodando agora e o nível de prioridade de cada um (Tempo real, Alta, Acima do normal, Normal, Abaixo do normal e Baixa, igual ao Gerenciador de Tarefas). Processo de sistema, driver e desconhecido não aparecem.
- **Perfis de prioridade nomeados**, vinculados aos perfis de foco: ao ativar o foco, os níveis vinculados valem juntos e são reaplicados durante o foco. Sem foco, nada é reaplicado.

### Limitador de CPU, núcleos e disco

Tudo **desligado por padrão** e só durante o foco. Quem está no perfil nunca é afetado, e na dúvida o Modo Foco não mexe e escreve o motivo na lista.

- **Limite por aplicativo**: aplicativo fora do perfil que passar do limite pelo tempo escolhido fica segurado nele. O limite soma o aplicativo com os ajudantes dele; cópias do mesmo programa desconhecido têm limite próprio, nunca dividem um só.
- **Limite em núcleos ou porcentagem**: meio, um ou dois núcleos (núcleo é uma parte do processador), ou porcentagem personalizada de todo o processador, de 0,1% a 100%, com o equivalente na sua máquina ao lado. Para a média ficar no limite escolhido, o Windows recebe um valor um pouco menor: numa medição bem curta o uso pode passar um pouco, mas a média fica no limite.
- **Esperar antes de limitar**, incluindo **zero**: só limita quem ficar acima do limite por esse tempo seguido, e libera quando o uso acalmar.
- **Núcleos do fundo**: manda o aplicativo de fundo morar só em poucos núcleos durante o foco, deixando os outros livres para o que está no perfil. Você escolhe quantos, pelas opções da sua máquina.
- **Prioridade de disco do fundo**: o fundo passa atrás na fila do disco durante o foco.
- Tudo é restaurado ao desativar. **Sem notificação durante o foco**: o limitador trabalha em silêncio, igual ao não perturbe.

### Compartilhar perfil

- **Exportar perfil** abre a lista de todos os perfis, de foco e de prioridade, para marcar os que quer exportar. Juntando, sai um arquivo só para mandar tudo para um amigo; separado, sai um arquivo para cada perfil. O arquivo leva só os perfis e os vínculos pelo nome — nada de caminho pessoal, configuração da máquina ou estado do foco.
- **Importar perfil** valida tudo antes de tocar nos seus perfis: só entra aplicativo conhecido e nível de prioridade que existe. Arquivo quebrado, fora do padrão ou com risco para o aplicativo ou para o PC é recusado inteiro, com o motivo e qual perfil falhou, sem importar metade. Nome repetido pergunta se substitui ou guarda os dois.

### Novidades

Aba dentro do aplicativo com o que mudou nas últimas três versões, curto e sem consultar a internet. Cada versão e cada assunto têm uma setinha: fechado, só o nome aparece. O histórico completo das versões antigas fica no [site do projeto](https://developer-freitas.github.io/Modo-Foco/).

## O que ele nunca faz

- Nunca fecha serviço, driver, licença, antivírus, áudio, vídeo, anticheat ou processo do Windows.
- Nunca fecha aplicativo desconhecido. Jogo novo, fora da lista, roda livre — no máximo é segurado pelo limitador de CPU, se você ligar.
- Nunca atualiza calado: atualização sempre pede permissão.
- Nunca apaga perfil sem confirmação. Limpar e desinstalar explicam o que sai, pedem confirmação e mandam para a Lixeira, recuperável.
- Nunca notifica no meio do foco. Modo foco é para não ser atrapalhado, nem por aviso na tela.
- Não coleta, não envia e não vende dado nenhum. A única conexão de rede é a conferência de versão nova no GitHub, e ela não manda informação sua.

## Segurança e válvula de escape

A regra central nasceu de uma auditoria real: a primeira versão fechava quase tudo que não fosse protegido, e a lista incluía serviço de hardware, licença de software de engenharia e driver de automação industrial. Fechar aquilo poderia bagunçar ventoinha, modo de desempenho e licenças. A regra foi invertida: em vez de "fecha tudo que não for protegido", virou **"só fecha o que está na lista conhecida"** — hoje são mais de cem aplicativos conhecidos, de navegadores e launchers a comunicação e jogos, pelo nome exato do processo.

Por cima disso existe a **válvula de escape**, aba própria ligada por padrão. Se algo der problema — erro interno repetido, aplicativo que abre de novo sem parar, o Windows recusando o limite em massa, tentativa de fechar fora da lista — ela **ignora o que ia dar errado, continua rodando sem roubar sua tela e deixa o aviso esperando** para você ver depois, dizendo o que tentou acontecer e não conseguiu. Só na **décima vez do mesmo problema** ela desliga a parte com problema e avisa, porque continuar ignorando viraria esconder defeito.

A exceção é o peso do próprio Modo Foco: depois de ligar o foco, ele espera 1 minuto e verifica o próprio uso de processador por 30 segundos, a cada segundo. Passando do limite em 10 das 30 verificações, desliga o foco na hora e avisa. O limite nasce em 10% e dá para mudar de 1% a 50% na aba da válvula.

O risco que sobra é fechar aplicativo com trabalho não salvo. Por isso há confirmação prévia com a lista e fechamento educado antes de encerrar.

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

**Meu jogo não está na lista. Ele fecha?**
Não. Aplicativo desconhecido nunca fecha. Você pode vincular ele a um perfil para o Modo Foco oferecer o perfil certo quando ele abrir.

**Atualizar apaga meus perfis?**
Não. Perfis e configurações moram em `%APPDATA%\ModoFoco`, fora da pasta do aplicativo.

**Preciso deixar o limitador de CPU ligado?**
Não. Ele nasce desligado, igual à afinidade de núcleos e à prioridade de disco. Ligue só se aplicativo de fundo estiver disputando processador com o jogo.

**Por que o Windows diz que o aplicativo não é reconhecido?**
Porque ele não tem assinatura paga. Clique em **Mais informações → Executar assim mesmo**. O código é aberto e fica neste repositório para quem quiser ler antes.

**Como saio de verdade?**
Botão direito no ícone nos ícones ocultos → **Fechar**. Fechar a janela no X só esconde; minimizar fica na barra de tarefas.

**Os Widgets do Windows continuam comendo memória. Por quê?**
A parte do Edge usada pelo próprio Windows não é tocada, de propósito. Desligar em **Configurações → Personalização → Barra de tarefas → Widgets** corta o problema na raiz.

## Desenvolvimento

A versão atual é escrita em **Rust**, com janela nativa do Windows feita à mão, sem navegador embutido: leve na memória e rápida para abrir. O código fica em `rust/`, dividido em três partes: regras puras testáveis sem Windows, chamadas do sistema e a janela.

```text
cd rust
cargo test --workspace
cargo build --release -p modo-foco-app
```

São 53 testes automatizados do núcleo, mais a suíte histórica do Python em `tests/` com mais de 240 testes. Os robôs de teste são **porteiro da release**: teste vermelho, release nem começa. Subiu código Rust na branch principal, a esteira compila no Windows, publica a release com o executável e o zip da mesma versão e atualiza o site sozinha.

A versão anterior, em Python, continua no repositório como referência histórica das regras: `modo_foco.pyw` e `lancador.py`. Quem estava nela recebe a oferta de atualizar para a versão Rust ao abrir, com os perfis preservados.

Estrutura principal:

- `rust/` — o aplicativo atual, em Rust.
- `modo_foco.pyw` e `lancador.py` — a versão Python anterior, referência das regras.
- `tests/` — testes automatizados e, em `tests/manuais/`, as provas manuais de um clique.
- `docs/index.html` — página de download com seletor de versão e histórico.
- `scripts/atualizar_site.py` — atualiza a página a cada release, com o botão sempre baixando o executável da versão selecionada.
- `.github/workflows/` — robôs de testes e de release, com versionamento de quatro números e nota gerada da mensagem de commit.

## Privacidade

O Modo Foco não coleta, não envia e não vende dado nenhum. Sem conta e sem telemetria. Perfis, prioridades e configurações ficam em arquivos JSON na pasta de dados do usuário do Windows (`%APPDATA%\ModoFoco`), no seu computador. A única conexão de rede é a conferência de versão nova no GitHub, que não manda informação sua.

## Python x Rust

Medido na mesma máquina, com o mesmo teste geral automatizado: processos descartáveis, foco ativado de verdade, limitador, disco, afinidade e válvula.

| | Python v1.14 | Rust v2 |
|---|---|---|
| Linguagem | Python 3 + tkinter | Rust, janela nativa Win32 |
| Executável para baixar | 21,6 MB | 1,6 MB |
| Peças internas em `%APPDATA%` | Sim, `_internal` com o Python junto | Não, só perfis e configurações |
| Memória, janela aberta | 50,7 MB | 26,8 MB |
| CPU em repouso, janela aberta | 0,12% | 0,8% (tique de vigilância de 250 ms mantém a lista viva) |
| CPU do próprio aplicativo durante o foco | 1,05% (média de 3 amostras de 5 s) | Cerca de 1% em 5 s |
| Limitador, teto de 6,25% por queimador | Média de 8,33% | Média de 5,90% |
| Teste geral na máquina real | 12 de 14 itens | 14 de 14 itens |
| Primeira abertura | Extraía e montava as peças | Abre direto |
| Navegador embutido | Não | Não |
| Testes automatizados | 247 | 53 do núcleo + os 247 históricos |
| Release | Push no `modo_foco.pyw` publica e atualiza o site | Push em `rust/` publica e atualiza o site |
| Regras de segurança | Lista conhecida + válvula de escape | As mesmas |
| Atualização | Pede permissão, perfis preservados | Pede permissão, perfis preservados |

## Licença

Uso pessoal e sem fins comerciais é grátis. O código fica aberto para ler, estudar, contribuir e compartilhar sem fins comerciais, nos termos da [PolyForm Noncommercial 1.0.0](LICENSE).

Empresa ou qualquer uso comercial — vender, cobrar pelo uso ou lançar produto baseado neste código — só com licença comercial escrita do autor. Para pedir, fale com o autor pelo [GitHub](https://github.com/developer-freitas).
