//! Dados extraidos do Python publicado v1.14.0.43 (fonte da verdade).

/// Versao embutida: o robo de release injeta a de quatro numeros
/// (2.0.0.BUILD) em MODO_FOCO_VERSAO ao compilar. Sem isso o
/// executavel da release se diz 2.0.0.0 e a atualizacao oferece
/// a si mesma para sempre (visto na v2.0.0.1, 29/12).
pub const VERSION: &str = match option_env!("MODO_FOCO_VERSAO") {
    Some(versao) => versao,
    None => "2.1.0.0",
};

pub const SITE_MODO_FOCO: &str = "https://developer-freitas.github.io/Modo-Foco/";

pub const PROTECTED: &[&str] = &["applicationframehost.exe", "atieclxx.exe", "atiesrxx.exe", "audiodg.exe", "beservice.exe", "conhost.exe", "csrss.exe", "ctfmon.exe", "dwm.exe", "eaanticheat.gameservice.exe", "eaanticheat.gameservicelauncher.exe", "easyanticheat.exe", "easyanticheat_eos.exe", "explorer.exe", "fontdrvhost.exe", "lsass.exe", "msmpeng.exe", "nahimicservice.exe", "nissrv.exe", "registry", "rtkauduservice64.exe", "runtimebroker.exe", "securityhealthservice.exe", "services.exe", "sgrmbroker.exe", "shellexperiencehost.exe", "sihost.exe", "smss.exe", "spoolsv.exe", "startmenuexperiencehost.exe", "svchost.exe", "system", "taskhostw.exe", "vgc.exe", "vgk.exe", "wininit.exe", "winlogon.exe", "wmiprvse.exe", "lsaiso.exe", "memory compression", "secure system", "wlanext.exe", "unsecapp.exe", "dashost.exe", "aggregatorhost.exe", "mmsserve.exe", "avgui.exe", "aswengsrv.exe", "avastui.exe", "avastsvc.exe", "avgsvc.exe", "avgidsagent.exe", "aswidsagent.exe", "onedrive.sync.service.exe", "idle", "vmmem", "vmmemwsl", "wudfhost.exe", "trustedinstaller.exe", "tiworker.exe", "searchindexer.exe", "searchprotocolhost.exe", "searchfilterhost.exe", "dllhost.exe", "backgroundtaskhost.exe", "smartscreen.exe", "consent.exe", "logonui.exe", "userinit.exe", "credentialuibroker.exe", "mpdefendercoreservice.exe", "pnkbstra.exe", "pnkbstrb.exe", "faceit.exe", "faceitservice.exe", "faceitclient.exe", "textinputhost.exe", "shellhost.exe", "lockapp.exe", "dataexchangehost.exe", "useroobebroker.exe", "chxsmartscreen.exe", "systemsettings.exe", "modofoco.exe", "narrator.exe", "nvda.exe", "jaws.exe", "magnify.exe", "osk.exe", "hasplms.exe", "codemeter.exe", "lmgrd.exe", "nvcontainer.exe", "nvdisplay.container.exe", "igfxcuiservice.exe", "intelcphdcpsvc.exe", "utilman.exe", "atbroker.exe", "voiceaccess.exe", "livecaptions.exe", "zoomtext.exe", "zt.exe", "dragon.exe", "natspeak.exe", "sppsvc.exe", "osppsvc.exe", "adsklicensingservice.exe", "adskidentitymanager.exe", "avp.exe", "avpui.exe", "bdagent.exe", "vsserv.exe", "bdservicehost.exe", "ekrn.exe", "egui.exe", "mbam.exe", "mbamservice.exe", "mbamtray.exe", "ccsvchst.exe", "ns.exe", "n360.exe", "mcshield.exe", "mfevtps.exe", "mfemms.exe", "savservice.exe", "sophoshealth.exe", "ntrtscan.exe", "tmntsrv.exe", "psanhost.exe", "avguard.exe", "avgnt.exe", "cmdagent.exe", "cis.exe", "wrsa.exe", "fshoster64.exe", "fsav32.exe"];

/// Serviço em segundo plano de launcher (etapas 17 e 18, decisão
/// de Josué): nunca fecha nem aparece para fechar, porque fechar
/// quebra o launcher inteiro. Não é protegido comum: pode tomar
/// teto do limitador de CPU e nível na aba Prioridade. A janela
/// do launcher continua fechável normalmente.
pub const SERVICOS_LAUNCHER_NAO_FECHAR: &[(&str, &str)] = &[
    ("eabackgroundservice.exe", "EA Background Service"),
    ("originwebhelperservice.exe", "Origin Web Helper Service"),
    ("steamservice.exe", "Steam Client Service"),
    ("epicgamesupdater.exe", "Epic Games Updater"),
    ("epiconlineserviceshost.exe", "Epic Online Services Host"),
    ("uplayservice.exe", "Ubisoft Connect Service"),
    ("upcelevationservice.exe", "Ubisoft Elevation Service"),
    ("galaxyclientservice.exe", "GOG Galaxy Client Service"),
    ("galaxycommunication.exe", "GOG Galaxy Communication"),
    ("gamingservices.exe", "Microsoft Gaming Services"),
    ("gamingservicesnet.exe", "Microsoft Gaming Services Net"),
    ("xboxappservices.exe", "Xbox App Services"),
    ("gameinputsvc.exe", "GameInput Service"),
    ("gameinputredistservice.exe", "GameInput Redist Service"),
];

