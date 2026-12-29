# Modo Foco

Aplicativo para Windows que deixa rodando só o que você deixar. Feito para jogar ou estudar sem dezenas de aplicativos disputando RAM e CPU em segundo plano.

Você escolhe um perfil, marca o que **pode** rodar e clica no botão azul **ATIVAR FOCO**. O resto fecha. Para voltar ao normal, clica no mesmo botão, agora vermelho: **DESATIVAR FOCO**. Ele restaura o plano de energia e reabre o que tinha fechado, se você quiser.

**[Baixar o Modo Foco](https://developer-freitas.github.io/Modo-Foco/)** — página de download com seletor de versão, avisos e o histórico completo de cada versão, com o que mudou e a dificuldade de cada uma. Pacote pronto para Windows, sem instalar nada. Versão atual: **v1.14**.

## O que ele faz

### Foco

- **Perfis** prontos (Battlefield solo, Battlefield + WhatsApp, Estudo) e perfis próprios salvos, com botão de excluir perfil. **Compartilhar perfil**: Exportar perfil abre a lista de todos os perfis, de foco e de prioridade, para marcar os que quer exportar, do jeito que estão salvos. Com a caixa **Juntar os perfis marcados num arquivo só** marcada, sai um arquivo JSON legível com todos, para mandar tudo junto para um amigo; desmarcada, sai um arquivo para cada perfil, para mandar separado para pessoas diferentes, sem sobrescrever arquivo existente sem você escolher. Importar perfil lê arquivo de um perfil ou de vários juntos, de foco e de prioridade, e vínculo pode apontar para perfil que veio no mesmo arquivo. Só entra aplicativo que o Modo Foco já conhece e nível de prioridade que existe: se um perfil do arquivo estiver quebrado, fora do padrão ou oferecer risco para o aplicativo ou para o PC, o arquivo inteiro é recusado com o motivo, dizendo qual perfil falhou, sem mexer nos seus perfis e sem importar metade. Se já existir perfil com o mesmo nome, você escolhe substituir ou guardar os dois, perfil por perfil. Perfil de foco leva junto os aplicativos vinculados a ele. O arquivo exportado leva só os perfis e os vínculos pelo nome, nada de caminho pessoal, configuração da máquina ou estado do foco. Nome de perfil pode ser tão longo quanto você quiser: na tela ele corta no que cabe e mostra quantas palavras ficaram fora, no estilo `Discord + Battlefield +50`. O nome completo continua salvo.
- **Lista em tempo real** dos aplicativos fecháveis, agrupados por aplicativo, com memória somada, editora, janela aberta ou segundo plano/ícone oculto e número de processos. Atualiza sozinha a cada 4 segundos, preservando marcações e rolagem.
- **Ajudantes marcados junto**: marcar um aplicativo marca junto os ajudantes e dependências dele, e a caixinha do ajudante fica travada enquanto o aplicativo principal estiver marcado. Aplicativo com **setinha** ao lado tem ajudantes: clique na setinha para ver, um pouco para dentro, quem vai junto. Fechado, os ajudantes não ocupam espaço.
- **Textos com setinha**: nas abas, cada assunto tem uma **setinha** ao lado do nome, por exemplo "Limite por aplicativo". Fechado, só o nome aparece e a tela fica limpa; clique na setinha para ler o texto escondido e clique de novo para esconder. Botões, caixinhas e escolhas ficam sempre visíveis.
- **Páginas dentro de aplicativos (WebView2)**: alguns programas mostram página da internet por dentro usando uma parte do Edge chamada WebView2. Ela aparece na lista com o nome do aplicativo principal, por exemplo "WebView2 do Muse", e só fecha junto com ele, nunca sozinha com ele aberto. Se o aplicativo principal já fechou e ela ficou aberta, fecha sozinha. A parte do Edge usada pelo próprio Windows (Widgets, pesquisa) não aparece nem fecha; o rodapé da lista mostra quanta memória ela ocupa.
- **Estimativa antes, resultado depois**: a tela mostra quanta RAM ativar o foco libera, e o registro mostra a RAM livre antes e depois, medida de verdade.
- **Fechamento educado primeiro**: quem tem janela recebe o pedido de fechar e pode salvar o trabalho antes. Só depois o que sobrou é encerrado.
- **Vigilância configurável**: durante o foco, aplicativo conhecido fora do perfil que tentar voltar pode ser fechado de novo se passar do **limite de memória** escolhido. O padrão é desligado: quem decide é você.
- **Prioridade alta** para os aplicativos permitidos que estão rodando e **plano de energia em desempenho máximo** durante o foco, restaurando o anterior ao desativar.
- **Barra de tarefas quieta** durante o foco, restaurada ao desativar. O Explorer nunca é tocado nem aberto.
- **Foco ativa mesmo sem nada para fechar**: se já estiver tudo limpo, o foco liga do mesmo jeito, com vigilância, energia e prioridade valendo.
- **Medidor de RAM** no topo: usada, total, livre e porcentagem.
- **Atalho global Ctrl+Alt+F** liga e desliga o foco de qualquer lugar, sem abrir a janela.
- **Aplicativo vinculado ao perfil**: vincule um aplicativo a um perfil de foco; quando ele abrir com o Modo Foco aberto, ele oferece o perfil vinculado, perguntando toda vez, porque você pode querer um perfil diferente. Na oferta dá para escolher também o perfil de prioridade, e o perfil de foco marcado puxa junto a prioridade ligada a ele. Nada ativa sem você aceitar. Exportar perfil leva o vínculo junto.
- **Detectar jogo abrindo**: jogo conhecido abriu, ele oferece ativar o foco na hora, com a lista do que vai fechar. Nada fecha sem confirmação.
- **Desativar sozinho quando o aplicativo vinculado fechar** (qualquer aplicativo vinculado ao perfil em uso, não só jogo conhecido), reabrindo o que tinha fechado, se a opção estiver ligada.
- **Abrir de novo não duplica** o aplicativo.

### Prioridade

- **Aba Prioridade**: aplicativos conhecidos rodando agora, com memória, editora e nível de prioridade por aplicativo (Tempo real, Alta, Acima do normal, Normal, Abaixo do normal e Baixa, igual ao Gerenciador de Tarefas). Processo de sistema, driver e desconhecido não aparecem.
- **Perfis de prioridade nomeados**: salve quantos conjuntos de escolhas quiser, com seletor, salvar, novo e excluir. Cada perfil de prioridade pode ser **vinculado a perfis de foco**, e um perfil de foco pode ter vários de prioridade vinculados: ao ativar o foco, os níveis vinculados valem juntos. Perfil de prioridade também entra na seleção de **Exportar perfil**, junto dos perfis de foco, e pode sair no mesmo arquivo que eles ou em arquivo separado; importar recusa vínculo com perfil que não existe neste computador nem veio no mesmo arquivo, sem importar metade. O perfil salvo é reaplicado sozinho a cada 30 segundos somente durante o foco; sem foco, nada é reaplicado.

### Limitador de CPU

- **Aba Limitador de CPU**: durante o foco, aplicativo fora do perfil que passar do limite pelo tempo escolhido fica segurado nesse limite. O **limite por aplicativo** soma o aplicativo com os ajudantes dele. Se o mesmo programa desconhecido estiver aberto em várias cópias, cada cópia tem o próprio limite: dez cópias nunca dividem um limite só. Quem está no perfil nunca é limitado, e na dúvida o Modo Foco não limita e escreve o motivo na lista.
- **Limite em núcleos ou porcentagem**: meio, um ou dois núcleos (núcleo é uma parte do processador), ou **porcentagem personalizada** de todo o processador (ex.: 6,2%), de 0,1% a 100%. A aba mostra quanto isso representa nesta máquina. Para a média ficar no limite escolhido, o Windows recebe um valor um pouco menor: em medições bem curtas o uso pode passar um pouco do limite, mas a média fica nele.
- **Esperar antes de limitar**, com tempo escolhível, incluindo **zero** (limita assim que passar do limite): só limita quem ficar acima do limite por esse tempo seguido. Para liberar, o uso precisa acalmar abaixo do limite por alguns segundos; se voltar a abusar, entra de novo.
- **Lista ao vivo** na própria aba de quem está limitado agora, com o uso atual. **Sem notificação durante o foco**: o limitador trabalha em silêncio, igual ao não perturbe.
- **Desligado é o padrão**, igual ao limitador de RAM: quem decide é você. Desativar o foco remove todos os limites.
- **Núcleos do fundo (afinidade)**: opção desligada por padrão para mandar o aplicativo de fundo morar só em poucos núcleos durante o foco, deixando os outros livres para o que está no perfil. Você escolhe quantos núcleos, pelas opções da sua máquina, e o original volta ao desativar.
- **Prioridade de disco do fundo**: opção desligada por padrão para o fundo passar atrás na fila do disco durante o foco, restaurando ao desativar.

### Configurações

- Reabrir ou não as aplicações fechadas ao desativar o foco. Reabre o aplicativo, não a sessão: aba e documento como estavam não voltam.
- **Válvula de escape**, aba própria ligada por padrão: problema repetido é ignorado e registrado, sem roubar sua tela; só na décima vez do mesmo problema ela desliga a parte com problema e avisa. Exceção: o peso do próprio Modo Foco é verificado em janela (espera 1 minuto depois de ligar o foco, verifica 30 segundos a cada segundo) e, passando do limite em 10 das 30 verificações, desliga o foco na hora e avisa. O limite nasce em 10% do processador e dá para mudar de 1% a 50% na aba da válvula.
- Desativar o foco sozinho quando o aplicativo vinculado fechar.
- Oferecer ativar o foco quando um jogo abrir.
- Fechar de novo quem reabrir durante o foco acima do limite de memória escolhido, incluindo valor personalizado.
- Perguntar atualização com o aplicativo aberto, com tempo escolhível ou personalizado, e opção de não perguntar mais daquela versão, que persiste entre aberturas.
- **Minimizar fica na barra de tarefas; fechar vai para os ícones ocultos** e o Modo Foco continua rodando, do jeito que você já conhece. Duplo clique no ícone abre de volta e o botão direito tem Abrir o Modo Foco, Configurações, Ativar/Desativar foco e Fechar, que é sair de verdade. Quem preferir o outro jeito desliga o fechar para os ícones ocultos ou liga o minimizar para eles, em Configurações. Quem já tinha escolhido minimizar para os ícones ocultos mantém a escolha.
- **Limpar perfis e configurações** e **Desinstalar o Modo Foco**, botões vermelhos separados em Configurações: Limpar apaga só perfis e configurações e deixa o aplicativo como novo, continuando instalado; Desinstalar tira de vez peças internas, atalhos, perfis, configurações e o executável visível. Os dois explicam o que sai, pedem confirmação antes e mandam tudo para a Lixeira, recuperável. Nada é apagado sem confirmação e perfil nunca sai em silêncio.
- **Texto que se ajusta à janela**: encolher a janela faz a palavra que não cabe descer para a linha de baixo, em todas as abas, sem cortar o texto na lateral.
- **Caixas de texto validadas**: caixa de número só aceita número, na digitação e ao colar. Letra onde só entra número simplesmente não entra, e valor fora da faixa é corrigido ao sair do campo.

### Assistente inicial

- **Assistente dentro da janela**: na instalação pura, um cartão dentro do próprio Modo Foco, na frente das abas, explica cada coisa, aba por aba e item a item. Continuar avança para a próxima coisa da mesma aba, pular etapa pula a aba inteira e pular assistente encerra tudo. Quem atualiza vê só o que chegou de novo naquela versão. Dá para reapresentar quando quiser em Configurações. A pergunta do atalho também aparece nesse cartão, dentro da janela.

### Novidades

- **Aba Novidades**: o que mudou nas últimas três versões, curto e dentro do próprio aplicativo, sem consultar a internet. Cada versão tem uma **setinha** ao lado; abrindo, aparecem os assuntos daquela versão, cada um também com setinha e o texto curto embaixo ao clicar. Tudo nasce fechado, igual às outras explicações. Só entra o que já saiu em release: quando sair versão nova, ela entra no topo e a mais antiga sai da aba. Embaixo da aba tem o link para o [site do projeto](https://developer-freitas.github.io/Modo-Foco/), onde fica o histórico completo das versões mais antigas.

### Atualização e atalho

- **Atualização própria com permissão**: ao abrir, sempre pergunta se quer atualizar quando sai versão nova. Com o aplicativo aberto, pergunta no intervalo que você escolher, com opção de silenciar aquela versão. Ao aceitar, baixa o pacote, troca os arquivos e reabre, preservando perfis e configurações. Nunca atualiza calado. Perfis, prioridades e configurações moram na **pasta de dados do usuário do Windows** (`%APPDATA%\ModoFoco`), fora da pasta do aplicativo: na pasta visível fica só o executável, as peças internas (`_internal`) moram junto dos dados na pasta de dados do usuário e são montadas na primeira abertura, e atualizar nunca apaga perfil nenhum, porque o dado nem está lá. Na primeira abertura depois dessa mudança, o que estava na pasta antiga é copiado para o lugar novo sem apagar o antigo, que fica como reserva; se os dois lugares tiverem arquivo, o lugar novo manda. Com a migração conferida, um aviso curto explica a casa nova e pergunta se quer excluir as cópias antigas da pasta do aplicativo para deixar a pasta limpa: excluir manda só essas cópias conhecidas para a Lixeira, recuperável, e manter lembra a escolha sem perguntar de novo a cada abertura. Dá para limpar depois em **Configurações → Limpar cópias antigas da pasta**. Durante o foco o aviso espera desativar, para não aparecer no meio do jogo.
- **Atalho na Área de Trabalho**: toda abertura confere se há atalho ou fixado na barra de tarefas. Se não houver, pergunta com Sim, Não e Não perguntar novamente. Atalho existente é corrigido para o executável atual.

## Segurança

A regra central do projeto: **só fecha aplicativo conhecido de uma lista fechada**. Serviço, driver, licença, antivírus, áudio, vídeo, anticheat e qualquer processo desconhecido nunca fecham e nem aparecem na lista. O Explorer nunca é tocado. Na dúvida, o aplicativo não toca: a mesma regra vale para o limitador de CPU, que nunca limita sistema, serviço ou processo do Windows, e na dúvida não limita. E durante o foco não há notificação nenhuma: modo foco é para não ser atrapalhado, nem por jogo travando, nem por aviso na tela.

Isso nasceu de uma auditoria real: a primeira versão fechava quase tudo que não fosse protegido, e a lista incluía serviço de hardware da Acer, licença do CodeMeter e driver de automação industrial. Fechar aquilo poderia bagunçar ventoinha, modo de desempenho e licenças de software de engenharia. A regra foi invertida: em vez de "fecha tudo que não for protegido", virou "só fecha o que está na lista conhecida".

A lista cobre navegadores, launchers, editores, comunicação bem ampla (WhatsApp novo, Discord, Teams novo e clássico, Slack, Zoom, Signal, Telegram e dezenas de outros, pelo nome exato do processo) e jogos conhecidos.

O risco que sobra é fechar aplicativo com trabalho não salvo. Por isso há confirmação prévia mostrando a lista e fechamento educado antes de encerrar.

## Como usar

### Executável

Baixe pela [página do Modo Foco](https://developer-freitas.github.io/Modo-Foco/), escolhendo a versão no seletor, ou direto da [última release](https://github.com/developer-freitas/Modo-Foco/releases/latest/download/ModoFoco.exe). Baixe e abra o `ModoFoco.exe`: é um arquivo só, sem extrair nada. Quem prefere o pacote encontra o `.zip` da mesma versão como opção secundária na página e na release. Na primeira abertura ele monta as peças internas na pasta de dados do usuário do Windows (`%APPDATA%\ModoFoco\_internal`), junto dos perfis, e nas seguintes abre direto de lá, sem pasta `_internal` do lado do executável. Se você mover só o executável para outro computador ou apagar as peças, a próxima abertura monta tudo de novo sozinha. Para trocar de versão, baixe o executável novo e abra no lugar do atual: seus perfis ficam como estão, porque eles moram fora das peças. Apagar o executável pela pasta não apaga perfil nenhum; para sair de vez, use Desinstalar em Configurações; para começar do zero sem desinstalar, use Limpar perfis e configurações. Não precisa instalar Python. Se o Windows mostrar "aplicativo não reconhecido", clique em **Mais informações → Executar assim mesmo**.

### Pelo código

Requer Python 3 no Windows, sem dependências externas. Só biblioteca padrão e APIs do Windows via `ctypes`.

```text
pythonw modo_foco.pyw
```

## Testes

```text
python -m unittest discover -s tests
```

Os testes rodam sem Windows e sem abrir janela, cobrindo a lista fechada, o agrupamento, a comparação de versão, os níveis de prioridade, o silêncio de atualização, a estimativa de RAM, a detecção de jogo, a vigilância durante o foco, as páginas dentro de aplicativos (WebView2), o limite do limitador de CPU por núcleo e por porcentagem, a quebra de texto conforme a janela, a validação das caixas de texto, o corte de nome longo, a migração dos dados para a pasta do usuário, o aviso de limpar as cópias antigas só com migração conferida, a exportação/importação de perfil com arquivo inválido recusado, a montagem das peças internas na pasta de dados pelo lançador, os planos dos botões vermelhos de limpar e desinstalar e o comportamento novo de minimizar e fechar. O robô de testes roda a cada envio.

## Gerar o executável

```text
py -m PyInstaller --windowed --icon=modo_foco.ico --add-data "modo_foco.ico;." --name ModoFoco modo_foco.pyw
```

## Estrutura

- `modo_foco.pyw` — aplicativo inteiro, interface tkinter e chamadas Win32 via ctypes.
- `lancador.py` — executável visível: monta as peças internas em `%APPDATA%\ModoFoco\_internal` na primeira abertura e abre o aplicativo de lá.
- `tests/test_modo_foco.py` — testes automatizados.
- `%APPDATA%\ModoFoco\perfis.json` — perfis salvos, na pasta de dados do usuário do Windows.
- `%APPDATA%\ModoFoco\prioridades.json` — perfis de prioridade e vínculos salvos.
- `%APPDATA%\ModoFoco\configuracoes.json` — opções da aba Configurações.
- `%APPDATA%\ModoFoco\estado.json` — estado do foco ativo, para religar vigilância e limitador ao reabrir.
- `modo_foco.ico` — ícone do aplicativo e do executável (no repositório, como `modo_foco.ico.b64`).
- `docs/index.html` — página de download com seletor de versão e histórico.
- `scripts/atualizar_site.py` — robozinho que atualiza a página a cada release.
- `.github/workflows/release.yml` — robô que monta o pacote, publica a release e atualiza o site, com versionamento de quatro números e notas geradas da mensagem de commit.
- `.github/workflows/tests.yml` — robô de testes.

## Notas

- Windows 10/11. Não roda em macOS, Linux ou Android. Levar para outros sistemas é plano futuro, não está pronto.
- Widgets do Windows são a maior fonte de renascimento de processos em segundo plano (WebView2, feed de notícias). O Modo Foco mostra no rodapé da lista quanta memória esse WebView2 do Windows ocupa, sem tocar nele. Desligar em **Configurações → Personalização → Barra de tarefas → Widgets** corta o problema na raiz.

## Licença

Uso pessoal e sem fins comerciais é grátis. O código fica aberto para
ler, estudar, contribuir e compartilhar sem fins comerciais, nos termos
da [PolyForm Noncommercial 1.0.0](LICENSE).

Empresa ou qualquer uso comercial — vender, cobrar pelo uso ou lançar
produto baseado neste código — só com licença comercial escrita do
autor. Para pedir, fale com o autor pelo
[GitHub](https://github.com/developer-freitas).

## Privacidade

O Modo Foco não coleta, não envia e não vende dado nenhum. Perfis,
prioridades e configurações ficam em arquivos JSON na pasta de dados do
usuário do Windows (`%APPDATA%\ModoFoco`), no seu computador. A única conexão de rede é a conferência de
versão nova no GitHub, que só acontece com a sua permissão para atualizar
e não manda informação sua.

## Desinstalação

Não há instalador: apague a pasta do Modo Foco e o atalho da Área de
Trabalho, se tiver criado. Nada fica no registro do Windows. Os perfis e
configurações ficam na pasta de dados do usuário (`%APPDATA%\ModoFoco`):
apague essa pasta também se quiser remover os dados junto, ou deixe ela
guardada para uma instalação futura já abrir com seus perfis.
