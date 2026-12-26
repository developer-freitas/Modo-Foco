# Modo Foco

Aplicativo para Windows que deixa rodando só o que você deixar. Feito para jogar ou estudar sem dezenas de aplicativos disputando RAM e CPU em segundo plano.

Você escolhe um perfil, marca o que **pode** rodar e clica no botão azul **ATIVAR FOCO**. O resto fecha. Para voltar ao normal, clica no mesmo botão, agora vermelho: **DESATIVAR FOCO**. Ele restaura o plano de energia e reabre o que tinha fechado, se você quiser.

**[Baixar o Modo Foco](https://developer-freitas.github.io/Modo-Foco/)** — página de download com seletor de versão, avisos e o histórico completo de cada versão, com o que mudou e a dificuldade de cada uma. Pacote pronto para Windows, sem instalar nada.

## O que ele faz

### Foco

- **Perfis** prontos (Battlefield solo, Battlefield + WhatsApp, Estudo) e perfis próprios salvos, com botão de excluir perfil.
- **Lista em tempo real** dos aplicativos fecháveis, agrupados por aplicativo, com memória somada, editora, janela aberta ou segundo plano/ícone oculto e número de processos. Atualiza sozinha a cada 4 segundos, preservando marcações e rolagem.
- **Estimativa antes, resultado depois**: a tela mostra quanta RAM ativar o foco libera, e o registro mostra a RAM livre antes e depois, medida de verdade.
- **Fechamento educado primeiro**: quem tem janela recebe o pedido de fechar e pode salvar o trabalho antes. Só depois o que sobrou é encerrado.
- **Guarda configurável**: durante o foco, aplicativo conhecido fora do perfil que tentar voltar pode ser fechado de novo, com **limitador de RAM** (só fecha quem voltar comendo mais que o limite) e **número máximo de fechamentos** escolhível, incluindo indefinido com aviso do risco. O padrão é desligado: quem decide é você.
- **Prioridade alta** para os aplicativos permitidos que estão rodando e **plano de energia em desempenho máximo** durante o foco, restaurando o anterior ao desativar.
- **Medidor de RAM** no topo: usada, total, livre e porcentagem.
- **Atalho global Ctrl+Alt+F** liga e desliga o foco de qualquer lugar, sem abrir a janela.
- **Detectar jogo abrindo**: jogo conhecido abriu, ele oferece ativar o foco na hora, com a lista do que vai fechar. Nada fecha sem confirmação.
- **Desativar sozinho quando o jogo fechar**, reabrindo o que tinha fechado, se a opção estiver ligada.
- **Instância única**: abrir de novo não duplica o aplicativo.

### Prioridade

- **Aba Prioridade**: aplicativos conhecidos rodando agora, com memória, editora e nível de prioridade por aplicativo (Tempo real, Alta, Acima do normal, Normal, Abaixo do normal e Baixa, igual ao Gerenciador de Tarefas). Processo de sistema, driver e desconhecido não aparecem.
- **Perfil de Prioridade**: salva suas escolhas e aplica sozinho sempre que o aplicativo estiver rodando, reaplicando a cada 30 segundos.

### Configurações

- Reabrir ou não as aplicações fechadas ao desativar o foco.
- Desativar o foco sozinho quando o jogo fechar.
- Oferecer ativar o foco quando um jogo abrir.
- Limitador de RAM do guarda e número máximo de fechamentos, com personalizado.
- Perguntar atualização com o aplicativo aberto, com tempo escolhível ou personalizado, e opção de não perguntar mais daquela versão, que persiste entre aberturas.
- **Minimizar para os ícones ocultos**, com duplo clique para abrir e menu no botão direito: Abrir o Modo Foco, Configurações, Ativar/Desativar foco e Fechar.

### Atualização e atalho

- **Atualização própria com permissão**: ao abrir, sempre pergunta se quer atualizar quando sai versão nova. Com o aplicativo aberto, pergunta no intervalo que você escolher, com opção de silenciar aquela versão. Ao aceitar, baixa o pacote, troca os arquivos e reabre, preservando perfis e configurações. Nunca atualiza calado.
- **Atalho na Área de Trabalho**: toda abertura confere se há atalho ou fixado na barra de tarefas. Se não houver, pergunta com Sim, Não e Não perguntar novamente. Atalho existente é corrigido para o executável atual.

## Segurança

A regra central do projeto: **só fecha aplicativo conhecido de uma lista fechada**. Serviço, driver, licença, antivírus, áudio, vídeo, anticheat e qualquer processo desconhecido nunca fecham e nem aparecem na lista. Na dúvida, o aplicativo não toca.

Isso nasceu de uma auditoria real: a primeira versão fechava quase tudo que não fosse protegido, e a lista incluía serviço de hardware da Acer, licença do CodeMeter e driver de automação industrial. Fechar aquilo poderia bagunçar ventoinha, modo de desempenho e licenças de software de engenharia. A regra foi invertida: em vez de "fecha tudo que não for protegido", virou "só fecha o que está na lista conhecida".

A lista cobre navegadores, launchers, editores, comunicação bem ampla (WhatsApp novo, Discord, Teams novo e clássico, Slack, Zoom, Signal, Telegram e dezenas de outros, pelo nome exato do processo) e jogos conhecidos.

O risco que sobra é fechar aplicativo com trabalho não salvo. Por isso há confirmação prévia mostrando a lista e fechamento educado antes de encerrar.

## Como usar

### Executável

Baixe pela [página do Modo Foco](https://developer-freitas.github.io/Modo-Foco/), escolhendo a versão no seletor, ou direto da [última release](https://github.com/developer-freitas/Modo-Foco/releases/latest/download/ModoFoco.zip). Extraia o pacote numa pasta e abra o `ModoFoco.exe`. Para trocar de versão, extraia por cima da pasta atual: substitui por completo e seus perfis ficam como estão. Não precisa instalar Python. Se o Windows mostrar "aplicativo não reconhecido", clique em **Mais informações → Executar assim mesmo**.

### Pelo código

Requer Python 3 no Windows, sem dependências externas. Só biblioteca padrão e APIs do Windows via `ctypes`.

```text
pythonw modo_foco.pyw
```

## Testes

```text
python -m unittest discover -s tests
```

Os testes rodam sem Windows e sem abrir janela, cobrindo a lista fechada, o agrupamento, a comparação de versão, os níveis de prioridade, o silêncio de atualização, a estimativa de RAM, a detecção de jogo e o limitador do guarda. O robô de testes roda a cada envio.

## Gerar o executável

```text
py -m PyInstaller --windowed --icon=modo_foco.ico --add-data "modo_foco.ico;." --name ModoFoco modo_foco.pyw
```

## Estrutura

- `modo_foco.pyw` — aplicativo inteiro, interface tkinter e chamadas Win32 via ctypes.
- `tests/test_modo_foco.py` — testes automatizados.
- `perfis.json` — perfis salvos.
- `prioridades.json` — Perfil de Prioridade salvo.
- `configuracoes.json` — opções da aba Configurações.
- `modo_foco.ico` — ícone do aplicativo e do executável (no repositório, como `modo_foco.ico.b64`).
- `docs/index.html` — página de download com seletor de versão e histórico.
- `scripts/atualizar_site.py` — robozinho que atualiza a página a cada release.
- `.github/workflows/release.yml` — robô que monta o pacote, publica a release e atualiza o site, com versionamento de quatro números e notas geradas da mensagem de commit.
- `.github/workflows/tests.yml` — robô de testes.

## Notas

- Windows 10/11. Não roda em macOS, Linux ou Android.
- Widgets do Windows são a maior fonte de renascimento de processos em segundo plano (WebView, feed de notícias). Desligar em **Configurações → Personalização → Barra de tarefas → Widgets** corta o problema na raiz.
- Licença MIT.


## Privacidade

O Modo Foco não coleta, não envia e não vende dado nenhum. Perfis,
prioridades e configurações ficam em arquivos JSON na própria pasta do
aplicativo, no seu computador. A única conexão de rede é a conferência de
versão nova no GitHub, que só acontece com a sua permissão para atualizar
e não manda informação sua.

## Desinstalação

Não há instalador: apague a pasta do Modo Foco e o atalho da Área de
Trabalho, se tiver criado. Nada fica no registro do Windows nem em outra
pasta, fora os arquivos JSON de perfil dentro da própria pasta, que vão
junto.
