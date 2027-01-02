# Catálogo de jogos

O catálogo (`catalogo-lote.txt`, gerado em 2027-01-01) traz nome de
jogo e nome dos executáveis dele, para o Modo Foco ajudar a
reconhecer jogo na lista de Desconhecidos. Reconhecer não autoriza
fechar: desconhecido nasce desmarcado, e só fecha se você marcar e
confirmar a caixinha.

São 151.482 jogos e 137.625 executáveis únicos. O catálogo fica
fora do executável, baixa do site do projeto só com a sua
permissão, uma única vez, com cache em `%APPDATA%\ModoFoco` e
conferência SHA-256, e não baixa durante o foco. Sem catálogo, o
jogo ainda pode aparecer em Desconhecidos por outros sinais, como
a pasta e a janela — desmarcado do mesmo jeito.

Nome de jogo é marca de quem o fez. O Modo Foco não tem afiliação
com as editoras dos jogos listados. Se alguma editora pedir a
retirada de um nome, o caminho é tirar a linha do catálogo e
republicar o lote.