pub const CLOSEABLE: &[&str] = &["adobe desktop service.exe", "arduino ide.exe", "bf4.exe", "bf4x86.exe", "bluestacks.exe", "bluestacksservices.exe", "brave.exe", "browser_assistant.exe", "ccxprocess.exe", "chatgpt.exe", "chime.exe", "chrome.exe", "ciscowebexstart.exe", "claude.exe", "code.exe", "codeblocks.exe", "codex-computer-use-swift.exe", "codex.exe", "copilot.exe", "coresync.exe", "creative cloud.exe", "cursor.exe", "dialpad.exe", "discord.exe", "discordcanary.exe", "discordptb.exe", "draw.io.exe", "ea app.exe", "eacefsubprocess.exe", "eadesktop.exe", "eclipse.exe", "edge.exe", "element.exe", "epicgameslauncher.exe", "epicwebhelper.exe", "excel.exe", "ferdium.exe", "figma.exe", "figma_agent.exe", "firefox.exe", "fl64.exe", "franz.exe", "gateway.exe", "gatewaysystray.exe", "genshinimpact.exe", "gimp-3.0.exe", "githubdesktop.exe", "gotomeeting.exe", "guilded.exe", "hd-player.exe", "idman.exe", "jitsi meet.exe", "kakaotalk.exe", "keyshot.exe", "leagueclient.exe", "line.exe", "mattermost.exe", "messenger.exe", "ms-teams.exe", "msedge.exe", "mumble.exe", "muse.chromehost.exe", "muse.exe", "muse.root.exe", "mvserver.exe", "notion.exe", "obsidian.exe", "olk.exe", "opera.exe", "opera_gx.exe", "outlook.exe", "pgadmin4.exe", "photoshop.exe", "pidgin.exe", "postman agent.exe", "postman.exe", "powerpnt.exe", "qbittorrent.exe", "qq.exe", "rambox.exe", "ringcentral.exe", "riotclientservices.exe", "robloxplayerbeta.exe", "rocketchat.exe", "signal.exe", "skype.exe", "slack.exe", "solid edge.exe", "spotify.exe", "steam.exe", "steamwebhelper.exe", "studio64.exe", "teams.exe", "teamspeak.exe", "telegram.exe", "trillian.exe", "ts3client_win32.exe", "ts3client_win64.exe", "unity hub.exe", "viber.exe", "vlc.exe", "webex.exe", "webexhost.exe", "wechat.exe", "whatsapp.exe", "whatsapp.root.exe", "winword.exe", "wire.exe", "zoom.exe", "zulip.exe", "crossdeviceresume.exe", "crossdeviceservice.exe", "edgegameassist.exe", "filecoauth.exe", "microsoftstartfeedprovider.exe", "snippingtool.exe", "widgetboard.exe", "widgetservice.exe", "jarvispalmas.exe", "snap.exe", "python.exe", "pythonw.exe", "py.exe", "pyw.exe", "radeonsoftware.exe", "amdow.exe"];

/// Camada 2 (etapa 10): pode fechar, mas com aviso forte na
/// confirmação de ativação e caixinha "entendi" uma vez por
/// ativação. Dano invisível ou caro: banco, sincronização, VPN,
/// senha, Docker/VM, live e runtime de automação (decisão de
/// Josué: continua fechável, com a linha de risco).
pub const AVISO_FORTE: &[(&str, &str)] = &[
    ("codesyscontrol.exe", "runtime de automação: fechar para o programa de controle que estiver rodando"),
    ("codesyscontrolwin.exe", "runtime de automação: fechar para o programa de controle que estiver rodando"),
    ("modbusdrv.exe", "driver de automação: fechar para a comunicação de controle que estiver rodando"),
    ("postgres.exe", "banco de dados: fechar derruba quem está conectado e desfaz o que estava no meio"),
    ("mysqld.exe", "banco de dados: fechar derruba quem está conectado e desfaz o que estava no meio"),
    ("sqlservr.exe", "banco de dados: fechar derruba quem está conectado e desfaz o que estava no meio"),
    ("mongod.exe", "banco de dados: fechar derruba quem está conectado e desfaz o que estava no meio"),
    ("redis-server.exe", "banco de dados: fechar derruba quem está conectado e pode perder o que estava só na memória"),
    ("docker desktop.exe", "fechar derruba todos os contêineres de uma vez"),
    ("com.docker.backend.exe", "fechar derruba todos os contêineres de uma vez"),
    ("onedrive.exe", "sincronização: pode haver arquivo recém-salvo ainda não enviado"),
    ("dropbox.exe", "sincronização: pode haver arquivo recém-salvo ainda não enviado"),
    ("googledrivefs.exe", "sincronização: pode haver arquivo recém-salvo ainda não enviado"),
    ("icloudservices.exe", "sincronização: pode haver arquivo recém-salvo ainda não enviado"),
    ("wireguard.exe", "VPN: fechar pode expor sua conexão real sem avisar"),
    ("openvpn.exe", "VPN: fechar pode expor sua conexão real sem avisar"),
    ("openvpn-gui.exe", "VPN: fechar pode expor sua conexão real sem avisar"),
    ("nordvpn.exe", "VPN: fechar pode expor sua conexão real sem avisar"),
    ("mullvad vpn.exe", "VPN: fechar pode expor sua conexão real sem avisar"),
    ("protonvpn.exe", "VPN: fechar pode expor sua conexão real sem avisar"),
    ("1password.exe", "gerenciador de senha: fechar tranca o cofre e quebra o preenchimento no navegador"),
    ("bitwarden.exe", "gerenciador de senha: fechar tranca o cofre e quebra o preenchimento no navegador"),
    ("keepassxc.exe", "gerenciador de senha: fechar tranca o cofre e quebra o preenchimento no navegador"),
    ("obs64.exe", "transmissão/gravação: fechar no meio derruba a live ou perde a gravação"),
    ("virtualbox.exe", "máquina virtual: fechar mata o sistema convidado sem desligar direito"),
    ("vmware.exe", "máquina virtual: fechar mata o sistema convidado sem desligar direito"),
    ("vmware-vmx.exe", "máquina virtual: fechar mata o sistema convidado sem desligar direito"),
    ("codesys.exe", "ambiente de automação: fechar pode perder o projeto de controle não salvo"),
    ("obs32.exe", "transmissão/gravação: fechar no meio derruba a live ou perde a gravação"),
    ("streamlabs obs.exe", "transmissão/gravação: fechar no meio derruba a live ou perde a gravação"),
    ("streamlabs desktop.exe", "transmissão/gravação: fechar no meio derruba a live ou perde a gravação"),
    ("dockerd.exe", "fechar derruba todos os contêineres de uma vez"),
    ("mariadbd.exe", "banco de dados: fechar derruba quem está conectado e desfaz o que estava no meio"),
    ("nextcloud.exe", "sincronização: pode haver arquivo recém-salvo ainda não enviado"),
    ("syncthing.exe", "sincronização: pode haver arquivo recém-salvo ainda não enviado"),
    ("tailscaled.exe", "VPN: fechar pode expor sua conexão real sem avisar"),
    ("tailscale-ipn.exe", "VPN: fechar pode expor sua conexão real sem avisar"),
    ("zerotier-one_x64.exe", "VPN: fechar pode expor sua conexão real sem avisar"),
    ("zerotier-one.exe", "VPN: fechar pode expor sua conexão real sem avisar"),
    ("dashlane.exe", "gerenciador de senha: fechar tranca o cofre e quebra o preenchimento no navegador"),
    ("keeperpasswordmanager.exe", "gerenciador de senha: fechar tranca o cofre e quebra o preenchimento no navegador"),
    ("keeper.exe", "gerenciador de senha: fechar tranca o cofre e quebra o preenchimento no navegador"),
];

