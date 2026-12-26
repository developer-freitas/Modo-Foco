# Modo Foco

Aplicativo para Windows que deixa rodando só o que você deixar. Feito para jogar ou estudar sem dezenas de aplicativos disputando RAM e CPU em segundo plano.

Você escolhe um perfil, marca o que **pode** rodar e clica no botão azul **ATIVAR FOCO**. O resto fecha. Para voltar ao normal, clica no mesmo botão, agora vermelho: **DESATIVAR FOCO**. Ele restaura o plano de energia e reabre o que tinha fechado.

**[Baixar o Modo Foco](https://developer-freitas.github.io/Modo-Foco/)** — página com o executável pronto para Windows, sem instalar nada.

## O que ele faz

- **Perfis** prontos (Battlefield solo, Battlefield + WhatsApp, Estudo) e perfis próprios salvos.
- **Lista em tempo real** dos aplicativos fecháveis, com memória somada, janela aberta ou segundo plano/ícone oculto e número de processos. Atualiza sozinha a cada 4 segundos, preservando suas marcações.
- **Fechamento educado primeiro**: quem tem janela recebe o pedido de fechar e pode salvar o trabalho antes. Só depois o que sobrou é encerrado.
- **Guarda com limite**: durante o foco, processo que tentar voltar fecha de novo, no máximo 3 vezes. Se o Windows insistir em renascer o processo, o guarda desiste dele para não virar gato e rato gastando CPU.
- **Prioridade alta** para os aplicativos permitidos que estão rodando.
- **Plano de energia em desempenho máximo** durante o foco, restaurando o plano anterior ao desativar.
- **Medidor de RAM** no topo: usada, total, livre e porcentagem.

## Segurança

A regra central do projeto: **só fecha aplicativo conhecido de uma lista fechada**. Serviço, driver, licença, antivírus, áudio, vídeo, anticheat e qualquer processo desconhecido nunca fecham e nem aparecem na lista. Na dúvida, o aplicativo não toca.

Isso nasceu de uma auditoria real: a primeira versão fechava quase tudo que não fosse protegido, e a lista incluía serviço de hardware da Acer, licença do CodeMeter e driver de automação industrial. Fechar aquilo poderia bagunçar ventoinha, modo de desempenho e licenças de software de engenharia. A regra foi invertida: em vez de "fecha tudo que não for protegido", virou "só fecha o que está na lista conhecida".

O risco que sobra é fechar aplicativo com trabalho não salvo. Por isso há confirmação prévia mostrando a lista e fechamento educado antes de encerrar.

## Como usar

### Executável

Baixe pela [página do Modo Foco](https://developer-freitas.github.io/Modo-Foco/) ou direto da [última release](https://github.com/developer-freitas/Modo-Foco/releases/latest/download/ModoFoco.exe) e abra. Não precisa instalar Python. Se o Windows mostrar "aplicativo não reconhecido", clique em **Mais informações → Executar assim mesmo**. O executável não tem assinatura digital.

### Pelo código

Requer Python 3 no Windows, sem dependências externas. Só biblioteca padrão e APIs do Windows via `ctypes`.

```text
pythonw modo_foco.pyw
```

## Gerar o executável

```text
py -m PyInstaller --onefile --windowed --icon=modo_foco.ico --name ModoFoco modo_foco.pyw
```

## Estrutura

- `modo_foco.pyw` — aplicativo inteiro, interface tkinter e chamadas Win32 via ctypes.
- `perfis.json` — perfis salvos.
- `modo_foco.ico` — ícone do aplicativo e do executável.

## Notas

- Windows 10/11. Não roda em macOS, Linux ou Android.
- Widgets do Windows são a maior fonte de renascimento de processos em segundo plano (WebView, feed de notícias). Desligar em **Configurações → Personalização → Barra de tarefas → Widgets** corta o problema na raiz.
