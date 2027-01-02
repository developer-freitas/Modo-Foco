# Modo Foco v2.1.0.0

<!-- Resumo do site: o parágrafo abaixo, logo depois do título, é o
     que a esteira de release põe no histórico da página de download.
     Ele resume esta versão de verdade; as seções detalham. -->

Salvar virou automático, são 9 abas com Perfis e Conexões, a lista
separa Conhecidos de Desconhecidos (desconhecido nasce desmarcado e
só fecha o que você marcar e confirmar: reconhecer não autoriza
fechar), o catálogo de jogos ajuda a reconhecer jogo fora do
executável e, ao ativar, quem tem janela tem cerca de 3 segundos
para salvar antes de ser encerrado.

## Salvar automático

Marcação de perfil, prioridade, configuração, vínculo e conexão
salvam sozinhos na hora, no mesmo perfil. O botão de salvar saiu:
mexeu, ficou guardado. Se não der para gravar, o Modo Foco avisa
na tela em vez de fingir que salvou.

## Fechar pede para salvar, depois encerra

Ao ativar, quem tem janela recebe o pedido de fechar e tem cerca
de 3 segundos para salvar. Quem continuar aberto depois disso é
encerrado mesmo com a janela de "Salvar?" aberta, e o histórico
explica quem foi encerrado assim. Salve antes de ativar o foco.
Desconhecido continua nascendo desmarcado: só fecha o que você
marcar, e a confirmação pede a caixinha de que você entendeu.

## Ativação e restauração conferidas

A lista que você confirma é exatamente a que fecha, com "e mais N"
quando a lista é longa: aplicativo que abrir durante a confirmação
fica aberto. O jogo que chamou a oferta nunca fecha. Ao desativar
ou sair, energia, barra de tarefas, prioridades e configurações
voltam de verdade, conferidos um por um; se algo não voltar, ele
avisa, mantém o estado guardado e deixa tentar de novo. Se o
aplicativo fechar no meio do foco, ao abrir ele retoma pelo perfil
da ativação.

## Atualização e catálogo

Atualizar só aceita a versão oficial publicada, o arquivo de nome
exato e conferido por código de verificação (SHA-256) antes da
troca, baixando sem travar a janela. O catálogo de jogos baixa do
site do Modo Foco, com a sua permissão uma única vez, sem baixar
durante o foco e esperando mais a cada falha. Sem catálogo, o jogo
ainda pode aparecer em Desconhecidos pela pasta ou pela janela,
desmarcado do mesmo jeito. A pasta visível
continua só com o ModoFoco.exe.

## Perfis, vínculos e backup

Excluir perfil, prioridade, CPU ou configuração não deixa ligação
morta para trás. Vincular pelo nome do jogo encontra o executável
dele (Assetto Corsa vira acs.exe) e nunca sobrescreve vínculo de
outro perfil sem perguntar. Backup de tudo leva também
configurações, vínculos, seleções e última ativação; importar
arquivo torto não quebra nada. Em perfil de foco importado só
entra aplicativo conhecido; reconhecido em Desconhecidos entra em
perfil de prioridade. Limpar e desinstalar mostram a
lista exata de arquivos e executam exatamente essa lista.

## 9 abas, Conhecidos, Desconhecidos e limpeza de fundo

Agora são 9 abas: Foco, Perfis, Conexões, Prioridade, Limitador
de CPU, Válvula de escape, Configurações, Novidades e Ajuda.
A lista separa Conhecidos de Desconhecidos, que nascem
desmarcados: reconhecer não autoriza fechar. A Prioridade lista
os mesmos aplicativos do Foco, mais os serviços de launcher, na
mesma ordem padrão. Serviço em segundo plano de launcher nunca
fecha nem aparece para fechar, mas pode tomar teto do limitador
de CPU e receber nível na Prioridade. Widgets,
feed, Game Assist, captura, coautoria e WebView2 órfão ou de
dono fora do perfil fecham na limpeza de fundo; a Pesquisa do
Windows não é oferecida porque renasce.

## Como ele nasce na instalação nova

Limitador de CPU ligado em 1% esperando 1 segundo, fechar quem
voltar acima de 1 MB, fundo em 1 núcleo, prioridade de disco
ligada, válvula ligada com limite de 10% para o próprio Modo
Foco, reabrir ao desativar desligado, oferecer foco ao abrir
jogo desligado e minimizar para os ícones ocultos desligado.
Quem já usava mantém o que salvou: padrão novo não passa por
cima de configuração existente, e o que faltava numa
configuração antiga entra desligado, como era.

## Licença

O Modo Foco é grátis para uso pessoal e sem fins comerciais.
Empresa ou qualquer uso comercial só com licença comercial escrita
do autor. O download leva só o `ModoFoco.exe` (o `.zip` da mesma
versão também leva só ele); os termos vão aqui e no site, sem
arquivo a mais na sua pasta:

Required Notice: Copyright (c) 2026 Josué Gabriel Freitas da Silva (https://github.com/developer-freitas)

Termos completos: PolyForm Noncommercial 1.0.0, em
https://polyformproject.org/licenses/noncommercial/1.0.0 e no
arquivo `LICENSE` do repositório
(https://github.com/developer-freitas/Modo-Foco).