/// Renascentes: o Windows recria em segundos; fechar não libera
/// nada e só faz a válvula atirar. Nem aparecem para fechar —
/// não por perigo, porque fechar não adianta.
pub const NAO_OFERECER: &[&str] = &["searchhost.exe", "securityhealthsystray.exe"];

pub const GAME_EXES: &[&str] = &["bf4.exe", "bf4x86.exe", "genshinimpact.exe", "leagueclient.exe", "robloxplayerbeta.exe"];

pub const GENERIC_FOLDERS: &[&str] = &["appdata", "common files", "local", "microsoft", "program files", "program files (x86)", "programdata", "roaming", "system32", "syswow64", "temp", "tmp", "users", "windows", "downloads", "desktop", "documents", "documentos", "pictures", "imagens", "music", "musica", "videos", "public", "onedrive", "home"];

/// Superfícies opcionais que comem RAM sem serem necessárias ao PC:
/// Widgets, feed de notícias, Game Assist, coautoria de documentos,
/// Cross Device e Ferramenta de Captura. Fora do perfil, fecham na
/// ativação e na vigilância; dentro do perfil, ficam.
pub const FUNDO_OPCIONAL: &[&str] = &["chatgpt.exe", "claude.exe", "codex.exe", "codex-computer-use-swift.exe", "crossdeviceresume.exe", "crossdeviceservice.exe", "edgegameassist.exe", "filecoauth.exe", "microsoftstartfeedprovider.exe", "snippingtool.exe", "widgetboard.exe", "widgetservice.exe"];

/// Fundo de verdade, sem tela própria: relançar não abre janela
/// nenhuma, então pode voltar escondido ao desativar o foco.
/// Lista fechada e curta de propósito: na dúvida entre fundo sem
/// tela e aplicativo de tela em segundo plano, não relança.
pub const FUNDO_SEM_TELA: &[&str] = &["jarvispalmas.exe", "snap.exe", "figma_agent.exe", "postman agent.exe", "ccxprocess.exe", "browser_assistant.exe", "gatewaysystray.exe", "eacefsubprocess.exe", "coresync.exe"];

pub const DEPENDENCIES: &[(&str, &[&str])] = &[
("bf4.exe", &["eadesktop.exe", "ea app.exe", "steam.exe", "steamwebhelper.exe"]),
("bf4x86.exe", &["eadesktop.exe", "ea app.exe", "steam.exe", "steamwebhelper.exe"]),
("steam.exe", &["steamwebhelper.exe"]),
("genshinimpact.exe", &["launcher.exe"]),
("leagueclient.exe", &["leagueclientux.exe", "leagueclientuxrender.exe", "riotclientservices.exe"]),
("league of legends.exe", &["leagueclient.exe", "leagueclientux.exe", "riotclientservices.exe"]),
("valorant.exe", &["riotclientservices.exe", "valorant-win64-shipping.exe"]),
("epicgameslauncher.exe", &["epicwebhelper.exe"]),
("battle.net.exe", &["battle.net helper.exe"]),
("discord.exe", &["discord.exe"]),
("whatsapp.root.exe", &["whatsapp.exe"]),
("winword.exe", &["filecoauth.exe"]),
("excel.exe", &["filecoauth.exe"]),
("powerpnt.exe", &["filecoauth.exe"]),
("outlook.exe", &["filecoauth.exe"]),
("olk.exe", &["filecoauth.exe"]),
("onedrive.exe", &["filecoauth.exe"]),
];

pub const DEFAULT_PROFILES: &[(&str, &[&str])] = &[
("Battlefield solo", &["bf4.exe", "bf4x86.exe", "eadesktop.exe", "ea app.exe", "steam.exe", "steamwebhelper.exe"]),
("Battlefield + WhatsApp", &["bf4.exe", "bf4x86.exe", "eadesktop.exe", "ea app.exe", "steam.exe", "steamwebhelper.exe", "whatsapp.exe", "whatsapp.root.exe"]),
("Estudo", &["code.exe", "chrome.exe"]),
];

pub const PRIORITY_LEVELS: &[(&str, u32)] = &[
("Tempo real", 0x100),
("Alta", 0x80),
("Acima do normal", 0x8000),
("Normal", 0x20),
("Abaixo do normal", 0x4000),
("Baixa", 0x40),
];

pub const TITULOS_EXPLICACOES: &[(&str, &str)] = &[
("foco_pode_rodar", "O que pode rodar"),
("config_reabrir", "Reabrir ao desativar"),
("config_aplicativo_fechar", "Quando o aplicativo fechar"),
("config_atualizacao", "Perguntas de atualização"),
("config_memoria_voltar", "Memória de quem voltar"),
("config_jogo_abrir", "Quando um jogo abrir"),
("config_icones_ocultos", "Ícones ocultos"),
("config_copias_antigas", "Cópias antigas na pasta"),
("config_desinstalar", "Desinstalar o Modo Foco"),
("config_limpar_dados", "Limpar perfis e configurações"),
("cpu_como_trabalha", "Como o limitador trabalha"),
("cpu_desligado_padrao", "Como ele nasce na instalação nova"),
("cpu_limite_aplicativo", "Limite por aplicativo"),
("cpu_quanto_nesta_maquina", "Quanto isso é nesta máquina"),
("cpu_ajuste_media", "Ajuste para a média ficar no limite"),
("cpu_esperar", "Esperar antes de limitar"),
("prioridade_aplicativos", "Prioridade dos aplicativos"),
("prioridade_perfis_ligados", "Perfis de foco ligados"),
("foco_compartilhar", "Compartilhar perfil"),
("prioridade_compartilhar", "Compartilhar perfil"),
("foco_vinculo_processo", "Abrir um aplicativo e oferecer o perfil"),
("valvula_como_trabalha", "Como a válvula trabalha"),
("valvula_erro_interno", "Erro interno repetido"),
("valvula_renascendo", "Aplicativo que abre de novo sem parar"),
("valvula_windows_recusando", "Windows recusando o limite"),
("valvula_cpu_propria", "O próprio Modo Foco pesando"),
("valvula_fechamento_fora", "Só fecha o que está autorizado"),
("valvula_registro", "O que a válvula já fez"),
("cpu_afinidade", "Núcleos só para o fundo"),
("cpu_prioridade_disco", "Fila do disco"),
("config_assistente", "Assistente inicial"),
];


/// Textos das explicações com setinha (chave -> texto), do Python.
pub const EXPLICACOES: &[(&str, &str)] = &[
("config_aplicativo_fechar", "Vale para qualquer aplicativo vinculado ao perfil em uso (aba Perfis, em Quando abrir um aplicativo), não só jogo conhecido. Ele fechou e ficou fechado por alguns segundos, o foco desliga sozinho e o que foi fechado reabre, se a opção de reabrir estiver ligada. Sem aplicativo vinculado a este perfil, nada desliga sozinho: o foco continua até você desativar."),
("config_assistente", "Mostra um cartão por aba, só com o que a tela não diz. Continuar avança, Pular esta aba pula a aba e Pular assistente encerra. Numa atualização, só aparece o que mudou."),
("config_atualizacao", "Desligada, ele só pergunta ao abrir. O tempo entre perguntas é escolhido abaixo. Na pergunta, “Não perguntar mais desta versão” vale para as perguntas com o aplicativo aberto; ao abrir, ele pergunta de novo uma vez."),
("config_copias_antigas", "Perfis e configurações moram na pasta de dados do usuário do Windows, fora da pasta do aplicativo, e atualizar não apaga perfil nenhum. Se ainda houver cópia antiga na pasta do aplicativo, este botão pergunta se quer mandar para a Lixeira. Sem cópia antiga, ele só avisa que a pasta já está limpa."),
("config_desinstalar", "Desinstala de verdade: remove peças internas, atalhos, perfis e configurações, mandando para a Lixeira, e o executável visível sai junto depois que o aplicativo fechar. Nada é apagado sem você confirmar, e perfil nunca sai em silêncio."),
("config_icones_ocultos", "Minimizar fica na barra de tarefas. Fechar no X vai para os ícones ocultos, perto do relógio, e o Modo Foco continua rodando. Duplo clique no ícone abre de volta; o botão direito tem Abrir, Configurações, Ativar ou Desativar foco e Fechar, que é sair de verdade. Dá para trocar esse jeito aqui."),
("config_jogo_abrir", "Desligado na instalação nova. Ligando, Battlefield, Genshin, Roblox ou League abriu, a confirmação de ativar aparece na hora. Atalho: Ctrl+Alt+F liga e desliga o foco de qualquer lugar."),
("config_limpar_dados", "Apaga só perfis e configurações, mandando para a Lixeira, e deixa o Modo Foco como novo, igual à primeira abertura. O aplicativo continua instalado, com peças e atalhos no lugar. Nada é apagado sem você confirmar."),
("config_memoria_voltar", "Na instalação nova nasce em 1 MB: conhecido fora do perfil que reabrir durante o foco usando mais memória que o valor escolhido fecha de novo, quantas vezes voltar. Em Desligado, esta opção não fecha ninguém de novo. Cuidado: aplicativo que o Windows reabre sozinho pode ficar fechando e voltando, gastando processador e perdendo trabalho não salvo; se acontecer, desligue esta opção ou ponha o aplicativo no perfil. Desconhecido que você não marcou e parte interna do Windows nunca são tocados; desconhecido que você marcou para fechar fecha igual ao conhecido."),
("config_reabrir", "Desligado na instalação nova. Ligando, reabre o que o foco fechou do jeito que estava: com janela quem tinha janela, sem janela quem estava em segundo plano. Reabre o aplicativo, não a sessão: aba, documento ou conversa como estavam não voltam. Só vale mudar antes de ativar o foco; desligada, ele nem anota o que estava aberto. Ajudante, atualizador e peça interna fecham igual, mas só voltam com o aplicativo principal. Quem fechou sem caminho conhecido não reabre. Os dois casos ficam no registro."),
("cpu_afinidade", "Aplicativo de fundo fora do perfil fica só nos núcleos escolhidos durante o foco; os outros ficam livres para o jogo. Não fecha nada nem limita velocidade. Na instalação nova nasce ligado, com o fundo em 1 núcleo. Tudo volta ao desativar, e funciona mesmo com o limitador desligado. Quem está no perfil e parte do Windows nunca são tocados."),
("cpu_ajuste_media", "O limite enviado é um pouco menor que o escolhido, para a média ficar no limite escolhido. Em medições bem curtas o uso pode passar um pouco, mas a média fica nele."),
("cpu_como_trabalha", "Durante o foco, aplicativo fora do perfil que passar do limite pelo tempo escolhido fica segurado nesse limite. Quem está no perfil nunca é limitado. Parte interna do Windows e serviço comum nunca são tocados; serviço de launcher não fecha, mas pode tomar teto. Sem aviso na tela: a lista abaixo mostra quem foi limitado até desativar o foco."),
("cpu_desligado_padrao", "Na instalação nova: limitador ligado em 1% esperando 1 segundo, fechar de novo quem voltar usando mais de 1 MB, fundo em 1 núcleo, prioridade de disco ligada, válvula ligada em 10%, reabrir desligado, oferecer foco ao abrir jogo desligado e minimizar para os ícones ocultos desligado. Mudar qualquer coisa salva sozinho na hora."),
("cpu_esperar", "É o tempo que o aplicativo precisa ficar acima do limite antes de ser segurado. Zero limita assim que passar do limite. Para liberar, o uso precisa acalmar abaixo de 90% do limite por alguns segundos."),
("cpu_limite_aplicativo", "O limite vale para o aplicativo somado com os ajudantes dele, em porcentagem da CPU inteira. Cópias abertas do mesmo programa têm limite próprio, cada uma o seu."),
("cpu_prioridade_disco", "Quando o jogo carrega e outro aplicativo usa o disco ao mesmo tempo, os dois esperam na fila. Com isto ligado, o fundo espera um pouco mais e o jogo passa na frente. Na instalação nova nasce ligado. Tudo volta ao desativar, e funciona mesmo com o limitador desligado."),
("cpu_quanto_nesta_maquina", "O limite é porcentagem da CPU inteira desta máquina: meio núcleo, um núcleo e dois núcleos são convertidos para essa porcentagem conforme os núcleos daqui."),
("foco_compartilhar", "Exportar e importar fica na aba Perfis: marque os perfis e exporte os selecionados num arquivo só, ou faça backup de tudo. Importar mostra uma prévia antes, com aviso se o arquivo desligar a válvula ou puser aplicativo em Tempo real; nome repetido entra como (1), sem sobrescrever o seu, salvo se você escolher substituir na prévia. No perfil de foco só entra aplicativo conhecido; prioridade pode levar aplicativo que você marcou e WebView2 por dono, vínculo de aplicativo e ajustes de CPU e de configuração entram junto. Se um perfil do arquivo estiver errado, o arquivo inteiro é recusado com o motivo e nada seu é mexido."),
("foco_pode_rodar", "Conhecidos: marque o que pode rodar. Desconhecidos: marque o que quer fechar. Não sei o que são nem se são seguros. Marque só o que você conhece. Desconhecido nasce desmarcado e a marcação vale só para aquela ativação. Ajudante de aplicativo marcado vem junto. Parte interna do Windows, serviço, licença, antivírus e anticheat nunca fecham nem aparecem. Banco, sincronização, VPN, senha, Docker, OBS e automação (CODESYS/Modbus) podem fechar, mas a confirmação mostra o risco e pede para confirmar que você entendeu. Ao ativar, ele pede para fechar, espera um pouco para salvar e encerra mesmo com a pergunta de salvar aberta."),
("foco_vinculo_processo", "Na aba Perfis, em Quando abrir um aplicativo, escreva o nome do aplicativo ou do jogo (ex.: bf4.exe, Assetto Corsa) e vincule a um perfil. Quando ele abrir com o Modo Foco aberto, ele pergunta qual perfil usar, toda vez, e dá para escolher também o perfil de prioridade. Nada ativa sozinho sem você aceitar. Exportar o perfil leva o vínculo junto, e com a opção ligada nas Configurações, fechar o aplicativo vinculado desativa o foco sozinho."),
("prioridade_aplicativos", "Marque os que quer ajustar, escolha o nível de cada um e clique em Aplicar agora aos marcados. Desconhecido nasce desmarcado. O nível é reaplicado a cada 30 segundos só durante o foco. Tempo real pode travar o PC."),
("prioridade_compartilhar", "Exportar e importar fica na aba Perfis, junto dos perfis de foco, de CPU e de configuração. Importar mostra uma prévia antes, com aviso se o arquivo puser aplicativo em Tempo real; nome repetido entra como (1), sem sobrescrever o seu, salvo se você escolher substituir na prévia."),
("prioridade_perfis_ligados", "Usar este perfil de prioridade junto com estes perfis de foco (pode marcar vários):"),
("valvula_como_trabalha", "Ligada é o padrão. Se der problema, ela ignora o que ia dar errado, continua rodando e deixa o aviso na aba Foco para você ver depois. Nada desliga e nenhum aviso rouba sua tela. Só se o mesmo problema se repetir em 10 episódios ela desliga a parte com problema e avisa. Exceção: o próprio Modo Foco pesando desliga o foco na hora, como explicado abaixo. Desligada por você, ela não conta nem desliga nada — mas desconhecido que você não marcou continua sem fechar."),
("valvula_cpu_propria", "Ligou o foco, espera 1 minuto e verifica por 30 segundos se o próprio Modo Foco passa do limite. Passando do limite por 10 segundos somados nessa janela (a cada segundo, são 10 verificações), desliga o foco na hora e avisa. O limite nasce em 10% da CPU inteira e dá para mudar de 1% a 50%."),
("valvula_erro_interno", "O mesmo erro interno 5 vezes em 120 segundos, impedindo o trabalho, é um episódio: ignorado e registrado, sem desligar nada. Chegando a 10 episódios assim, desliga a parte com problema: o limitador, se o erro for dele; o fundo, se for dos núcleos e do disco; o foco inteiro, se for o resto. Erro isolado só fica registrado."),
("valvula_fechamento_fora", "Antes de fechar qualquer coisa, ele confere se pode: conhecido fora do perfil, ou desconhecido que você marcou para fechar. Fora disso, não fecha, continua o resto e o aviso fica na aba Foco mostrando qual aplicativo era. Só na décima tentativa do mesmo nome desliga tudo e avisa. Desconhecido não marcado nunca fecha, mesmo com a válvula desligada: desligada ela só não conta nem desliga nada."),
("valvula_registro", "Tudo que ela ignorou e o que ela desligou fica registrado aqui, com o motivo e a contagem. O aviso também aparece ao desativar o foco ou reabrir o aplicativo."),
("valvula_renascendo", "Aplicativo que fecha e volta com o mesmo nome 5 vezes em 120 segundos é um episódio: ignorado e registrado. Repetindo até 10 episódios, ele desiste de fechar esse aplicativo nesta ativação, sem brigar sem parar. Limitar continua valendo."),
("valvula_windows_recusando", "Uma recusa isolada do Windows é normal e o motivo aparece na lista do limitador. Recusa em mais da metade dos aplicativos de uma vez é um episódio: ignorada e registrada; repetindo até 10 episódios, desliga só o limitador e avisa depois."),
];

pub const WEBVIEW_OWNER_NAMES: &[(&str, &str)] = &[
("muse.exe", "Muse"),
("muse.root.exe", "Muse"),
("claude.exe", "Muse"),
("ms-teams.exe", "Teams"),
("teams.exe", "Teams"),
("outlook.exe", "Outlook"),
("olk.exe", "Outlook"),
("whatsapp.exe", "WhatsApp"),
("whatsapp.root.exe", "WhatsApp"),
("discord.exe", "Discord"),
("spotify.exe", "Spotify"),
("notion.exe", "Notion"),
("obsidian.exe", "Obsidian"),
("chatgpt.exe", "ChatGPT"),
("copilot.exe", "Copilot"),
("msedge.exe", "Edge"),
("searchhost.exe", "Pesquisa do Windows"),
];

pub const WEBVIEW_OWNER_ALIASES: &[(&str, &str)] = &[
("msteams.exe", "ms-teams.exe"),
("teams.exe", "ms-teams.exe"),
];

pub const WEBVIEW_DATA_DIR_TOKENS: &[(&str, &[&str])] = &[
("muse.exe", &["muse"]),
("muse.root.exe", &["muse"]),
("claude.exe", &["claude"]),
("ms-teams.exe", &["msteams", "teams"]),
("outlook.exe", &["outlook"]),
("olk.exe", &["outlook"]),
("whatsapp.exe", &["whatsapp"]),
("whatsapp.root.exe", &["whatsapp"]),
("discord.exe", &["discord"]),
("spotify.exe", &["spotify"]),
("notion.exe", &["notion"]),
("obsidian.exe", &["obsidian"]),
("chatgpt.exe", &["chatgpt"]),
("copilot.exe", &["copilot"]),
];

pub const NOVIDADES: &[(&str, &[(&str, &str)])] = &[
("v2.1", &[("CPU e memória", "CPU é porcentagem da CPU inteira. Memória é a privada de cada aplicativo, sem somar a parte compartilhada com outros programas."), ("Serviço de launcher não fecha, mas limita", "Serviço em segundo plano de launcher (EA, Steam, Epic, Ubisoft, GOG e Xbox) nunca fecha nem aparece para fechar, porque fechar quebra o launcher inteiro. Ele pode tomar teto do limitador e nível na Prioridade. A janela do launcher fecha normalmente."), ("Salvar automático", "Marcação, prioridade, configuração, vínculo e conexão salvam sozinhos na hora, no mesmo perfil. Se não der para gravar, ele avisa na tela em vez de fingir que salvou."), ("Confirmação exata e restauração conferida", "A lista que você confirma é exatamente a que fecha: aplicativo que abrir durante a confirmação fica aberto. Ao desativar ou sair, tudo que mudou volta, conferido um por um; se algo não voltar, ele avisa e mantém o estado para tentar de novo. Só a barra de tarefas, se o Windows recusar voltar, não prende a desativação: ele desativa, avisa e diz onde conferir."), ("Atualização conferida e catálogo de jogos", "Atualizar só aceita a versão oficial, conferida antes de trocar. O catálogo de jogos baixa só com a sua permissão, em lote semanal no máximo, é conferido antes de usar e não baixa durante o foco nem com jogo aberto. Backup de tudo leva configurações, vínculos e seleções junto."), ("Perfis e Conexões", "Perfis reúne foco, prioridade, CPU e configuração, com exportar, importar, backup, agrupar e duplicar. Conexões mostra o que ativa junto com cada perfil."), ("Conhecidos, desconhecidos e limpeza de fundo", "A lista separa conhecidos de desconhecidos, que nascem desmarcados: marque só o que você conhece. Widgets, feed, Game Assist, captura, coautoria e WebView2 sem dono ou de dono fora do perfil fecham na limpeza de fundo; dono dentro do perfil mantém o dele.")]),
("v2.0", &[("Mesmo Modo Foco, mais leve", "Mesmo comportamento, mesmos perfis e configurações, bem mais leve na memória e no processador. Nada muda no seu jeito de usar.")]),
("v1.14", &[("Válvula de escape", "Aba própria, ligada por padrão. Se algo der problema, ela ignora o que ia dar errado, registra e avisa depois, sem roubar sua tela. Só no décimo episódio do mesmo problema ela desliga a parte com problema."), ("Aplicativo vinculado ao perfil", "Vincule um aplicativo a um perfil: quando ele abrir com o Modo Foco aberto, ele oferece o perfil vinculado, perguntando toda vez, com a prioridade ligada já marcada junto."), ("Núcleos e disco do fundo", "Na aba Limitador de CPU, duas opções novas, na época desligadas por padrão: mandar o fundo para poucos núcleos, você escolhe quantos, e baixar a prioridade de disco dele. Valem só durante o foco e restauram ao desativar."), ("Assistente dentro da janela", "Na primeira abertura, um cartão dentro do próprio Modo Foco explica cada coisa, aba por aba. Continuar avança e Pular esta aba pula a aba inteira. Atualização mostra só o que chegou de novo.")]),
];

pub struct EtapaAssistente { pub chave: &'static str, pub aba: &'static str, pub desde: &'static str, pub titulo: &'static str, pub texto: &'static str }

pub const ETAPAS_ASSISTENTE: &[EtapaAssistente] = &[
EtapaAssistente { chave: "foco_conhecidos_desconhecidos", aba: "Foco", desde: "2.1.0.0", titulo: "Marque o que pode rodar", texto: "Em Conhecidos, marque o que pode continuar aberto: o resto fecha ao ativar, pedindo para salvar antes. Em Desconhecidos, marque só o que quer fechar: não sei o que são nem se são seguros, então marque só o que você conhece. Ajudante vem junto com o aplicativo principal. O botão ATIVAR FOCO confirma a lista antes de fechar qualquer coisa; Ctrl+Alt+F liga e desliga de qualquer lugar." },
EtapaAssistente { chave: "perfis_tela", aba: "Perfis", desde: "2.1.0.0", titulo: "Todos os perfis num lugar só", texto: "Aqui ficam os perfis de foco, prioridade, CPU e configuração. Dá para agrupar, duplicar, exportar, fazer backup e importar com prévia; nome repetido entra como (1), sem sobrescrever o seu, salvo se você escolher substituir na prévia. É aqui também que você vincula um aplicativo a um perfil, para ele oferecer o perfil quando abrir, perguntando toda vez." },
EtapaAssistente { chave: "conexoes", aba: "Conexões", desde: "2.1.0.0", titulo: "O que ativa junto", texto: "Aqui você vê e muda qual perfil de prioridade, de CPU e de configuração entra junto quando um perfil de foco ativa. Mudou, salvou sozinho na hora." },
EtapaAssistente { chave: "prioridade_lista", aba: "Prioridade", desde: "1.0.0.0", titulo: "Quem passa na frente", texto: "Marque quem passa na frente na fila do processador, escolha o nível e clique em Aplicar agora aos marcados. Desconhecido nasce desmarcado. O nível vale durante o foco e é reaplicado a cada 30 segundos. Tempo real pode travar o PC." },
EtapaAssistente { chave: "limitador_ligar", aba: "Limitador de CPU", desde: "1.11.0.0", titulo: "Segurar quem come o processador", texto: "Durante o foco, aplicativo fora do perfil que passar do limite fica segurado nele, em silêncio e sem fechar nada. O limite é porcentagem da CPU inteira, somando os ajudantes. Quem está no perfil nunca é limitado. Aqui também ficam os núcleos e a fila do disco do fundo; tudo volta ao desativar." },
EtapaAssistente { chave: "valvula_ligar", aba: "Válvula de escape", desde: "1.14.0.0", titulo: "Sua rede de segurança", texto: "Se der problema, ela ignora o que ia dar errado, continua rodando e deixa o aviso para você ver depois, sem roubar sua tela. Só se o mesmo problema se repetir em 10 episódios ela desliga a parte com problema e avisa. Desconhecido que você não marcou nunca fecha, mesmo com a válvula desligada." },
EtapaAssistente { chave: "config_geral", aba: "Configurações", desde: "1.0.0.0", titulo: "Seu jeito de usar", texto: "Tudo aqui salva sozinho na hora. Reabrir ao desativar e oferecer foco ao abrir jogo nascem desligados. Atualização sempre pede sua permissão. Limpar perfis e configurações e Desinstalar são separados, cada um com sua confirmação, e nenhum apaga nada com o foco ativo." },
EtapaAssistente { chave: "novidades_versoes", aba: "Novidades", desde: "1.12.0.0", titulo: "O que mudou", texto: "Aqui fica, curtinho, o que mudou nas últimas versões. Embaixo, Abrir o site do Modo Foco — histórico completo de versões leva às versões antigas." },
EtapaAssistente { chave: "ajuda", aba: "Ajuda", desde: "1.0.0.0", titulo: "Ajuda, sem pressa", texto: "A aba Ajuda explica tudo com calma, quando você quiser reler. Bom jogo, e que nada roube sua partida." },
];

pub const HELP_TEXT: &str = r#"COMO USAR

1. Escolha o perfil no topo: Battlefield solo, Battlefield + WhatsApp ou Estudo.
2. Em Conhecidos, marque o que pode rodar. Em Desconhecidos, marque o que quer fechar.
3. Clique em ATIVAR FOCO e confirme a lista do que vai fechar. A lista confirmada é exatamente a que fecha: aplicativo que abrir durante a confirmação fica aberto.
4. Para voltar ao normal, clique no mesmo botão: DESATIVAR FOCO.

Marcação, prioridade, configuração, vínculo e conexão salvam sozinhos na hora, no mesmo perfil. Se não der para gravar, ele avisa na tela em vez de fingir que salvou.

CPU é porcentagem da CPU inteira. Memória é a privada de cada aplicativo, sem somar a parte compartilhada com outros programas.

COMO ELE NASCE NA INSTALAÇÃO NOVA

Limitador de CPU ligado em 1% esperando 1 segundo, fechar de novo quem voltar usando mais de 1 MB, fundo em 1 núcleo, prioridade de disco ligada, válvula ligada com limite de 10% para o próprio Modo Foco, reabrir ao desativar desligado, oferecer foco ao abrir jogo desligado e minimizar para os ícones ocultos desligado.

PERFIS E CONEXÕES

Aba Perfis: todos os perfis num lugar só — foco, prioridade, CPU e configuração. Marque para exportar os selecionados num arquivo só, faça backup de tudo ou importe com prévia; nome repetido entra como (1), sem sobrescrever, salvo se você escolher substituir na prévia. A prévia avisa se o arquivo desligar a válvula ou puser aplicativo em Tempo real. Botão direito num perfil abre Detalhes, Duplicar, Renomear, Exportar este perfil e Excluir. No perfil de foco só entra aplicativo conhecido; prioridade pode levar aplicativo que você marcou e WebView2 por dono, vínculo e ajustes entram junto. Se um perfil do arquivo estiver errado, o arquivo inteiro é recusado com o motivo, sem mexer nos seus perfis. É na aba Perfis, em "Quando abrir um aplicativo", que você vincula um aplicativo ou jogo a um perfil: quando ele abrir, o Modo Foco pergunta toda vez qual perfil usar, e nada ativa sem você aceitar.

Aba Conexões: qual perfil de prioridade, de CPU e de configuração entra junto quando um perfil de foco ativa. Ligar e desligar salva sozinho. Excluir perfil não deixa ligação morta.

Onde ficam os dados: perfis, prioridades, configurações e estado moram em %APPDATA%\ModoFoco, fora da pasta do aplicativo. Na pasta visível fica só o ModoFoco.exe. Atualizar não apaga perfil nenhum.

Perfis que já vêm prontos:

- Battlefield solo: só o Battlefield 4, o EA app e a Steam rodam. Todo o resto fecha.
- Battlefield + WhatsApp: o mesmo do solo, mas o WhatsApp fica aberto junto.
- Estudo: só o VS Code e o Chrome rodam.

SEGURANÇA

- Nunca fecha nem aparece para fechar: parte interna do Windows, serviço, driver, licença, antivírus, anticheat, acessibilidade e serviço em segundo plano de launcher (EA, Steam, Epic, Ubisoft, GOG e Xbox), porque fechar o serviço quebra o launcher inteiro. O serviço de launcher pode ser limitado e priorizado; a janela do launcher fecha normalmente. A Pesquisa do Windows também não aparece, porque volta em segundos e fechar não libera nada.
- Conhecidos — marque o que pode rodar: navegador, Steam, Epic, Discord, WhatsApp, VS Code, ChatGPT, BlueStacks e parecidos. Fora do perfil, fecham depois da sua confirmação.
- Desconhecidos — marque o que quer fechar. Não sei o que são nem se são seguros. Marque só o que você conhece. Nascem desmarcados, só fecha o que você marcar e a marcação vale só para aquela ativação.
- Aviso forte: banco de dados, sincronização, VPN, gerenciador de senha, Docker, máquina virtual, OBS e automação (CODESYS, Modbus) podem fechar, mas a confirmação mostra o risco e pede para confirmar que você entendeu.
- Ao ativar, ele pede para cada aplicativo fechar e espera um pouco para você salvar. Passado esse tempo, encerra mesmo se a pergunta de salvar ainda estiver aberta: salve antes de ativar, ou ponha no perfil o que não pode fechar. O registro mostra o que fechou.

DESEMPENHO

Ao ativar: energia em desempenho máximo, prioridade alta no que ficou rodando, barra de tarefas quieta, limitador, núcleos e disco do fundo conforme suas configurações. Ao desativar, tudo volta ao que era, conferido um por um; se algo não voltar, ele avisa e mantém o estado para tentar de novo. Só a barra de tarefas, se o Windows recusar voltar, não prende a desativação: ele desativa, avisa e diz onde conferir.

ABA PRIORIDADE

Marque o aplicativo, escolha o nível (Tempo real, Alta, Acima do normal, Normal, Abaixo do normal ou Baixa) e clique em Aplicar agora aos marcados. Desconhecido nasce desmarcado. Marcação e nível salvam sozinhos no perfil e são reaplicados a cada 30 segundos só durante o foco. Tempo real pode travar o PC.

CATÁLOGO DE JOGOS

O catálogo ajuda a reconhecer jogos nos Desconhecidos. Ele baixa só com a sua permissão, em lote semanal no máximo, é conferido antes de usar e não baixa durante o foco nem com jogo aberto. Sem catálogo, o jogo ainda pode aparecer nos Desconhecidos por outros sinais, como a janela, a pasta ou quem lançou; reconhecer não autoriza fechar: só fecha o que você marcar.

LIMPEZA DE FUNDO E WEBVIEW2

Alguns programas mostram página da internet por dentro usando uma parte do Edge chamada WebView2. Ela aparece com o nome do aplicativo principal, por exemplo "WebView2 do Muse", e só fecha junto com ele. Sem dono, ou com o dono fora do perfil, fecha na limpeza de fundo.

Fora do perfil também fecham, na ativação e se voltarem durante o foco: Widgets, feed de notícias, Game Assist, Ferramenta de Captura, coautoria de documentos e superfícies parecidas que comem memória sem serem necessárias. Dentro do perfil, ficam.

Na lista, aplicativo com setinha tem ajudantes: clique para ver quem vai junto.

ABA LIMITADOR DE CPU

Durante o foco, aplicativo fora do perfil que passar do limite pelo tempo escolhido fica segurado nesse limite, somado com os ajudantes dele. Cópias do mesmo programa têm limite próprio. Dá para escolher meio, um ou dois núcleos, ou escrever a porcentagem da CPU inteira; a aba mostra quanto isso é nesta máquina. Esperar zero limita na hora; para liberar, o uso precisa acalmar abaixo de 90% do limite por alguns segundos.

Quem está no perfil nunca é limitado. Aviso forte, serviço comum e parte interna do Windows também não tomam teto; serviço de launcher não fecha, mas pode tomar teto. Na dúvida, ele não limita e escreve o motivo na lista. Sem aviso na tela durante o foco: a lista fica na própria aba até desativar.

Núcleos e disco do fundo ficam nesta aba. Só durante o foco, só fora do perfil, e tudo volta ao desativar.

CONFIGURAÇÕES

Reabrir ao desativar: desligado na instalação nova. Ligando, reabre o que fechou do jeito que estava — com janela quem tinha janela, sem janela quem estava em segundo plano. Reabre o aplicativo, não a sessão. Ajudante, atualizador e peça interna fecham igual, mas só voltam com o aplicativo principal; quem fechou sem caminho conhecido não reabre. Os dois casos ficam no registro. Só vale mudar antes de ativar.

Desativar o foco sozinho quando o aplicativo vinculado fechar: ele fechou e ficou fechado por alguns segundos, o foco desliga sozinho.

Fechar quem voltar: na instalação nova nasce em 1 MB. Conhecido fora do perfil que reabrir durante o foco usando mais que o valor fecha de novo, e desconhecido que você marcou para fechar também. Desconhecido não marcado nunca é tocado. Em Desligado, esta opção não fecha ninguém de novo. Cuidado com aplicativo que o Windows reabre sozinho: pode ficar fechando e voltando.

Oferecer ativar quando um jogo abrir: desligado na instalação nova. Ligando, jogo conhecido abrindo mostra a confirmação, sem ativar nada sozinho. Atalho Ctrl+Alt+F liga e desliga de qualquer lugar.

Atualização sempre pede permissão, nunca é silenciosa, e só aceita a versão oficial conferida. Limpar perfis e configurações e Desinstalar são separados, mostram o que sai, pedem confirmação e mandam para a Lixeira; com foco ativo, nenhum dos dois apaga.

VÁLVULA DE ESCAPE

Ligada por padrão. Se der problema, ela ignora o que ia dar errado, continua rodando e deixa o aviso para você ver depois, sem roubar sua tela. Só se o mesmo problema se repetir em 10 episódios ela desliga a parte com problema e avisa. O próprio Modo Foco pesando é a exceção: passando do limite por 10 segundos somados na janela de verificação, desliga o foco na hora e avisa. Desconhecido que você não marcou nunca fecha, mesmo com a válvula desligada.

PRIVACIDADE

Sem conta, sem telemetria, sem anúncio. Nada seu é coletado, enviado ou vendido. Dados ficam em %APPDATA%\ModoFoco, no seu computador. As únicas conexões são conferir e, com a sua permissão, baixar versão nova e o catálogo de jogos. Nenhuma das duas manda informação sua.

ASSISTENTE E NOVIDADES

O assistente mostra um cartão por aba, só com o que a tela não diz; dá para reabrir em Configurações. A aba Novidades conta o que mudou nas últimas versões. Abrir o site do Modo Foco — histórico completo de versões leva às versões antigas.

ÍCONES OCULTOS

Aqueles ícones são programas em segundo plano. Quando o Modo Foco fecha o programa, o ícone some junto. Minimizar fica na barra de tarefas; fechar no X vai para os ícones ocultos e ele continua rodando; sair de verdade é pelo menu do ícone.
"#;
