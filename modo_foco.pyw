#!/usr/bin/env python3
# Modo Foco do Josue - perfis de aplicativos permitidos no Windows.
# Sem dependencias externas: so biblioteca padrao do Python 3.
# Release so sai com a suite de testes verde: porteiro no workflow.
# Desinstalar e limpar sao botoes separados em Configuracoes.
import ctypes
import ctypes.wintypes as wt
import json
import copy
import queue
import os
import re
import shutil
import subprocess
import sys
import threading
import time
import tkinter as tk
from tkinter import messagebox, ttk

VERSION = "1.14.0.0"  # MAJOR.MINOR.PATCH.BUILD; BUILD entra no CI
# v1.14: valvula de escape, vinculo de aplicativo, nucleos/disco e assistente.
UPDATE_API = "https://api.github.com/repos/developer-freitas/Modo-Foco/releases?per_page=20"

if getattr(sys, "frozen", False):
    # O executavel que a pessoa ve e o lancador; o aplicativo de
    # verdade roda das pecas montadas na pasta de dados. Quem
    # manda em atalho, atualizacao e pasta limpa e o executavel
    # visivel, que o lancador entrega por variavel de ambiente.
    # Sem ela (versao antiga em pasta, com _internal do lado),
    # o executavel atual e o visivel, como sempre foi.
    EXECUTAVEL_VISIVEL = os.path.abspath(
        os.environ.get("MODOFOCO_EXECUTAVEL_VISIVEL")
        or sys.executable)
    APP_DIR = os.path.dirname(EXECUTAVEL_VISIVEL)
else:
    EXECUTAVEL_VISIVEL = None
    APP_DIR = os.path.dirname(os.path.abspath(__file__))

# Dados do usuario (perfis, prioridades, configuracoes, estado e
# log) moram na pasta de dados do usuario do Windows
# (%APPDATA%\ModoFoco), nao na pasta do aplicativo. As pecas
# internas (_internal) moram la tambem, montadas pelo lancador:
# na pasta visivel fica so o executavel, e atualizar nunca apaga
# perfil de ninguem, porque o dado nem esta la.
ARQUIVOS_DADOS = ("perfis.json", "prioridades.json",
                  "configuracoes.json", "estado.json",
                  "icone-oculto.log")


def pasta_dados_usuario(ambiente=None):
    """%APPDATA%\\ModoFoco, ou None se o Windows nao disser onde."""
    ambiente = os.environ if ambiente is None else ambiente
    base = str(ambiente.get("APPDATA") or "").strip()
    if not base:
        return None
    return os.path.join(base, "ModoFoco")


def preparar_pasta_dados(pasta_app, pasta_usuario):
    """Escolhe onde os dados moram e migra o que ja existia.

    Devolve (pasta_escolhida, aviso_ou_None, arquivos_migrados).
    Regras que nao quebram:
    - arquivo que so existe na pasta antiga e copiado para a nova;
    - se existe nos dois lugares, o lugar novo manda e o antigo
      fica intocado (nunca sobrescreve dado novo com antigo);
    - o antigo nunca e apagado aqui: fica como reserva ate a
      pessoa conferir e apagar se quiser;
    - pasta nova indisponivel ou sem permissao: volta para a
      pasta do aplicativo, com aviso, sem perder nada.
    A copia vai primeiro para nome temporario e so depois vira o
    arquivo de verdade: copia pela metade nunca vira dado."""
    if not pasta_usuario:
        return pasta_app, (
            "Não achei a pasta de dados do usuário do Windows, "
            "então perfis e configurações continuam na pasta do "
            "aplicativo."), []
    if os.path.abspath(pasta_usuario) == os.path.abspath(pasta_app):
        return pasta_app, None, []
    try:
        os.makedirs(pasta_usuario, exist_ok=True)
        prova = os.path.join(pasta_usuario, ".teste-de-escrita")
        with open(prova, "w", encoding="utf-8") as fh:
            fh.write("ok")
        os.remove(prova)
    except OSError:
        return pasta_app, (
            "Não consegui usar a pasta de dados do usuário do "
            "Windows (sem permissão ou indisponível), então perfis "
            "e configurações continuam na pasta do aplicativo, "
            "sem perder nada."), []
    pendentes = []
    for nome in ARQUIVOS_DADOS:
        antigo = os.path.join(pasta_app, nome)
        novo = os.path.join(pasta_usuario, nome)
        if os.path.isfile(antigo) and not os.path.exists(novo):
            pendentes.append((nome, antigo, novo))
    temporarios = []
    migrados = []
    try:
        for nome, antigo, novo in pendentes:
            temporario = novo + ".migrando"
            shutil.copy2(antigo, temporario)
            temporarios.append((nome, temporario, novo))
        for nome, temporario, novo in temporarios:
            if os.path.exists(novo):
                # Alguem criou o arquivo novo no meio do caminho:
                # o lugar novo manda, a copia temporaria sai.
                os.remove(temporario)
            else:
                os.rename(temporario, novo)
                migrados.append(nome)
    except OSError:
        for _nome, temporario, _novo in temporarios:
            try:
                os.remove(temporario)
            except OSError:
                pass
        return pasta_app, (
            "Não consegui copiar perfis e configurações para a "
            "pasta de dados do usuário do Windows, então eles "
            "continuam na pasta do aplicativo, sem perder nada."), []
    return pasta_usuario, None, migrados


# Nome amigavel de cada arquivo de dado, para o pop-up de
# limpeza falar como gente, nao como nome de arquivo.
NOMES_DADOS_AMIGAVEIS = {
    "perfis.json": "perfis",
    "prioridades.json": "perfis de prioridade",
    "configuracoes.json": "configurações",
    "estado.json": "estado do foco",
    "icone-oculto.log": "registro do ícone oculto",
}


def _dado_novo_conferido(nome, caminho_novo, foco_ativo=False):
    """O dado vivo no lugar novo esta la e legivel?

    JSON precisa abrir e ser objeto; registro precisa abrir para
    leitura. Estado do foco e o caso especial: com o foco
    desligado, o estado vivo certo e nao existir arquivo, entao
    a copia antiga dele e so lixo mesmo sem arquivo novo."""
    if nome == "estado.json" and not foco_ativo \
            and not os.path.exists(caminho_novo):
        return True
    if not os.path.isfile(caminho_novo):
        return False
    try:
        if nome.endswith(".json"):
            with open(caminho_novo, encoding="utf-8") as fh:
                return isinstance(json.load(fh), dict)
        with open(caminho_novo, encoding="utf-8",
                  errors="replace") as fh:
            fh.read(1)
        return True
    except (OSError, ValueError):
        return False


def copias_antigas_para_limpar(pasta_app, pasta_usuario,
                               pasta_escolhida=None,
                               foco_ativo=False):
    """Copias antigas que ja podem sair da pasta do aplicativo.

    So entra arquivo conhecido cuja copia antiga ainda esta na
    pasta do aplicativo E cujo dado vivo ja esta conferido na
    pasta do usuario. Sem migracao conferida, lista vazia: o
    pop-up nem aparece e nada e oferecido para excluir. Se a
    migracao caiu para a pasta do aplicativo (pasta escolhida
    diferente da do usuario), tambem lista vazia, porque ali o
    arquivo antigo e o dado vivo, nao copia."""
    if not pasta_usuario:
        return ()
    if os.path.abspath(pasta_usuario) == os.path.abspath(pasta_app):
        return ()
    if pasta_escolhida is not None and os.path.abspath(
            pasta_escolhida) != os.path.abspath(pasta_usuario):
        return ()
    nomes = []
    for nome in ARQUIVOS_DADOS:
        antigo = os.path.join(pasta_app, nome)
        novo = os.path.join(pasta_usuario, nome)
        if os.path.isfile(antigo) and _dado_novo_conferido(
                nome, novo, foco_ativo=foco_ativo):
            nomes.append(nome)
    return tuple(nomes)


def assinaturas_copias_antigas(pasta_app, nomes):
    """Identidade das copias (nome, tamanho, modificacao).

    Serve para lembrar a escolha "Manter por enquanto": as
    mesmas copias nao geram pergunta de novo a cada abertura.
    Copia nova, ou copia que mudou, tem assinatura diferente e
    a pergunta volta, porque e uma situacao nova."""
    assinaturas = []
    for nome in nomes:
        if nome not in ARQUIVOS_DADOS:
            continue
        try:
            info = os.stat(os.path.join(pasta_app, nome))
        except OSError:
            continue
        assinaturas.append([nome, info.st_size, info.st_mtime_ns])
    return assinaturas


def deve_perguntar_copias_antigas(config, assinaturas):
    """Pergunta so se houver copia que a pessoa ainda nao decidiu
    manter. Escolha lembrada nas configuracoes vale para aquelas
    copias exatas, nao para qualquer copia futura."""
    if not assinaturas:
        return False
    lembradas = set()
    if isinstance(config, dict):
        for item in config.get("copias_antigas_mantidas") or []:
            try:
                nome, tamanho, modificado = item
                lembradas.add((str(nome), int(tamanho),
                               int(modificado)))
            except (TypeError, ValueError):
                continue
    return any(tuple(assinatura) not in lembradas
               for assinatura in assinaturas)


def excluir_copias_antigas(pasta_app, pasta_usuario, nomes,
                           pasta_escolhida=None, foco_ativo=False,
                           enviar_lixeira=None):
    """Exclui so as copias antigas conhecidas e conferidas.

    Revalida tudo na hora de excluir, nao confia na lista que o
    pop-up montou: arquivo fora da lista conhecida, copia sem
    dado novo conferido ou foco ativo nao exclui nada. Vai para
    a Lixeira, recuperavel; se a Lixeira nao estiver disponivel,
    nao apaga permanente escondido, devolve o erro e mantem tudo
    como esta. Devolve (excluidos, nao_excluidos, erro_ou_None)."""
    pedidos = []
    for nome in nomes or []:
        if nome in ARQUIVOS_DADOS and nome not in pedidos:
            pedidos.append(nome)
    if foco_ativo:
        return [], pedidos, (
            "O foco está ativo, então não excluí nada agora. "
            "Desative o foco e tente de novo.")
    elegiveis = set(copias_antigas_para_limpar(
        pasta_app, pasta_usuario, pasta_escolhida=pasta_escolhida,
        foco_ativo=foco_ativo))
    para_excluir = [nome for nome in pedidos if nome in elegiveis]
    nao_excluidos = [nome for nome in pedidos
                     if nome not in elegiveis]
    if not para_excluir:
        return [], nao_excluidos, None
    enviar = enviar_lixeira
    if enviar is None:
        enviar = globals().get("_enviar_para_lixeira")
    if enviar is None:
        return [], pedidos, (
            "Não consegui usar a Lixeira do Windows, então não "
            "excluí nada. As cópias continuam onde estavam.")
    caminhos = [os.path.join(pasta_app, nome)
                for nome in para_excluir]
    try:
        resultado = enviar(caminhos)
    except Exception:
        return [], pedidos, (
            "Não consegui excluir as cópias antigas agora. "
            "Nada foi apagado; tente de novo depois ou exclua "
            "pela pasta do aplicativo.")
    if resultado is False:
        return [], pedidos, (
            "Não consegui excluir as cópias antigas agora. "
            "Nada foi apagado; tente de novo depois ou exclua "
            "pela pasta do aplicativo.")
    excluidos = [nome for nome, caminho in zip(para_excluir, caminhos)
                 if not os.path.exists(caminho)]
    ficaram = [nome for nome in para_excluir
               if nome not in excluidos]
    erro = None
    if ficaram:
        erro = ("Algumas cópias antigas não saíram da pasta. "
                "O resto foi para a Lixeira e seus perfis "
                "continuam no lugar novo.")
    return excluidos, nao_excluidos + ficaram, erro


def comportamento_janela(config):
    """Como minimizar e fechar se comportam, com o padrao novo.

    Padrao: minimizar fica na barra de tarefas; fechar no X vai
    para os icones ocultos e o Modo Foco continua rodando, do
    jeito que a pessoa ja conhece de aplicativo de conversa.
    Quem ja tinha escolhido minimizar para os icones ocultos
    mantem a escolha: a chave antiga continua valendo e nada
    muda em silencio. Fechar para os icones ocultos so desliga
    se a pessoa desligar na aba Configuracoes."""
    config = config if isinstance(config, dict) else {}
    return {
        "minimizar_ocultos": bool(
            config.get("minimizar_ocultos", False)),
        "fechar_ocultos": bool(
            config.get("fechar_ocultos", True)),
    }


def pasta_pecas_internas(pasta_dados):
    """Onde as pecas internas moram: _internal junto dos dados."""
    if not pasta_dados:
        return None
    return os.path.join(pasta_dados, "_internal")


def plano_remocao_completa(pasta_dados, apagar_dados=False,
                           atalhos=()):
    """O que o botao vermelho pode mandar para a Lixeira.

    So caminho conhecido e dentro do lugar certo: a pasta de
    pecas internas dentro da pasta de dados, os arquivos de
    dado conhecidos (so se a pessoa escolher apagar tudo) e
    atalhos conhecidos do Modo Foco. Nada fora disso entra,
    mesmo que alguem monte a lista errado. Devolve so o que
    existe agora, sem repetir."""
    if not pasta_dados:
        return []
    pasta_dados = os.path.abspath(pasta_dados)
    candidatos = [pasta_pecas_internas(pasta_dados)]
    if apagar_dados:
        candidatos += [os.path.join(pasta_dados, nome)
                       for nome in ARQUIVOS_DADOS]
    for atalho in atalhos or ():
        if os.path.basename(str(atalho)).lower() == \
                "modo foco.lnk":
            candidatos.append(str(atalho))
    plano = []
    for caminho in candidatos:
        if not caminho:
            continue
        caminho = os.path.abspath(caminho)
        dentro = caminho == pasta_dados or caminho.startswith(
            pasta_dados + os.sep)
        atalho_conhecido = os.path.basename(caminho).lower() == \
            "modo foco.lnk"
        if not dentro and not atalho_conhecido:
            continue
        if caminho == pasta_dados:
            continue
        if os.path.exists(caminho) and caminho not in plano:
            plano.append(caminho)
    return plano


def plano_limpeza_dados(pasta_dados, pasta_app=None):
    """O que o botao Limpar pode mandar para a Lixeira.

    So os arquivos de dado conhecidos dentro da pasta de
    dados: perfis, prioridades, configuracoes, estado e
    registro. Pecas internas, atalhos e executavel ficam:
    limpar e formatar o aplicativo, nao desinstalar."""
    if not pasta_dados:
        return []
    pasta_dados = os.path.abspath(pasta_dados)
    plano = []
    pastas = [pasta_dados]
    if pasta_app and os.path.abspath(pasta_app) != pasta_dados:
        # Copia antiga na pasta do aplicativo migraria de volta
        # na proxima abertura e anularia o "como novo".
        pastas.append(os.path.abspath(pasta_app))
    for pasta in pastas:
        for nome in ARQUIVOS_DADOS:
            caminho = os.path.join(pasta, nome)
            if os.path.exists(caminho) and caminho not in plano:
                plano.append(caminho)
    return plano


def plano_desinstalacao(pasta_dados, atalhos=(), pasta_app=None):
    """Desinstalar de verdade: pecas, atalhos e todos os dados."""
    plano = plano_remocao_completa(
        pasta_dados, apagar_dados=True, atalhos=atalhos)
    for caminho in plano_limpeza_dados(pasta_dados, pasta_app):
        if caminho not in plano:
            plano.append(caminho)
    return plano


def executavel_para_desinstalar(caminho):
    """Executavel visivel que o ajudante pode mandar para a
    Lixeira depois que o aplicativo fechar: so o ModoFoco.exe
    conhecido, nunca outro arquivo que alguem aponte."""
    if not caminho:
        return None
    caminho = os.path.abspath(str(caminho))
    if os.path.basename(caminho).lower() != "modofoco.exe":
        return None
    return caminho if os.path.exists(caminho) else None


def _aspas_powershell(texto):
    return "'" + str(texto).replace("'", "''") + "'"


def script_remocao_apos_fechar(pid, caminhos):
    """Ajudante que espera o Modo Foco fechar e manda as pecas
    para a Lixeira.

    As pecas internas estao em uso enquanto o aplicativo esta
    aberto, entao nao da para excluir na hora do clique: este
    ajudante espera o processo terminar e so entao manda cada
    caminho conhecido para a Lixeira, recuperavel, nunca apagar
    permanente. Caminho que nao sair fica onde estava, sem
    travar nada; abrir o Modo Foco de novo remonta as pecas."""
    lista = ", ".join(_aspas_powershell(c) for c in caminhos)
    return (
        "$ErrorActionPreference = 'SilentlyContinue'\r\n"
        f"$pidAlvo = {int(pid)}\r\n"
        "for ($i = 0; $i -lt 120; $i++) {\r\n"
        "  if (-not (Get-Process -Id $pidAlvo "
        "-ErrorAction SilentlyContinue)) { break }\r\n"
        "  Start-Sleep -Milliseconds 500\r\n"
        "}\r\n"
        "Start-Sleep -Milliseconds 500\r\n"
        "Add-Type -TypeDefinition @'\r\n"
        "using System;\r\n"
        "using System.Runtime.InteropServices;\r\n"
        "public static class LixeiraModoFoco {\r\n"
        "  [StructLayout(LayoutKind.Sequential, "
        "CharSet = CharSet.Unicode)]\r\n"
        "  public struct Operacao {\r\n"
        "    public IntPtr hwnd; public uint wFunc;\r\n"
        "    public string pFrom; public string pTo;\r\n"
        "    public ushort fFlags;\r\n"
        "    public bool fAnyOperationsAborted;\r\n"
        "    public IntPtr hNameMappings;\r\n"
        "    public string lpszProgressTitle;\r\n"
        "  }\r\n"
        "  [DllImport(\"shell32.dll\", "
        "CharSet = CharSet.Unicode)]\r\n"
        "  public static extern int SHFileOperationW("
        "ref Operacao op);\r\n"
        "  public static void Mandar(string caminho) {\r\n"
        "    Operacao op = new Operacao();\r\n"
        "    op.wFunc = 0x0003;\r\n"
        "    op.pFrom = caminho + \"\\0\\0\";\r\n"
        "    op.fFlags = 0x0040 | 0x0010 | 0x0004 | 0x0400;\r\n"
        "    SHFileOperationW(ref op);\r\n"
        "  }\r\n"
        "}\r\n"
        "'@\r\n"
        f"foreach ($caminho in @({lista})) {{\r\n"
        "  if (Test-Path -LiteralPath $caminho) {\r\n"
        "    [LixeiraModoFoco]::Mandar($caminho)\r\n"
        "  }\r\n"
        "}\r\n"
        "Remove-Item -LiteralPath $PSCommandPath -Force\r\n"
    )


DATA_DIR, AVISO_PASTA_DADOS, ARQUIVOS_MIGRADOS = preparar_pasta_dados(
    APP_DIR, pasta_dados_usuario())
PROFILES_FILE = os.path.join(DATA_DIR, "perfis.json")
STATE_FILE = os.path.join(DATA_DIR, "estado.json")
PRIORITY_FILE = os.path.join(DATA_DIR, "prioridades.json")
CONFIG_FILE = os.path.join(DATA_DIR, "configuracoes.json")
LOG_FILE = os.path.join(DATA_DIR, "icone-oculto.log")

# Nunca fechar: Windows, audio, video, antivirus, Muse e dependencias de jogo.
PROTECTED = {
    "system", "registry", "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe",
    "services.exe", "lsass.exe", "svchost.exe", "fontdrvhost.exe", "dwm.exe",
    "explorer.exe", "sihost.exe", "taskhostw.exe", "ctfmon.exe", "conhost.exe",
    "runtimebroker.exe", "applicationframehost.exe", "shellexperiencehost.exe",
    "startmenuexperiencehost.exe", "searchhost.exe",
    "securityhealthsystray.exe", "securityhealthservice.exe", "msmpeng.exe",
    "nissrv.exe", "sgrmbroker.exe", "audiodg.exe", "wmiprvse.exe", "spoolsv.exe",
    "atieclxx.exe", "atiesrxx.exe", "amdow.exe", "radeonsoftware.exe",
    "rtkauduservice64.exe", "nahimicservice.exe", "eaanticheat.gameservice.exe",
    "eaanticheat.gameservicelauncher.exe", "eabackgroundservice.exe",
    "easyanticheat.exe", "easyanticheat_eos.exe", "beservice.exe",
    "vgc.exe", "vgk.exe", "python.exe", "pythonw.exe", "py.exe",
    # pyw.exe e o lancador do Python sem console (o proprio Modo
    # Foco e o teste do limitador rodam por ele). Sem proteger,
    # ele virava a "familia" de tudo que lancava: dez node.exe
    # filhos dele somavam num teto so, estrangulando as dez.
    "pyw.exe",
}

# SEGURANCA: so fecha aplicativo conhecido desta lista. Qualquer processo
# desconhecido (servico Acer, licenca, driver, ferramenta de fabrica) NUNCA
# aparece para fechar. Na duvida, nao fecha.
CLOSEABLE = {
    "chrome.exe", "msedge.exe", "firefox.exe", "opera.exe", "opera_gx.exe",
    "brave.exe", "steam.exe", "steamwebhelper.exe", "epicgameslauncher.exe",
    "epicwebhelper.exe", "discord.exe", "whatsapp.exe", "whatsapp.root.exe", "telegram.exe",
    "code.exe", "cursor.exe", "chatgpt.exe", "bluestacks.exe",
    "bluestacksservices.exe", "hd-player.exe", "onedrive.exe",
    "postman.exe", "postman agent.exe", "figma.exe", "figma_agent.exe",
    "olk.exe", "claude.exe", "copilot.exe",
    "spotify.exe", "obs64.exe", "docker desktop.exe", "qbittorrent.exe",
    "idman.exe", "ms-teams.exe", "teams.exe", "outlook.exe", "winword.exe",
    "excel.exe", "powerpnt.exe", "photoshop.exe", "gimp-3.0.exe",
    "unity hub.exe", "studio64.exe", "eclipse.exe", "codeblocks.exe",
    "arduino ide.exe", "pgadmin4.exe", "notion.exe", "obsidian.exe",
    "vlc.exe", "eadesktop.exe", "ea app.exe", "bf4.exe", "bf4x86.exe",
    "riotclientservices.exe", "leagueclient.exe", "genshinimpact.exe",
    "robloxplayerbeta.exe", "githubdesktop.exe", "draw.io.exe",
    "fl64.exe", "keyshot.exe", "solid edge.exe", "edge.exe",
    "codesys.exe", "codesyscontrolwin.exe", "codesyscontrol.exe",
    "gateway.exe", "gatewaysystray.exe", "browser_assistant.exe",
    "muse.exe", "muse.chromehost.exe", "codex.exe",
    "codex-computer-use-swift.exe", "eacefsubprocess.exe", "modbusdrv.exe",
    # Comunicacao, bem amplo: chat, voz e reuniao, incluindo variantes
    # novas de nome (o WhatsApp da loja roda como whatsapp.root.exe).
    "discordptb.exe", "discordcanary.exe", "signal.exe", "slack.exe",
    "zoom.exe", "webex.exe", "webexhost.exe", "ciscowebexstart.exe",
    "gotomeeting.exe", "skype.exe", "messenger.exe", "element.exe",
    "rocketchat.exe", "mattermost.exe", "zulip.exe", "jitsi meet.exe",
    "viber.exe", "line.exe", "wechat.exe", "qq.exe", "kakaotalk.exe",
    "ts3client_win64.exe", "ts3client_win32.exe", "teamspeak.exe",
    "mumble.exe", "guilded.exe", "wire.exe", "ferdium.exe",
    "rambox.exe", "franz.exe", "pidgin.exe", "trillian.exe",
    "dialpad.exe", "ringcentral.exe", "chime.exe", 
    
    # Componente do Windows que renasce sozinho nao entra: fechar nao
    # adianta, ele volta. So aplicativo de verdade, que fica fechado.
    
    
    
    
    
    "adobe desktop service.exe", "ccxprocess.exe", "coresync.exe",
    "creative cloud.exe", "mvserver.exe", 
}

# Dependencias conhecidas: marcar o aplicativo marca junto o que ele
# precisa para rodar. So entra relacao certa, nao palpite.
DEPENDENCIES = {
    "bf4.exe": ["eadesktop.exe", "ea app.exe", "steam.exe",
                "steamwebhelper.exe"],
    "bf4x86.exe": ["eadesktop.exe", "ea app.exe", "steam.exe",
                   "steamwebhelper.exe"],
    "steam.exe": ["steamwebhelper.exe"],
    "genshinimpact.exe": ["launcher.exe"],
    "leagueclient.exe": ["leagueclientux.exe", "leagueclientuxrender.exe",
                         "riotclientservices.exe"],
    "league of legends.exe": ["leagueclient.exe", "leagueclientux.exe",
                              "riotclientservices.exe"],
    "valorant.exe": ["riotclientservices.exe", "valorant-win64-shipping.exe"],
    "epicgameslauncher.exe": ["epicwebhelper.exe"],
    "battle.net.exe": ["battle.net helper.exe"],
    "discord.exe": ["discord.exe"],
    "whatsapp.root.exe": ["whatsapp.exe"],
}


def with_dependencies(names):
    """Nomes mais tudo que eles precisam para rodar, em cadeia."""
    result = {str(n).lower() for n in names}
    fila = list(result)
    while fila:
        atual = fila.pop()
        for dep in DEPENDENCIES.get(atual, []):
            if dep not in result:
                result.add(dep)
                fila.append(dep)
    return result


DEFAULT_PROFILES = {
    "Battlefield solo": ["bf4.exe", "bf4x86.exe", "eadesktop.exe", "ea app.exe", "steam.exe", "steamwebhelper.exe"],
    "Battlefield + WhatsApp": ["bf4.exe", "bf4x86.exe", "eadesktop.exe", "ea app.exe", "steam.exe", "steamwebhelper.exe", "whatsapp.exe", "whatsapp.root.exe"],
    "Estudo": ["code.exe", "chrome.exe"],
}

def _carregar_dll(nome):
    """Uma DLL ausente nao pode derrubar as outras nem o aplicativo."""
    try:
        return getattr(ctypes.windll, nome)
    except (AttributeError, OSError):
        return None


# Token e conta sao da advapi32. OpenProcessToken e
# GetTokenInformation NAO existem na kernel32: chamar na DLL errada
# levantava AttributeError e derrubava o ciclo inteiro do limitador.
kernel32 = _carregar_dll("kernel32")
advapi32 = _carregar_dll("advapi32")
user32 = _carregar_dll("user32")
psapi = _carregar_dll("psapi")
ntdll = _carregar_dll("ntdll")
shell32 = _carregar_dll("shell32")
version_dll = _carregar_dll("version")

# Mapa funcao -> DLL de TODAS as chamadas ctypes do aplicativo.
# Funcao na biblioteca errada e defeito da mesma classe do
# GetTokenInformation; o teste automatizado confere este mapa
# contra o codigo-fonte para nao voltar.
FUNCOES_CTYPES = {
    "kernel32": (
        "OpenProcess", "CreateToolhelp32Snapshot", "CreateJobObjectW",
        "CreateMutexW", "CloseHandle", "AssignProcessToJobObject",
        "SetInformationJobObject", "GetProcessTimes",
        "QueryFullProcessImageNameW", "ProcessIdToSessionId",
        "LocalFree", "GetLogicalProcessorInformationEx",
        "TerminateProcess", "SetPriorityClass", "GlobalMemoryStatusEx",
        "GetProcessAffinityMask", "SetProcessAffinityMask",
        "GetModuleHandleW", "Process32FirstW", "Process32NextW",
        "GetLastError",
    ),
    "advapi32": (
        "OpenProcessToken", "GetTokenInformation",
        "ConvertSidToStringSidW",
    ),
    "user32": (
        "EnumWindows", "IsWindowVisible", "GetWindowTextLengthW",
        "GetWindowThreadProcessId", "SendMessageTimeoutW",
        "CreateWindowExW", "LoadImageW", "LoadIconW",
        "DefWindowProcW", "CreatePopupMenu", "AppendMenuW",
        "TrackPopupMenu", "SetForegroundWindow", "DestroyMenu",
        "RegisterClassW", "GetMessageW", "TranslateMessage",
        "DispatchMessageW", "GetCursorPos", "RegisterHotKey",
        "PostMessageW",
    ),
    "psapi": ("GetProcessMemoryInfo",),
    "ntdll": ("NtQueryInformationProcess",
              "NtSetInformationProcess"),
    "shell32": ("Shell_NotifyIconW", "SHFileOperationW"),
    "version": (
        "GetFileVersionInfoSizeW", "GetFileVersionInfoW",
        "VerQueryValueW",
    ),
}

TH32CS_SNAPPROCESS = 0x00000002
PROCESS_TERMINATE = 0x0001
PROCESS_QUERY_INFORMATION = 0x0400
PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
PROCESS_SET_INFORMATION = 0x0200


def _assinatura(dll, nome, argtypes, restype):
    """Declara argtypes/restype sem derrubar a abertura do app se a
    funcao nao existir: quem chama trata a ausencia como leitura
    incerta, nunca como erro fatal."""
    if dll is None:
        return
    try:
        funcao = getattr(dll, nome)
    except AttributeError:
        return
    funcao.argtypes = argtypes
    funcao.restype = restype


def _configurar_assinaturas():
    """Handles sao ponteiros: sem restype, o ctypes trunca o retorno
    para int de 32 bits e um handle grande vira invalido em silencio
    no Windows 64 bits. Toda funcao que devolve handle declara isso,
    e token/conta declara a assinatura na advapi32, a DLL certa."""
    ponteiro = ctypes.c_void_p
    _assinatura(kernel32, "OpenProcess",
                [wt.DWORD, wt.BOOL, wt.DWORD], ponteiro)
    _assinatura(kernel32, "CreateToolhelp32Snapshot",
                [wt.DWORD, wt.DWORD], ponteiro)
    _assinatura(kernel32, "CreateJobObjectW",
                [ponteiro, wt.LPCWSTR], ponteiro)
    _assinatura(kernel32, "CreateMutexW",
                [ponteiro, wt.BOOL, wt.LPCWSTR], ponteiro)
    _assinatura(kernel32, "CloseHandle", [ponteiro], wt.BOOL)
    _assinatura(kernel32, "AssignProcessToJobObject",
                [ponteiro, ponteiro], wt.BOOL)
    _assinatura(kernel32, "SetInformationJobObject",
                [ponteiro, ctypes.c_int, ponteiro, wt.DWORD], wt.BOOL)
    _assinatura(kernel32, "GetProcessTimes",
                [ponteiro, ctypes.POINTER(wt.FILETIME),
                 ctypes.POINTER(wt.FILETIME),
                 ctypes.POINTER(wt.FILETIME),
                 ctypes.POINTER(wt.FILETIME)], wt.BOOL)
    _assinatura(kernel32, "QueryFullProcessImageNameW",
                [ponteiro, wt.DWORD, wt.LPWSTR,
                 ctypes.POINTER(wt.DWORD)], wt.BOOL)
    _assinatura(kernel32, "ProcessIdToSessionId",
                [wt.DWORD, ctypes.POINTER(wt.DWORD)], wt.BOOL)
    _assinatura(kernel32, "LocalFree", [ponteiro], ponteiro)
    _assinatura(kernel32, "GetLogicalProcessorInformationEx",
                [ctypes.c_int, ponteiro, ctypes.POINTER(wt.DWORD)],
                wt.BOOL)
    _assinatura(kernel32, "TerminateProcess",
                [ponteiro, wt.UINT], wt.BOOL)
    _assinatura(kernel32, "SetPriorityClass",
                [ponteiro, wt.DWORD], wt.BOOL)
    _assinatura(kernel32, "GetProcessAffinityMask",
                [ponteiro, ctypes.POINTER(ctypes.c_size_t),
                 ctypes.POINTER(ctypes.c_size_t)], wt.BOOL)
    _assinatura(kernel32, "SetProcessAffinityMask",
                [ponteiro, ctypes.c_size_t], wt.BOOL)
    _assinatura(kernel32, "GlobalMemoryStatusEx", [ponteiro], wt.BOOL)
    _assinatura(kernel32, "GetModuleHandleW", [wt.LPCWSTR], ponteiro)
    _assinatura(kernel32, "Process32FirstW",
                [ponteiro, ponteiro], wt.BOOL)
    _assinatura(kernel32, "Process32NextW",
                [ponteiro, ponteiro], wt.BOOL)
    _assinatura(kernel32, "GetLastError", [], wt.DWORD)
    # Token/conta: advapi32, nao kernel32.
    _assinatura(advapi32, "OpenProcessToken",
                [ponteiro, wt.DWORD, ctypes.POINTER(wt.HANDLE)],
                wt.BOOL)
    _assinatura(advapi32, "GetTokenInformation",
                [ponteiro, ctypes.c_int, ponteiro, wt.DWORD,
                 ctypes.POINTER(wt.DWORD)], wt.BOOL)
    _assinatura(advapi32, "ConvertSidToStringSidW",
                [ponteiro, ctypes.POINTER(wt.LPWSTR)], wt.BOOL)
    _assinatura(psapi, "GetProcessMemoryInfo",
                [ponteiro, ponteiro, wt.DWORD], wt.BOOL)
    _assinatura(ntdll, "NtQueryInformationProcess",
                [ponteiro, ctypes.c_int, ponteiro, wt.ULONG,
                 ctypes.POINTER(wt.ULONG)], ctypes.c_long)
    _assinatura(ntdll, "NtSetInformationProcess",
                [ponteiro, ctypes.c_int, ponteiro, wt.ULONG],
                ctypes.c_long)
    _assinatura(shell32, "Shell_NotifyIconW",
                [wt.DWORD, ponteiro], wt.BOOL)
    _assinatura(shell32, "SHFileOperationW",
                [ponteiro], ctypes.c_int)
    _assinatura(version_dll, "GetFileVersionInfoSizeW",
                [wt.LPCWSTR, ctypes.POINTER(wt.DWORD)], wt.DWORD)
    _assinatura(version_dll, "GetFileVersionInfoW",
                [wt.LPCWSTR, wt.DWORD, wt.DWORD, ponteiro], wt.BOOL)
    _assinatura(version_dll, "VerQueryValueW",
                [ponteiro, wt.LPCWSTR, ctypes.POINTER(ponteiro),
                 ctypes.POINTER(wt.UINT)], wt.BOOL)
    _assinatura(user32, "EnumWindows", [ponteiro, wt.LPARAM], wt.BOOL)
    _assinatura(user32, "IsWindowVisible", [wt.HWND], wt.BOOL)
    _assinatura(user32, "GetWindowTextLengthW", [wt.HWND], ctypes.c_int)
    _assinatura(user32, "GetWindowThreadProcessId",
                [wt.HWND, ctypes.POINTER(wt.DWORD)], wt.DWORD)
    _assinatura(user32, "SendMessageTimeoutW",
                [wt.HWND, wt.UINT, wt.WPARAM, wt.LPCWSTR, wt.UINT,
                 wt.UINT, ctypes.POINTER(ctypes.c_size_t)],
                ctypes.c_ssize_t)
    _assinatura(user32, "CreateWindowExW",
                [wt.DWORD, wt.LPCWSTR, wt.LPCWSTR, wt.DWORD,
                 ctypes.c_int, ctypes.c_int, ctypes.c_int,
                 ctypes.c_int, ponteiro, ponteiro, ponteiro, ponteiro],
                ponteiro)
    _assinatura(user32, "LoadImageW",
                [ponteiro, wt.LPCWSTR, wt.UINT, ctypes.c_int,
                 ctypes.c_int, wt.UINT], ponteiro)
    _assinatura(user32, "LoadIconW", [ponteiro, ponteiro], ponteiro)
    _assinatura(user32, "DefWindowProcW",
                [ponteiro, wt.UINT, ctypes.c_size_t, ctypes.c_ssize_t],
                ctypes.c_ssize_t)
    _assinatura(user32, "CreatePopupMenu", [], ponteiro)
    _assinatura(user32, "AppendMenuW",
                [ponteiro, wt.UINT, ctypes.c_size_t, wt.LPCWSTR],
                wt.BOOL)
    _assinatura(user32, "TrackPopupMenu",
                [ponteiro, wt.UINT, ctypes.c_int, ctypes.c_int,
                 ctypes.c_int, ponteiro, ponteiro], wt.BOOL)
    _assinatura(user32, "SetForegroundWindow", [ponteiro], wt.BOOL)
    _assinatura(user32, "DestroyMenu", [ponteiro], wt.BOOL)
    _assinatura(user32, "RegisterClassW", [ponteiro], wt.WORD)
    _assinatura(user32, "GetMessageW",
                [ctypes.POINTER(wt.MSG), wt.HWND, wt.UINT, wt.UINT],
                ctypes.c_int)
    _assinatura(user32, "TranslateMessage",
                [ctypes.POINTER(wt.MSG)], wt.BOOL)
    _assinatura(user32, "DispatchMessageW",
                [ctypes.POINTER(wt.MSG)], ctypes.c_ssize_t)
    _assinatura(user32, "GetCursorPos",
                [ctypes.POINTER(wt.POINT)], wt.BOOL)
    _assinatura(user32, "RegisterHotKey",
                [wt.HWND, ctypes.c_int, wt.UINT, wt.UINT], wt.BOOL)
    _assinatura(user32, "PostMessageW",
                [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM], wt.BOOL)


_configurar_assinaturas()


def _enviar_para_lixeira(caminhos):
    """Manda arquivos para a Lixeira do Windows, recuperavel.

    E o mesmo excluir do Explorador de Arquivos, com desfazer:
    nunca e apagar permanente. Sem shell32 ou com recusa do
    Windows, levanta OSError e quem chamou mantem tudo como
    esta, sem cair para exclusao definitiva escondida."""
    if shell32 is None or not hasattr(shell32, "SHFileOperationW"):
        raise OSError("Lixeira indisponivel")

    class _OperacaoArquivo(ctypes.Structure):
        _fields_ = [
            ("hwnd", ctypes.c_void_p),
            ("wFunc", wt.UINT),
            ("pFrom", wt.LPCWSTR),
            ("pTo", wt.LPCWSTR),
            ("fFlags", ctypes.c_ushort),
            ("fAnyOperationsAborted", wt.BOOL),
            ("hNameMappings", ctypes.c_void_p),
            ("lpszProgressTitle", wt.LPCWSTR),
        ]

    # Lista de caminhos separada por caractere nulo e fechada
    # com nulo duplo, como o Windows pede. O buffer fica vivo
    # ate a chamada terminar.
    origem = "\0".join(os.path.abspath(c) for c in caminhos) + "\0\0"
    buffer = ctypes.create_unicode_buffer(origem)
    operacao = _OperacaoArquivo()
    operacao.hwnd = None
    operacao.wFunc = 0x0003  # FO_DELETE
    operacao.pFrom = ctypes.cast(buffer, wt.LPCWSTR)
    operacao.pTo = None
    # ALLOWUNDO e o que manda para a Lixeira em vez de apagar de
    # vez; o resto e nao mostrar confirmacao nem erro do Windows,
    # porque quem pergunta e avisa e o proprio Modo Foco.
    operacao.fFlags = 0x0040 | 0x0010 | 0x0004 | 0x0400
    resultado = shell32.SHFileOperationW(ctypes.byref(operacao))
    if resultado != 0 or operacao.fAnyOperationsAborted:
        raise OSError("Windows recusou mover para a Lixeira")
    return True


def leitura_auxiliar_segura(funcao, padrao, *args):
    """Checagem auxiliar (conta, caminho, sessao, linha de comando,
    tempo de CPU) NUNCA derruba o ciclo do limitador: se a leitura
    falhar, devolve o padrao de duvida daquele campo e quem decide
    registra o motivo na lista. O resto continua vigiando."""
    try:
        return funcao(*args)
    except Exception:
        return padrao


def _fechar_handle(handle):
    if handle and kernel32 is not None:
        leitura_auxiliar_segura(kernel32.CloseHandle, None, handle)


def _open_process_query(pid):
    """Handle de consulta: QUERY_INFORMATION e o direito documentado
    para token/tempos; LIMITED e o reserva para processo protegido
    ou elevado, que recusa o primeiro. None se nao der para abrir."""
    if kernel32 is None:
        return None
    handle = leitura_auxiliar_segura(
        kernel32.OpenProcess, None,
        PROCESS_QUERY_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
        False, pid)
    if not handle:
        handle = leitura_auxiliar_segura(
            kernel32.OpenProcess, None,
            PROCESS_QUERY_LIMITED_INFORMATION, False, pid)
    return handle
HIGH_PRIORITY_CLASS = 0x00000080
NORMAL_PRIORITY_CLASS = 0x00000020
PRIORITY_LEVELS = {
    "Tempo real": 0x00000100,
    "Alta": 0x00000080,
    "Acima do normal": 0x00008000,
    "Normal": 0x00000020,
    "Abaixo do normal": 0x00004000,
    "Baixa": 0x00000040,
}


def migrate_priority_data(data):
    """Formato novo: perfis nomeados + vinculos foco->prioridades.
    Formato antigo (app->nivel) vira o perfil Padrao, sem perder nada."""
    if isinstance(data, dict) and isinstance(data.get("profiles"), dict):
        profiles = {str(name): {str(k).lower(): v for k, v in apps.items()
                                 if v in PRIORITY_LEVELS}
                    for name, apps in data["profiles"].items()
                    if isinstance(apps, dict)}
        links = {str(f): [str(x) for x in ps if str(x) in profiles]
                 for f, ps in (data.get("links") or {}).items()
                 if isinstance(ps, list)}
        selected = data.get("selected")
        if selected not in profiles:
            selected = next(iter(profiles), "Padrao")
        profiles.setdefault(selected, {})
        return {"profiles": profiles, "links": links, "selected": selected}
    old = {str(k).lower(): v for k, v in (data or {}).items()
           if v in PRIORITY_LEVELS} if isinstance(data, dict) else {}
    return {"profiles": {"Padrao": old}, "links": {}, "selected": "Padrao"}


def linked_levels(data, focus_profile):
    """Niveis que valem agora: perfil selecionado mais os vinculados
    ao perfil de foco atual. Vinculo e muitos para muitos."""
    result = dict(data["profiles"].get(data["selected"], {}))
    for name in data["links"].get(focus_profile, []):
        result.update(data["profiles"].get(name, {}))
    return result


# --- Compartilhar perfil: exportar e importar ---------------------
# O arquivo exportado e JSON legivel, so com o perfil: nome, tipo,
# versao do formato e os aplicativos (e os vinculos pelo nome).
# Nada de caminho pessoal, configuracao da maquina ou estado do
# foco. Importar e entrada nao confiavel: arquivo que um amigo
# mandou pode vir quebrado ou adulterado, entao tudo e validado
# antes de tocar em qualquer perfil existente. Na duvida, recusa
# com o motivo, sem importar metade.
FORMATO_PERFIL = "modo-foco-perfil"
FORMATO_PERFIS = "modo-foco-perfis"
VERSAO_FORMATO_PERFIL = 2
# Aplicativo que pode entrar num perfil: o conhecido da lista
# fechada mais os ajudantes/dependencias que o proprio aplicativo
# marca junto (leagueclientux.exe e afins). Fora disso, nao entra:
# perfil importado nao inventa aplicativo novo para o Modo Foco.
APLICATIVOS_CONHECIDOS_PERFIL = (
    set(CLOSEABLE) | set(DEPENDENCIES)
    | {dep for deps in DEPENDENCIES.values() for dep in deps})
LIMITE_APLICATIVOS_PERFIL = 500
LIMITE_NOME_APLICATIVO = 260
LIMITE_PERFIS_ARQUIVO = 500
LIMITE_VINCULOS_PERFIL = 500
LIMITE_ENTRADAS_ARQUIVO_PERFIS = 20000
LIMITE_ARQUIVO_PERFIL_BYTES = 5 * 1024 * 1024


def _aplicativos_exportaveis(aplicativos):
    """So aplicativo conhecido, minusculo, sem repetir, ordenado.

    WebView2 nao vai: quem manda e o dono, igual ao salvar perfil.
    Aplicativo velho que saiu da lista tambem nao vai, para o
    arquivo exportado nunca ser recusado na importacao."""
    vistos = []
    for nome in aplicativos or []:
        nome = str(nome).strip().lower()
        if nome in APLICATIVOS_CONHECIDOS_PERFIL and nome not in vistos:
            vistos.append(nome)
    return sorted(vistos)


def _aplicativos_vinculados_exportaveis(aplicativos):
    """Vinculos de processo exportaveis: nome simples de .exe,
    sem caminho, minusculo, sem repetir, ordenado. Aplicativo
    vinculado pode ser jogo novo fora da lista conhecida: quem
    manda e o vinculo que a pessoa fez, nao a lista fechada."""
    vistos = []
    for nome in aplicativos or []:
        nome = str(nome).strip().lower()
        if (len(nome) > 4 and nome.endswith(".exe")
                and "/" not in nome and "\\" not in nome
                and ":" not in nome and nome not in vistos):
            vistos.append(nome)
    return sorted(vistos)


def montar_exportacao_foco(nome, aplicativos,
                           prioridades_vinculadas=(),
                           aplicativos_vinculados=()):
    """Arquivo de perfil de foco pronto para salvar e mandar,
    com os vinculos de processo dele junto: o amigo importa e
    o aplicativo vinculado ja oferece este perfil ao abrir."""
    return {
        "formato": FORMATO_PERFIL,
        "versao_formato": VERSAO_FORMATO_PERFIL,
        "tipo": "foco",
        "nome": str(nome),
        "aplicativos": _aplicativos_exportaveis(aplicativos),
        "prioridades_vinculadas": [str(p)
                                   for p in prioridades_vinculadas],
        "aplicativos_vinculados":
            _aplicativos_vinculados_exportaveis(
                aplicativos_vinculados),
    }


def montar_exportacao_prioridade(nome, niveis,
                                 perfis_foco_vinculados=()):
    """Arquivo de perfil de prioridade pronto para salvar e mandar."""
    return {
        "formato": FORMATO_PERFIL,
        "versao_formato": VERSAO_FORMATO_PERFIL,
        "tipo": "prioridade",
        "nome": str(nome),
        "niveis": {nome_app: nivel for nome_app, nivel in
                   sorted((str(k).strip().lower(), v)
                          for k, v in (niveis or {}).items())
                   if nome_app in APLICATIVOS_CONHECIDOS_PERFIL
                   and nivel in PRIORITY_LEVELS},
        "perfis_foco_vinculados": [str(p)
                                   for p in perfis_foco_vinculados],
    }


def montar_exportacao_perfis(exportacoes):
    """Varios perfis num arquivo so, para mandar tudo junto."""
    return {
        "formato": FORMATO_PERFIS,
        "versao_formato": VERSAO_FORMATO_PERFIL,
        "perfis": list(exportacoes),
    }


def montar_exportacao_de_perfil(tipo, nome, perfis_foco,
                                dados_prioridade,
                                vinculos_processo=None):
    """Exportacao de um perfil salvo, de foco ou de prioridade.
    Perfil de foco leva junto os aplicativos vinculados a ele."""
    links = (dados_prioridade or {}).get("links", {})
    if tipo == "foco":
        vinculados = [exe for exe, perfil
                      in (vinculos_processo or {}).items()
                      if perfil == nome]
        return montar_exportacao_foco(
            nome, (perfis_foco or {}).get(nome, []),
            links.get(nome, []), vinculados)
    ligados = [foco for foco, prios in links.items()
               if nome in prios]
    return montar_exportacao_prioridade(
        nome,
        (dados_prioridade or {}).get("profiles", {}).get(nome, {}),
        ligados)


def montar_exportacoes_selecionadas(perfis_foco, dados_prioridade,
                                    selecionados,
                                    vinculos_processo=None):
    """Exportacoes dos perfis marcados, na ordem da selecao.

    Perfil que nao existe mais e pulado: a tela so oferece perfil
    salvo, e exportar nunca inventa perfil."""
    exportacoes = []
    for tipo, nome in selecionados or []:
        if tipo == "foco" and nome in (perfis_foco or {}):
            exportacoes.append(montar_exportacao_de_perfil(
                tipo, nome, perfis_foco, dados_prioridade,
                vinculos_processo))
        elif tipo == "prioridade" and nome in (
                (dados_prioridade or {}).get("profiles", {})):
            exportacoes.append(montar_exportacao_de_perfil(
                tipo, nome, perfis_foco, dados_prioridade,
                vinculos_processo))
    return exportacoes


def _validar_nome_perfil_importado(nome):
    if not isinstance(nome, str) or not nome.strip():
        return None, "O arquivo não diz o nome do perfil."
    nome = nome.strip()
    if not entrada_texto_valida(nome):
        return None, ("O nome do perfil no arquivo tem caractere "
                      "que não pode entrar em nome de perfil.")
    return nome, None


def _validar_aplicativo_importado(nome):
    """Nome de aplicativo do arquivo, ou o motivo da recusa."""
    if not isinstance(nome, str) or not nome.strip():
        return None, "O arquivo tem aplicativo sem nome."
    nome = nome.strip().lower()
    if len(nome) > LIMITE_NOME_APLICATIVO or "/" in nome \
            or "\\" in nome or ":" in nome:
        return None, (f"O aplicativo '{nome[:60]}' no arquivo não "
                      "parece nome de aplicativo.")
    if nome not in APLICATIVOS_CONHECIDOS_PERFIL:
        return None, (
            f"O aplicativo '{nome}' não está na lista conhecida "
            "do Modo Foco, então o perfil não foi importado. "
            "Só entra aplicativo que o Modo Foco já conhece.")
    return nome, None


def _validar_vinculos_importados(vinculos, existentes, rotulo):
    if vinculos is None:
        return [], None
    if not isinstance(vinculos, list):
        return None, f"O arquivo tem {rotulo} em formato errado."
    if len(vinculos) > LIMITE_VINCULOS_PERFIL:
        return None, ("O arquivo traz vínculo demais para um "
                      "perfil só. Nada foi importado.")
    resultado = []
    for nome in vinculos:
        if not isinstance(nome, str) or not nome.strip():
            return None, f"O arquivo tem {rotulo} sem nome."
        nome = nome.strip()
        if not entrada_texto_valida(nome):
            return None, f"O arquivo tem {rotulo} com caractere proibido."
        if nome not in existentes:
            return None, (
                f"O perfil é ligado ao perfil '{nome}', que não "
                "existe neste computador nem veio no mesmo arquivo. "
                "Crie esse perfil antes, peça o arquivo com ele "
                "junto ou sem esse vínculo. Nada foi importado.")
        if nome not in resultado:
            resultado.append(nome)
    return resultado, None


def _validar_aplicativos_vinculados_importados(valor):
    """Vinculos de processo do arquivo, ou o motivo da recusa.

    Arquivo antigo sem o campo importa igual (lista vazia).
    Vinculo e so nome simples de .exe, sem caminho: caminho no
    arquivo seria informacao da maquina de quem exportou e nao
    entra. Aplicativo fora da lista conhecida PODE vincular:
    jogo novo vinculado e o caso normal deste recurso."""
    if valor is None:
        return [], None
    if not isinstance(valor, list):
        return None, ("O arquivo tem vínculo de aplicativo em "
                      "formato errado. Nada foi importado.")
    if len(valor) > LIMITE_VINCULOS_PERFIL:
        return None, ("O arquivo traz vínculo de aplicativo "
                      "demais para um perfil só. Nada foi "
                      "importado.")
    resultado = []
    for bruto in valor:
        if not isinstance(bruto, str) or not bruto.strip():
            return None, ("O arquivo tem vínculo de aplicativo "
                          "sem nome. Nada foi importado.")
        nome = bruto.strip().lower()
        if (len(nome) <= 4 or len(nome) > LIMITE_NOME_APLICATIVO
                or not nome.endswith(".exe") or "/" in nome
                or "\\" in nome or ":" in nome
                or not entrada_texto_valida(nome)):
            return None, (
                f"O vínculo '{nome[:60]}' no arquivo não parece "
                "nome de aplicativo. Vínculo é só o nome, tipo "
                "bf4.exe, sem caminho. Nada foi importado.")
        if nome not in resultado:
            resultado.append(nome)
    return sorted(resultado), None


def _validar_versao_formato_perfil(dados):
    versao = dados.get("versao_formato")
    if not isinstance(versao, int) or isinstance(versao, bool) \
            or versao < 1:
        return "O arquivo não diz a versão do formato do perfil."
    if versao > VERSAO_FORMATO_PERFIL:
        return ("Esse perfil foi exportado por uma versão "
                "mais nova do Modo Foco. Atualize o aplicativo "
                "para conseguir importar.")
    return None


def validar_importacao(dados, perfis_foco_existentes,
                       perfis_prioridade_existentes,
                       perfis_foco_no_arquivo=(),
                       perfis_prioridade_no_arquivo=()):
    """Confere arquivo de perfil vindo de fora.

    Devolve (exportacao_normalizada, None) ou (None, motivo) com
    o motivo em linguagem de usuario. Nada e aplicado aqui: quem
    chama so aplica depois do sim, entao recusar nao quebra nada
    do que ja existe e nunca importa metade."""
    if not isinstance(dados, dict) \
            or dados.get("formato") != FORMATO_PERFIL:
        return None, ("Esse arquivo não é um perfil do Modo Foco. "
                      "Peça para a pessoa exportar o perfil pelo "
                      "botão Exportar perfil.")
    erro = _validar_versao_formato_perfil(dados)
    if erro:
        return None, erro
    tipo = dados.get("tipo")
    if tipo not in ("foco", "prioridade"):
        return None, "O arquivo não diz se o perfil é de foco ou de prioridade."
    campos = ({"formato", "versao_formato", "tipo", "nome",
               "aplicativos", "prioridades_vinculadas",
               "aplicativos_vinculados"}
              if tipo == "foco" else
              {"formato", "versao_formato", "tipo", "nome",
               "niveis", "perfis_foco_vinculados"})
    if set(dados) - campos:
        return None, ("O arquivo traz informação fora do padrão "
                      "de perfil do Modo Foco. Nada foi importado.")
    nome, erro = _validar_nome_perfil_importado(dados.get("nome"))
    if erro:
        return None, erro
    if tipo == "foco":
        aplicativos = dados.get("aplicativos")
        if not isinstance(aplicativos, list):
            return None, "O arquivo não traz a lista de aplicativos do perfil."
        if len(aplicativos) > LIMITE_APLICATIVOS_PERFIL:
            return None, ("O arquivo traz aplicativo demais para "
                          "um perfil só. Nada foi importado.")
        validados = []
        for bruto in aplicativos:
            aplicativo, erro = _validar_aplicativo_importado(bruto)
            if erro:
                return None, erro
            if aplicativo not in validados:
                validados.append(aplicativo)
        vinculos, erro = _validar_vinculos_importados(
            dados.get("prioridades_vinculadas"),
            set(perfis_prioridade_existentes)
            | set(perfis_prioridade_no_arquivo),
            "vínculo com perfil de prioridade")
        if erro:
            return None, erro
        aplicativos_vinculados, erro = \
            _validar_aplicativos_vinculados_importados(
                dados.get("aplicativos_vinculados"))
        if erro:
            return None, erro
        return montar_exportacao_foco(
            nome, validados, vinculos, aplicativos_vinculados), None
    niveis = dados.get("niveis")
    if not isinstance(niveis, dict):
        return None, "O arquivo não traz os níveis de prioridade do perfil."
    if len(niveis) > LIMITE_APLICATIVOS_PERFIL:
        return None, ("O arquivo traz aplicativo demais para um "
                      "perfil só. Nada foi importado.")
    validados = {}
    for bruto, nivel in niveis.items():
        aplicativo, erro = _validar_aplicativo_importado(bruto)
        if erro:
            return None, erro
        if aplicativo in validados:
            return None, (
                f"O aplicativo '{aplicativo}' aparece mais de uma "
                "vez no arquivo, com nível repetido ou diferente. "
                "Nada foi importado.")
        if nivel not in PRIORITY_LEVELS:
            return None, (
                f"O nivel '{nivel}' do aplicativo '{aplicativo}' "
                "não existe. Os níveis são os mesmos do Gerenciador "
                "de Tarefas: Tempo real, Alta, Acima do normal, "
                "Normal, Abaixo do normal e Baixa.")
        validados[aplicativo] = nivel
    vinculos, erro = _validar_vinculos_importados(
        dados.get("perfis_foco_vinculados"),
        set(perfis_foco_existentes)
        | set(perfis_foco_no_arquivo),
        "vínculo com perfil de foco")
    if erro:
        return None, erro
    return montar_exportacao_prioridade(nome, validados, vinculos), None


def nome_disponivel(nome, existentes):
    """Nome livre para guardar os dois: 'Nome (2)', 'Nome (3)'..."""
    if nome not in existentes:
        return nome
    numero = 2
    while f"{nome} ({numero})" in existentes:
        numero += 1
    return f"{nome} ({numero})"


def _aplicar_vinculos_processo_importados(
        exportacoes, finais, substituicoes, vinculos_existentes):
    """Vinculos de processo depois da importacao, em copia.

    Substituir: os vinculos do perfil trocam pelos do arquivo,
    e aplicativo vinculado no arquivo passa a apontar para ele.
    Guardar os dois: vinculo que ja existe nao e roubado; so
    entra aplicativo ainda sem vinculo, apontando para o perfil
    novo com nome ajustado."""
    vinculos = {str(exe).lower(): perfil for exe, perfil
                in (vinculos_existentes or {}).items()}
    for exportacao, substituir, (_tipo, nome_final) in zip(
            exportacoes, substituicoes, finais):
        if exportacao["tipo"] != "foco":
            continue
        aplicativos = exportacao.get("aplicativos_vinculados") or []
        if substituir:
            vinculos = {exe: perfil for exe, perfil
                        in vinculos.items()
                        if perfil != nome_final}
            for exe in aplicativos:
                vinculos[exe] = nome_final
        else:
            for exe in aplicativos:
                vinculos.setdefault(exe, nome_final)
    return vinculos


def aplicar_importacao(exportacao, perfis_foco, dados_prioridade,
                       substituir=False, vinculos_processo=None):
    """Aplica perfil ja validado, sem tocar nos originais.

    Devolve (nome_final, novos_perfis_foco,
    novos_dados_prioridade, novos_vinculos_processo).
    Nome que ja existe: substituir=True troca o conteudo e os
    vinculos; substituir=False guarda os dois, com nome ajustado.
    Quem decide e a pessoa, na tela, nunca o aplicativo sozinho."""
    perfis = copy.deepcopy(perfis_foco)
    dados = copy.deepcopy(dados_prioridade)
    dados.setdefault("profiles", {})
    dados.setdefault("links", {})
    nome = exportacao["nome"]
    if exportacao["tipo"] == "foco":
        nome_final = nome if substituir else nome_disponivel(
            nome, perfis)
        perfis[nome_final] = list(exportacao["aplicativos"])
        dados["links"][nome_final] = list(
            exportacao["prioridades_vinculadas"])
        vinculos = _aplicar_vinculos_processo_importados(
            [exportacao], [("foco", nome_final)], [substituir],
            vinculos_processo)
        return nome_final, perfis, dados, vinculos
    nome_final = nome if substituir else nome_disponivel(
        nome, dados["profiles"])
    dados["profiles"][nome_final] = dict(exportacao["niveis"])
    for ligados in dados["links"].values():
        while nome_final in ligados:
            ligados.remove(nome_final)
    for perfil_foco in exportacao["perfis_foco_vinculados"]:
        dados["links"].setdefault(perfil_foco, []).append(nome_final)
    vinculos = {str(exe).lower(): perfil for exe, perfil
                in (vinculos_processo or {}).items()}
    return nome_final, perfis, dados, vinculos


def validar_importacoes(dados, perfis_foco_existentes,
                        perfis_prioridade_existentes):
    """Confere arquivo de um perfil ou de varios perfis juntos.

    Devolve (lista_de_exportacoes, None) ou (None, motivo). No
    arquivo juntado, vinculo pode apontar para perfil que ja
    existe neste computador ou que veio no mesmo arquivo. Um
    perfil ruim recusa o arquivo inteiro, dizendo qual falhou:
    nunca importa metade em silencio."""
    if not isinstance(dados, dict) \
            or dados.get("formato") != FORMATO_PERFIS:
        exportacao, erro = validar_importacao(
            dados, perfis_foco_existentes,
            perfis_prioridade_existentes)
        if erro:
            return None, erro
        return [exportacao], None
    if set(dados) - {"formato", "versao_formato", "perfis"}:
        return None, ("O arquivo traz informação fora do padrão "
                      "de perfis do Modo Foco. Nada foi importado.")
    erro = _validar_versao_formato_perfil(dados)
    if erro:
        return None, erro
    perfis = dados.get("perfis")
    if not isinstance(perfis, list) or not perfis:
        return None, "O arquivo não traz nenhum perfil para importar."
    if len(perfis) > LIMITE_PERFIS_ARQUIVO:
        return None, ("O arquivo traz perfil demais de uma vez. "
                      "Nada foi importado.")
    foco_no_arquivo = []
    prioridade_no_arquivo = []
    vistos = set()
    entradas = 0
    for numero, item in enumerate(perfis, 1):
        if not isinstance(item, dict):
            return None, (f"O perfil número {numero} do arquivo "
                          "está fora do padrão. Nada foi importado.")
        tipo = item.get("tipo")
        nome, erro_nome = _validar_nome_perfil_importado(
            item.get("nome"))
        if tipo in ("foco", "prioridade") and not erro_nome:
            if (tipo, nome) in vistos:
                rotulo = ("de foco" if tipo == "foco"
                          else "de prioridade")
                return None, (
                    f"O arquivo traz dois perfis {rotulo} com o "
                    f"mesmo nome, '{nome_exibicao(nome, 60)}'. "
                    "Nada foi importado.")
            vistos.add((tipo, nome))
            if tipo == "foco":
                foco_no_arquivo.append(nome)
            else:
                prioridade_no_arquivo.append(nome)
        conteudo = (item.get("aplicativos") if tipo == "foco"
                    else item.get("niveis"))
        if isinstance(conteudo, (list, dict)):
            entradas += len(conteudo)
    if entradas > LIMITE_ENTRADAS_ARQUIVO_PERFIS:
        return None, ("O arquivo traz aplicativo demais de uma "
                      "vez. Nada foi importado.")
    exportacoes = []
    for numero, item in enumerate(perfis, 1):
        exportacao, erro = validar_importacao(
            item, perfis_foco_existentes,
            perfis_prioridade_existentes, foco_no_arquivo,
            prioridade_no_arquivo)
        if erro:
            nome = item.get("nome")
            if isinstance(nome, str) and nome.strip():
                quem = (f"O perfil '{nome_exibicao(nome.strip(), 60)}' "
                        "do arquivo não foi aceito: ")
            else:
                quem = (f"O perfil número {numero} do arquivo "
                        "não foi aceito: ")
            return None, quem + erro + " Nada foi importado."
        exportacoes.append(exportacao)
    return exportacoes, None


def aplicar_importacoes(exportacoes, perfis_foco, dados_prioridade,
                        substituicoes, vinculos_processo=None):
    """Aplica lote ja validado, sem tocar nos originais.

    substituicoes e uma lista, na mesma ordem dos perfis, dizendo
    por perfil se nome repetido substitui (True) ou guarda os
    dois com nome ajustado (False). Vinculo para perfil que veio
    no mesmo lote aponta para o nome final dele, mesmo se ele
    ganhou nome ajustado. Devolve (nomes_finais, perfis, dados,
    vinculos_processo), com nomes_finais como
    [(tipo, nome_final), ...]."""
    perfis = copy.deepcopy(perfis_foco)
    dados = copy.deepcopy(dados_prioridade)
    dados.setdefault("profiles", {})
    dados.setdefault("links", {})
    simulados = {"foco": set(perfis),
                 "prioridade": set(dados["profiles"])}
    finais = []
    mapa = {}
    for exportacao, substituir in zip(exportacoes, substituicoes):
        tipo = exportacao["tipo"]
        nome = exportacao["nome"]
        nome_final = nome if substituir else nome_disponivel(
            nome, simulados[tipo])
        simulados[tipo].add(nome_final)
        finais.append((tipo, nome_final))
        mapa[(tipo, nome)] = nome_final
    # Conteudo primeiro, vinculos depois: assim vinculo declarado
    # dos dois lados (foco->prioridade e prioridade->foco) entra
    # junto, sem um lado apagar o outro.
    for exportacao, (_tipo, nome_final) in zip(exportacoes, finais):
        if exportacao["tipo"] == "foco":
            perfis[nome_final] = list(exportacao["aplicativos"])
        else:
            dados["profiles"][nome_final] = dict(
                exportacao["niveis"])
    for exportacao, substituir, (_tipo, nome_final) in zip(
            exportacoes, substituicoes, finais):
        if not substituir:
            continue
        if exportacao["tipo"] == "foco":
            dados["links"][nome_final] = []
        else:
            for ligados in dados["links"].values():
                while nome_final in ligados:
                    ligados.remove(nome_final)
    for exportacao, (_tipo, nome_final) in zip(exportacoes, finais):
        if exportacao["tipo"] == "foco":
            ligados = dados["links"].setdefault(nome_final, [])
            for vinculo in exportacao["prioridades_vinculadas"]:
                alvo = mapa.get(("prioridade", vinculo), vinculo)
                if alvo not in ligados:
                    ligados.append(alvo)
        else:
            for vinculo in exportacao["perfis_foco_vinculados"]:
                origem = mapa.get(("foco", vinculo), vinculo)
                ligados = dados["links"].setdefault(origem, [])
                if nome_final not in ligados:
                    ligados.append(nome_final)
    vinculos = _aplicar_vinculos_processo_importados(
        exportacoes, finais, substituicoes, vinculos_processo)
    return finais, perfis, dados, vinculos


def nome_arquivo_perfil(tipo, nome):
    """Nome de arquivo sugerido ao exportar, seguro em qualquer PC."""
    slug = re.sub(r"[^a-z0-9]+", "-",
                  str(nome).lower().encode("ascii", "ignore")
                  .decode("ascii")).strip("-")[:60].strip("-")
    return f"modo-foco-{tipo}-{slug or 'perfil'}.json"


def nomes_arquivos_exportacao(exportacoes, existentes=(),
                              substituir_existentes=False):
    """Nome de arquivo de cada perfil exportado separado.

    Nunca repete nome dentro da mesma exportacao. Arquivo que ja
    existe na pasta so e substituido se a pessoa escolheu isso;
    sem essa escolha, o novo ganha " (2)", " (3)"... no nome."""
    usados = set() if substituir_existentes else {
        str(nome).lower() for nome in existentes or []}
    nomes = []
    for exportacao in exportacoes or []:
        base = nome_arquivo_perfil(exportacao["tipo"],
                                   exportacao["nome"])
        candidato = base
        numero = 2
        while candidato.lower() in usados:
            candidato = f"{base[:-5]} ({numero}).json"
            numero += 1
        usados.add(candidato.lower())
        nomes.append(candidato)
    return nomes

WM_CLOSE = 0x0010


class PROCESSENTRY32W(ctypes.Structure):
    _fields_ = [
        ("dwSize", wt.DWORD), ("cntUsage", wt.DWORD), ("th32ProcessID", wt.DWORD),
        ("th32DefaultHeapID", ctypes.POINTER(ctypes.c_ulong)),
        ("th32ModuleID", wt.DWORD), ("cntThreads", wt.DWORD),
        ("th32ParentProcessID", wt.DWORD), ("pcPriClassBase", ctypes.c_long),
        ("dwFlags", wt.DWORD), ("szExeFile", wt.WCHAR * 260),
    ]


class PROCESS_MEMORY_COUNTERS(ctypes.Structure):
    _fields_ = [
        ("cb", wt.DWORD), ("PageFaultCount", wt.DWORD),
        ("PeakWorkingSetSize", ctypes.c_size_t), ("WorkingSetSize", ctypes.c_size_t),
        ("QuotaPeakPagedPoolUsage", ctypes.c_size_t), ("QuotaPagedPoolUsage", ctypes.c_size_t),
        ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
        ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
        ("PagefileUsage", ctypes.c_size_t), ("PeakPagefileUsage", ctypes.c_size_t),
    ]


def process_path(pid):
    """Caminho do executavel; vazio quando nao da para ler. Falha
    aqui vira motivo "caminho nao lido", nunca erro do ciclo."""
    handle = _open_process_query(pid)
    if not handle:
        return ""
    try:
        size = wt.DWORD(32768)
        buf = ctypes.create_unicode_buffer(size.value)
        if kernel32.QueryFullProcessImageNameW(
                handle, 0, buf, ctypes.byref(size)):
            return buf.value
        return ""
    except Exception:
        return ""
    finally:
        _fechar_handle(handle)


def process_memory(pid):
    handle = _open_process_query(pid)
    if not handle or psapi is None:
        _fechar_handle(handle)
        return 0
    try:
        counters = PROCESS_MEMORY_COUNTERS()
        counters.cb = ctypes.sizeof(counters)
        if psapi.GetProcessMemoryInfo(
                handle, ctypes.byref(counters), counters.cb):
            return counters.WorkingSetSize
        return 0
    except Exception:
        return 0
    finally:
        _fechar_handle(handle)


def process_session(pid):
    """Sessao do processo: 0 = servicos do Windows, 1+ = usuario logado.
    None quando nao da para saber (na duvida, nao mexe)."""
    if kernel32 is None:
        return None
    try:
        session = wt.DWORD()
        if kernel32.ProcessIdToSessionId(pid, ctypes.byref(session)):
            return session.value
    except Exception:
        pass
    return None


TOKEN_QUERY = 0x0008


def process_is_system(pid):
    """True se roda como SYSTEM, False se e conta de usuario,
    None quando nao da para saber. Token e advapi32; qualquer falha
    vira None (conta incerta, motivo na lista), nunca excecao que
    derruba o limitador inteiro."""
    if kernel32 is None or advapi32 is None:
        return None
    handle = _open_process_query(pid)
    if not handle:
        return None
    token = wt.HANDLE()
    try:
        if not advapi32.OpenProcessToken(handle, TOKEN_QUERY,
                                         ctypes.byref(token)):
            return None
        try:
            # TokenUser = 1: SID do dono do processo.
            size = wt.DWORD()
            advapi32.GetTokenInformation(token, 1, None, 0,
                                         ctypes.byref(size))
            if not size.value:
                return None
            buffer = ctypes.create_string_buffer(size.value)
            if not advapi32.GetTokenInformation(token, 1, buffer,
                                                size.value,
                                                ctypes.byref(size)):
                return None
            sid = ctypes.cast(buffer, ctypes.POINTER(ctypes.c_void_p))[0]
            text = wt.LPWSTR()
            if not advapi32.ConvertSidToStringSidW(
                    sid, ctypes.byref(text)):
                return None
            try:
                return text.value == "S-1-5-18"  # NT AUTHORITY\SYSTEM
            finally:
                leitura_auxiliar_segura(
                    kernel32.LocalFree, None, text)
        finally:
            _fechar_handle(token.value)
    except Exception:
        return None
    finally:
        _fechar_handle(handle)


class _UNICODE_STRING(ctypes.Structure):
    _fields_ = [("Length", wt.USHORT), ("MaximumLength", wt.USHORT),
                ("Buffer", wt.LPWSTR)]


def process_command_line(pid):
    """Linha de comando via NtQueryInformationProcess (classe 60,
    ProcessCommandLineInformation). Vazio quando nao da para ler."""
    if kernel32 is None or ntdll is None:
        return ""
    handle = _open_process_query(pid)
    if not handle:
        return ""
    try:
        size = wt.ULONG()
        ntdll.NtQueryInformationProcess(handle, 60, None, 0,
                                        ctypes.byref(size))
        if not size.value:
            return ""
        buffer = ctypes.create_string_buffer(size.value)
        status = ntdll.NtQueryInformationProcess(
            handle, 60, buffer, size.value, ctypes.byref(size))
        if status != 0:
            return ""
        info = ctypes.cast(buffer, ctypes.POINTER(_UNICODE_STRING)).contents
        return info.Buffer or ""
    except Exception:
        return ""
    finally:
        _fechar_handle(handle)


def process_cpu_seconds(pid):
    """Tempo de CPU acumulado (kernel + usuario), em segundos.
    None quando nao da para ler; um processo ilegivel nao derruba
    a medicao dos outros."""
    if kernel32 is None:
        return None
    handle = _open_process_query(pid)
    if not handle:
        return None
    try:
        creation, exit_, kernel, user = (wt.FILETIME() for _ in range(4))
        if not kernel32.GetProcessTimes(
                handle, ctypes.byref(creation), ctypes.byref(exit_),
                ctypes.byref(kernel), ctypes.byref(user)):
            return None
        total = (((kernel.dwHighDateTime << 32) | kernel.dwLowDateTime)
                 + ((user.dwHighDateTime << 32) | user.dwLowDateTime))
        return total / 10_000_000  # FILETIME conta intervalos de 100ns
    except Exception:
        return None
    finally:
        _fechar_handle(handle)


def list_processes(cache=None):
    """cache (pid -> dados estaveis) deixa o ciclo de 1 segundo do
    limitador leve: caminho, sessao e linha de comando nao mudam
    durante a vida do processo, entao le uma vez so."""
    if kernel32 is None:
        return []
    snap = leitura_auxiliar_segura(
        kernel32.CreateToolhelp32Snapshot, None,
        TH32CS_SNAPPROCESS, 0)
    if not snap or snap == ctypes.c_void_p(-1).value:
        return []
    result = []
    try:
        entry = PROCESSENTRY32W()
        entry.dwSize = ctypes.sizeof(entry)
        ok = leitura_auxiliar_segura(
            kernel32.Process32FirstW, False, snap, ctypes.byref(entry))
        while ok:
            pid = entry.th32ProcessID
            name = entry.szExeFile
            if pid > 4:
                lower = name.lower()
                cached = cache.get(pid) if cache is not None else None
                if cached is None or cached.get("lower") != lower:
                    cached = {
                        "lower": lower,
                        "path": leitura_auxiliar_segura(process_path, "", pid),
                        "session": leitura_auxiliar_segura(
                            process_session, None, pid),
                        # Linha de comando so do WebView2: e dela que
                        # sai o dono (--webview-exe-name/--user-data-dir).
                        "command_line": (
                            leitura_auxiliar_segura(
                                process_command_line, "", pid)
                            if lower == "msedgewebview2.exe" else ""),
                    }
                    if cache is not None:
                        cache[pid] = cached
                elif not cached.get("path") \
                        or cached.get("session") is None \
                        or (lower == "msedgewebview2.exe"
                            and not cached.get("command_line")):
                    # Leitura que falhou uma vez nao fica congelada
                    # para sempre: caminho vazio ou sessao incerta
                    # excluiria o processo do limitador sem motivo
                    # visivel. Tenta de novo ate preencher.
                    if not cached.get("path"):
                        cached["path"] = leitura_auxiliar_segura(
                            process_path, "", pid)
                    if cached.get("session") is None:
                        cached["session"] = leitura_auxiliar_segura(
                            process_session, None, pid)
                    if lower == "msedgewebview2.exe" \
                            and not cached.get("command_line"):
                        cached["command_line"] = \
                            leitura_auxiliar_segura(
                                process_command_line, "", pid)
                result.append({
                    "pid": pid, "parent": entry.th32ParentProcessID,
                    "name": name, "lower": lower,
                    "path": cached["path"],
                    "memory": 0 if cache is not None else
                    leitura_auxiliar_segura(process_memory, 0, pid),
                    "session": cached["session"],
                    "command_line": cached["command_line"],
                })
            ok = leitura_auxiliar_segura(
                kernel32.Process32NextW, False, snap,
                ctypes.byref(entry))
    except Exception:
        # Snapshot ilegivel devolve o que ja leu; nao derruba o ciclo.
        pass
    finally:
        _fechar_handle(snap)
    return result


def visible_windows():
    """pid -> [hwnd, ...] de janelas visiveis com titulo."""
    windows = {}
    if user32 is None:
        return windows

    @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    def callback(hwnd, _lparam):
        try:
            if user32.IsWindowVisible(hwnd) and \
                    user32.GetWindowTextLengthW(hwnd) > 0:
                pid = wt.DWORD()
                user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
                windows.setdefault(pid.value, []).append(hwnd)
        except Exception:
            pass
        return True

    leitura_auxiliar_segura(user32.EnumWindows, False, callback, 0)
    return windows


def version_parts(version):
    """'v1.5.2.25' -> (1, 5, 2, 25), para comparar versoes."""
    return tuple(int(x) for x in re.findall(r"\d+", str(version))[:4])


def update_silenced(config, latest):
    """True se a pessoa mandou nao perguntar mais desta versao.

    A escolha fica salva nas configuracoes e persiste entre aberturas
    e atualizacoes: so volta a perguntar quando sair versao mais nova
    que a silenciada.
    """
    silenced = str(config.get("atualizacao_silenciada_ate", ""))
    return bool(silenced) and version_parts(silenced) >= version_parts(latest)


UPDATE_INTERVALS = [5, 10, 15, 30, 60, 120]  # minutos, escolhiveis
UPDATE_CUSTOM_MAX_MINUTES = 1440
RAM_LIMIT_MAX_MB = 65536
CPU_TRIGGER_MAX_SECONDS = 30


# --- Validacao de caixas de texto -------------------------------------
# REGRA DO APP, para campo atual e futuro: caixa nova nasce validada
# com aplicar_validacao_entrada(widget, tipo, maximo). Caractere que
# nao faz sentido no campo simplesmente nao entra, nem colando:
# numero nao aceita letra ("yes" numa caixa de numero, nunca), decimal
# aceita um separador so (virgula ou ponto) e texto livre nao aceita
# caractere de controle. Campo vazio durante a edicao e permitido
# (apagar tudo para digitar de novo); o valor final continua corrigido
# ao sair do campo ou apertar Enter, como cada campo ja fazia.
def entrada_inteira_valida(texto, maximo=None):
    """Inteiro em digitacao: vazio ou so digitos, ate o maximo."""
    texto = "" if texto is None else str(texto)
    if texto == "":
        return True
    if not texto.isascii() or not texto.isdigit():
        return False
    return maximo is None or int(texto) <= maximo


def entrada_decimal_valida(texto):
    """Decimal em digitacao: digitos e no maximo um separador
    (virgula ou ponto). Vazio, '1,' e ',5' valem enquanto digita;
    separador duplicado, sinal, letra e espaco nao entram."""
    texto = "" if texto is None else str(texto)
    if texto == "":
        return True
    return re.fullmatch(r"(?:[0-9]+(?:[,.][0-9]*)?|[,.][0-9]*)",
                        texto) is not None


def entrada_texto_valida(texto):
    """Texto livre (nome de perfil): qualquer caractere visivel,
    nenhum de controle (tab, quebra de linha e afins nao entram).
    Vazio/so espacos e barrado na criacao, nao na digitacao."""
    texto = "" if texto is None else str(texto)
    return all(ord(c) >= 32 and ord(c) != 127 for c in texto)


def validar_entrada(tipo, texto, maximo=None):
    """Despacha pela regra do tipo: 'inteiro', 'decimal' ou 'texto'."""
    if tipo == "inteiro":
        return entrada_inteira_valida(texto, maximo)
    if tipo == "decimal":
        return entrada_decimal_valida(texto)
    if tipo == "texto":
        return entrada_texto_valida(texto)
    raise ValueError(f"tipo de entrada desconhecido: {tipo!r}")


def aplicar_validacao_entrada(widget, tipo, maximo=None):
    """Liga a validacao na digitacao de um Entry/Spinbox.

    O tkinter chama a funcao com o texto proposto (%P) antes de
    aceitar cada tecla, apagar, selecionar-e-substituir e colar:
    retornando False, nada daquilo entra."""
    comando = widget.register(
        lambda proposto: validar_entrada(tipo, proposto, maximo))
    widget.configure(validate="key", validatecommand=(comando, "%P"))
    return widget


def largura_texto_reativo(largura_janela, margem=54):
    """Largura de quebra de um texto explicativo, em pixels.

    O texto acompanha a janela: encolheu, a palavra que nao cabe
    desce para a linha de baixo em vez de cortar na lateral. A
    margem soma notebook, barra de rolagem quando houver e o
    respiro do proprio rotulo. Largura invalida ou pequena demais
    (o primeiro Configure, antes da janela existir de verdade)
    devolve None: quem chama mantem a largura anterior, sem
    espremer o texto numa coluna de poucos pixels."""
    try:
        largura = int(largura_janela)
        margem = int(margem)
    except (TypeError, ValueError):
        return None
    if largura < 240 or margem < 0:
        return None
    return max(80, largura - margem)


# Explicacoes das abas com setinha, na mesma logica dos ajudantes
# da lista: fechado mostra so a setinha e o nome do assunto, sem
# ocupar espaco; clicou, a explicacao desce embaixo. O titulo e o
# assunto, curto e em linguagem de usuario, nunca a palavra
# "explicacao". O controle (botao, caixa, escolha) fica sempre
# visivel: esconder a explicacao nunca esconde o controle.
TITULOS_EXPLICACOES = {
    "foco_pode_rodar": "O que pode rodar",
    "config_reabrir": "Reabrir ao desativar",
    "config_aplicativo_fechar": "Quando o aplicativo fechar",
    "config_atualizacao": "Perguntas de atualização",
    "config_memoria_voltar": "Memória de quem voltar",
    "config_jogo_abrir": "Quando um jogo abrir",
    "config_icones_ocultos": "Ícones ocultos",
    "config_copias_antigas": "Cópias antigas na pasta",
    "config_desinstalar": "Desinstalar o Modo Foco",
    "config_limpar_dados": "Limpar perfis e configurações",
    "cpu_como_trabalha": "Como o limitador trabalha",
    "cpu_desligado_padrao": "Desligado é o padrão",
    "cpu_limite_aplicativo": "Limite por aplicativo",
    "cpu_quanto_nesta_maquina": "Quanto isso é nesta máquina",
    "cpu_ajuste_media": "Ajuste para a média ficar no limite",
    "cpu_esperar": "Esperar antes de limitar",
    "prioridade_aplicativos": "Prioridade dos aplicativos",
    "prioridade_perfis_ligados": "Perfis de foco ligados",
    "foco_compartilhar": "Compartilhar perfil",
    "prioridade_compartilhar": "Compartilhar perfil",
    "foco_vinculo_processo": "Abrir um aplicativo e oferecer o perfil",
    "valvula_como_trabalha": "Como a válvula trabalha",
    "valvula_erro_interno": "Erro interno repetido",
    "valvula_renascendo": "Aplicativo que abre de novo sem parar",
    "valvula_windows_recusando": "Windows recusando o limite",
    "valvula_cpu_propria": "O próprio Modo Foco pesando",
    "valvula_fechamento_fora": "Nunca fechar fora da lista conhecida",
    "valvula_registro": "O que a válvula já fez",
    "cpu_afinidade": "Núcleos só para o fundo",
    "cpu_prioridade_disco": "Fila do disco",
    "config_assistente": "Assistente inicial",
}


def setinha_explicacao(aberta):
    """Setinha do menu: para baixo aberta, para o lado fechada,
    igual a dos ajudantes na lista de aplicativos."""
    return "\u25bc" if aberta else "\u25b6"


def alternar_explicacao(abertas, chave):
    """Abre se estava fechada, fecha se estava aberta.

    O estado mora no conjunto de chaves abertas, fora dos
    widgets: trocar de aba ou atualizar lista nao fecha a
    setinha que a pessoa abriu. Padrao e conjunto vazio, ou
    seja, toda explicacao nasce fechada."""
    if chave in abertas:
        abertas.discard(chave)
    else:
        abertas.add(chave)
    return chave in abertas


# Novidades das ultimas versoes, embutidas no aplicativo: a aba
# Novidades nao consulta a internet. Cada versao e (versao,
# assuntos), e cada assunto e (titulo, texto curto), na mesma
# logica da setinha: fechado so aparece o titulo. A lista fica da
# mais nova para a mais antiga; quando sair release nova, a versao
# nova entra no topo e a mais antiga cai fora, mantendo tres.
# So entra aqui o que ja saiu em release: recurso ainda em teste
# nao vira novidade antes da hora.
SITE_MODO_FOCO = "https://developer-freitas.github.io/Modo-Foco/"


def abrir_site_modo_foco():
    """Abre o site do projeto no navegador padrao."""
    import webbrowser
    return webbrowser.open(SITE_MODO_FOCO)


NOVIDADES = (
    ("v1.14", (
        ("Válvula de escape",
         "Aba própria, ligada por padrão. Se algo der problema, "
         "ela ignora o que ia dar errado, registra e avisa "
         "depois, sem roubar sua tela. Só na décima vez do "
         "mesmo problema ela desliga a parte com problema."),
        ("Aplicativo vinculado ao perfil",
         "Vincule um aplicativo a um perfil: quando ele abrir "
         "com o Modo Foco aberto, ele oferece o perfil "
         "vinculado, perguntando toda vez, com a prioridade "
         "ligada já marcada junto."),
        ("Núcleos e disco do fundo",
         "Na aba Limitador de CPU, duas opções novas desligadas "
         "por padrão: mandar o fundo para poucos núcleos, "
         "você escolhe quantos, e baixar a prioridade de "
         "disco dele. Valem só durante o foco e restauram ao "
         "desativar."),
        ("Assistente dentro da janela",
         "Na primeira abertura, um cartão dentro do próprio "
         "Modo Foco explica cada coisa, aba por aba. Continuar "
         "avança item a item, pular etapa pula a aba inteira. "
         "Atualização mostra só o que chegou de novo."),
    )),
    ("v1.13", (
        ("Pasta só com o executável",
         "Na pasta visível fica só o ModoFoco.exe. As peças "
         "internas moram escondidas na pasta de dados do "
         "usuário, junto dos perfis, e se montam sozinhas na "
         "primeira abertura, mesmo depois de atualizar."),
        ("Desinstalar e limpar, separados",
         "Em Configurações, Desinstalar tira o Modo Foco de "
         "vez, com peças, atalhos e perfis. Limpar apaga só "
         "perfis e configurações e deixa o aplicativo como "
         "novo. Os dois perguntam antes e mandam para a "
         "Lixeira."),
        ("Minimizar e fechar",
         "Minimizar fica na barra de tarefas. Fechar no X vai "
         "para os ícones ocultos e o Modo Foco continua "
         "rodando; sair de verdade é pelo menu do ícone."),
    )),
    ("v1.12", (
        ("Perfis mudaram de casa",
         "Perfis e configurações agora moram na pasta de dados "
         "do usuário, então atualizar não apaga perfil. Na "
         "primeira abertura, se ficarem cópias antigas na pasta "
         "do aplicativo, ele pergunta se quer excluir para não "
         "poluir."),
        ("Exportar e importar vários perfis",
         "Ao exportar, dá para marcar vários perfis e juntar "
         "tudo num arquivo só para mandar a um amigo, ou gerar "
         "um arquivo por perfil. Importar valida tudo antes e "
         "recusa perfil fora do padrão, sem mexer nos seus."),
        ("Aba Novidades com link para o site",
         "Esta aba conta, curto e com setinha, o que mudou nas "
         "últimas três versões. Embaixo dela tem o link para o "
         "site, onde fica o histórico completo."),
        ("Licença nova",
         "Uso pessoal continua grátis e o código continua "
         "aberto para ler, estudar e contribuir. Uso comercial "
         "só com permissão do autor."),
    )),
)


def novidades_recentes(limite=3):
    """Ultimas versoes da aba Novidades, da mais nova para a
    mais antiga, no maximo o limite pedido (tres, o padrao)."""
    try:
        limite = int(limite)
    except (TypeError, ValueError):
        limite = 3
    if limite < 0:
        limite = 0
    return NOVIDADES[:limite]


# Nome de perfil nao tem limite de caracteres na digitacao: o cara
# pode nomear com 50 processos ("Discord + Battlefield + ...").
# O corte e so de exibicao, para nome gigante nao estourar a
# interface. Formato: inicio que cabe + " +N", com o sinal de mais
# na frente e N sendo a quantidade de PALAVRAS que ficaram fora de
# vista. Exemplo: "Discord + Battlefield +50". O nome completo
# continua salvo e usado internamente sem corte.
#
# O que conta como palavra: em cada trecho separado por espaco,
# removem-se TODOS os caracteres especiais (qualquer coisa que nao
# seja letra -- acento conta como letra -- nem digito). O trecho
# conta se o que sobra tiver pelo menos 2 letras ("Disc*rd" conta,
# porque tirando o "*" forma "Discord") ou pelo menos 2 digitos
# (numero como "2026" conta como termo). Sinal solto ("+", "-",
# aspas), letra sozinha e digito sozinho nao contam. Se nenhuma
# palavra de verdade ficou oculta (so sinais/letras soltas), o
# sufixo e so " …", sem "+0" enganoso.
# Limites em caracteres, casados com a largura de cada caixinha:
# seletor de perfil de foco (width=36), seletor de prioridade
# (width=27, a linha dele tem rotulo maior e os mesmos botoes),
# caixinha de vinculo entre perfis e mensagens/log.
NOME_PERFIL_LIMITE_FOCO = 36
NOME_PERFIL_LIMITE_PRIORIDADE = 27
NOME_PERFIL_LIMITE_VINCULO = 30
NOME_PERFIL_LIMITE_MENSAGEM = 60


def _trecho_e_palavra(trecho):
    """Trecho separado por espaco conta como palavra?

    Tira todo caractere especial (o que nao e letra nem digito) e
    ve se sobra palavra: 2+ letras, ou numero de 2+ digitos. Sinal
    solto, letra sozinha e digito sozinho nao contam."""
    letras = sum(1 for c in trecho if c.isalpha())
    digitos = sum(1 for c in trecho if c.isdigit())
    return letras >= 2 or digitos >= 2


def _sufixo_palavras_ocultas(quantidade):
    if quantidade <= 0:
        return " …"
    return f" +{quantidade}"


def nome_exibicao(nome, limite):
    """Nome para mostrar, cortado no limite da caixinha.

    Curto (ate o limite) mostra inteiro, sem sufixo. Longo mostra o
    maior inicio de trechos inteiros que cabe junto do sufixo
    " +N" (N = palavras de verdade fora de vista, pela regra de
    _trecho_e_palavra; so sinais/letras soltas ocultos viram " …",
    sem "+0"). O inicio exibido termina numa palavra de verdade,
    para nao ficar sinal solto colado no sufixo. Se nem a primeira
    palavra cabe inteira (palavra gigante sem espaco), corta no
    meio dela mesmo, e ela conta como oculta. O resultado nunca
    passa do limite."""
    nome = "" if nome is None else str(nome)
    if len(nome) <= limite:
        return nome
    trechos = list(re.finditer(r"\S+", nome))
    if not trechos:
        return nome[:limite]
    e_palavra = [_trecho_e_palavra(t.group()) for t in trechos]
    total_palavras = sum(e_palavra)
    # Palavras ocultas depois de cada trecho, para nao recontar.
    ocultas_depois = []
    restantes = total_palavras
    for palavra in e_palavra:
        if palavra:
            restantes -= 1
        ocultas_depois.append(restantes)
    for mostrados in range(len(trechos) - 1, 0, -1):
        if not e_palavra[mostrados - 1]:
            continue
        inicio = nome[:trechos[mostrados - 1].end()]
        exibido = inicio + _sufixo_palavras_ocultas(
            ocultas_depois[mostrados - 1])
        if len(exibido) <= limite:
            return exibido
    # Nem a primeira palavra inteira coube: corta no meio, e todas
    # as palavras contam como fora de vista (nenhuma aparece inteira).
    sufixo = _sufixo_palavras_ocultas(total_palavras)
    inicio = nome[:max(1, limite - len(sufixo))].rstrip()
    return inicio + sufixo


def mapa_exibicao(nomes, limite):
    """{texto exibido: nome completo}, para seletor mostrar cortado
    sem perder qual perfil e qual. Se dois nomes cortados ficarem
    iguais na tela, o segundo ganha " (2)", " (3)"... no fim,
    encolhendo o inicio para continuar cabendo no limite."""
    mapa = {}
    for nome in nomes:
        exibido = nome_exibicao(nome, limite)
        if exibido not in mapa:
            mapa[exibido] = nome
            continue
        numero = 2
        while True:
            marca = f" ({numero})"
            # Sufixo do corte (" +N" ou " …") fica; quem encolhe
            # para caber a marca e o inicio.
            achou = re.search(r"( \+\d+| …)$", exibido)
            if achou:
                inicio = exibido[:achou.start()]
                sufixo = achou.group(1)
                corte = max(1, limite - len(sufixo) - len(marca))
                candidato = inicio[:corte].rstrip() + sufixo + marca
            else:
                candidato = exibido[:limite - len(marca)].rstrip() + marca
            if candidato not in mapa:
                mapa[candidato] = nome
                break
            numero += 1
    return mapa


def update_interval_minutes(config):
    """Intervalo escolhido, com 30 de padrao e trava nos valores da lista."""
    try:
        minutes = int(config.get("intervalo_atualizacao_minutos", 30))
    except (TypeError, ValueError):
        return 30
    return max(1, min(UPDATE_CUSTOM_MAX_MINUTES, minutes))


def update_due(last_check, now, minutes):
    return now - last_check >= minutes * 60


GAME_EXES = {"bf4.exe", "bf4x86.exe", "genshinimpact.exe",
             "robloxplayerbeta.exe", "leagueclient.exe"}


def reclaimable_mb(groups, allowed):
    """RAM estimada que ativar o foco libera: soma do que vai fechar."""
    return sum(g["memory"] for g in groups
               if g["lower"] not in allowed) / (1024 * 1024)


def newly_started_games(previous, current):
    """Jogos que acabaram de abrir (nao estavam rodando antes)."""
    return (current & GAME_EXES) - previous


def over_ram_limit(memory_mb, limit_mb):
    """Fechar de novo quem voltar: esta opcao e o liga/desliga.

    Desligado (0 ou menos) = ninguem e fechado de novo. Com
    valor, so fecha quem voltar usando mais memoria que ele,
    quantas vezes voltar: nao existe mais numero maximo de
    fechamentos nas Configuracoes, esse papel e da valvula de
    escape. Valor que nao da para ler conta como desligado."""
    try:
        limit_mb = float(limit_mb)
    except (TypeError, ValueError):
        return False
    return limit_mb > 0 and memory_mb > limit_mb


def migrar_config(config):
    """Configuracao salva de versao antiga, sem quebrar nada.

    A opcao \"Fechar o mesmo aplicativo no maximo\" saiu das
    Configuracoes. Quem tinha ela Desligado (o padrao) nao
    tinha fechamento de novo: a opcao de memoria desliga junto,
    para o comportamento continuar o mesmo. Quem tinha numero
    ou Indefinidamente continua fechando quem voltar acima da
    memoria escolhida; memoria Desligado ali queria dizer
    \"qualquer tamanho\", e vira 1 MB, o menor valor que a tela
    aceita. A chave antiga sai da memoria e do arquivo no
    proximo salvar."""
    if not isinstance(config, dict):
        return {}
    config = dict(config)
    if "limite_fechamentos" in config:
        limite = config.pop("limite_fechamentos")
        try:
            limite = int(limite)
        except (TypeError, ValueError):
            limite = 0
        if limite == 0:
            config["limitador_ram_mb"] = 0
        elif not config.get("limitador_ram_mb"):
            config["limitador_ram_mb"] = 1
    return config


_publisher_cache = {}


def publisher_of(path):
    """Editora do aplicativo, da assinatura/informacao do arquivo.
    Vazio quando nao da para ler. Com cache: le uma vez por caminho."""
    if not path or os.name != "nt":
        return ""
    if path in _publisher_cache:
        return _publisher_cache[path]
    result = ""
    try:
        version = version_dll
        if version is None:
            return ""
        size = version.GetFileVersionInfoSizeW(path, None)
        if size:
            buffer = ctypes.create_string_buffer(size)
            if version.GetFileVersionInfoW(path, 0, size, buffer):
                ptr = ctypes.c_void_p()
                length = ctypes.c_uint()
                if version.VerQueryValueW(
                        buffer, "\\VarFileInfo\\Translation",
                        ctypes.byref(ptr), ctypes.byref(length)):
                    lang, codepage = ctypes.cast(
                        ptr, ctypes.POINTER(ctypes.c_ushort * 2)).contents
                    key = (f"\\StringFileInfo\\{lang:04x}{codepage:04x}"
                           "\\CompanyName")
                    if version.VerQueryValueW(
                            buffer, key, ctypes.byref(ptr),
                            ctypes.byref(length)) and length.value:
                        result = ctypes.wstring_at(ptr.value).strip()
    except Exception:
        result = ""
    _publisher_cache[path] = result
    return result


def is_closeable(proc):
    # Regra de ouro: so fecha o que esta na lista de aplicativos conhecidos.
    # Servico, driver, licenca e qualquer desconhecido ficam intocados.
    if proc["lower"] not in CLOSEABLE:
        return False
    if proc["lower"] in PROTECTED:
        return False
    if proc["pid"] in (os.getpid(), os.getppid()):
        return False
    return True


def group_apps(processes, windows):
    groups = {}
    for proc in processes:
        if not is_closeable(proc):
            continue
        group = groups.setdefault(proc["lower"], {
            "name": proc["name"], "lower": proc["lower"], "pids": [],
            "memory": 0, "path": proc["path"], "has_window": False,
            "parents": [],
        })
        group["pids"].append(proc["pid"])
        group["parents"].append(proc.get("parent", 0))
        group["memory"] += proc["memory"]
        if proc["pid"] in windows:
            group["has_window"] = True
        if not group["path"] and proc["path"]:
            group["path"] = proc["path"]
    # Filhos diretos rodando agora, agregados por nome: e informacao
    # para mostrar embaixo do pai marcado quem cai junto com ele.
    # Filho desconhecido NAO vira item fechavel por causa disso; a
    # lista fechada continua mandando em quem fecha.
    by_pid = {proc["pid"]: proc for proc in processes}
    for group in groups.values():
        filhos = {}
        for pid in group["pids"]:
            for proc in processes:
                if proc.get("parent") != pid:
                    continue
                if proc["lower"] in (group["lower"], WEBVIEW_EXE):
                    continue
                if proc["lower"] in PROTECTED:
                    continue
                filho = filhos.setdefault(proc["lower"], {
                    "name": proc["name"], "lower": proc["lower"],
                    "pids": [], "memory": 0})
                filho["pids"].append(proc["pid"])
                filho["memory"] += proc["memory"]
        group["filhos"] = sorted(filhos.values(),
                                  key=lambda f: -f["memory"])
    result = list(groups.values())
    # WebView2 entra por dono, nunca como item generico solto.
    result.extend(webview_groups(processes))
    return sorted(result, key=lambda g: -g["memory"])


def grupos_que_vao_junto(lower, groups):
    """Grupos que sao marcados junto com este (familia inteira):
    dependencias conhecidas, familia descoberta (pai, filho, mesma
    pasta, nome derivado) em cadeia, e o WebView2 do dono (ou o dono,
    se o item for o WebView2). E o que a lista mostra indentado
    embaixo do pai marcado: quem e afetado junto com ele."""
    by_lower = {g["lower"]: g for g in groups}
    if lower not in by_lower:
        return []
    vistos = {lower}
    fila = [lower]
    while fila:
        atual = fila.pop()
        proximos = set(with_dependencies([atual]))
        proximos |= related_apps(atual, groups)
        grupo = by_lower.get(atual, {})
        if grupo.get("is_webview") and grupo.get("owner"):
            proximos.add(grupo["owner"])
        for outro in groups:
            if (outro.get("is_webview") and not outro.get("orphan")
                    and outro.get("owner") == atual):
                proximos.add(outro["lower"])
        for proximo in proximos:
            if proximo in by_lower and proximo not in vistos:
                vistos.add(proximo)
                fila.append(proximo)
    return [g for g in groups
            if g["lower"] in vistos and g["lower"] != lower]


def ajudantes_travados(groups, marcados):
    """Ajudantes cuja caixinha fica travada: dependencia de
    aplicativo marcado e WebView2 de dono marcado. Marcar o pai
    marca o ajudante junto, entao desmarcar o ajudante sozinho
    nao faz sentido: a caixinha trava e so solta desmarcando o
    pai. Relacao e dirigida (pai -> ajudante), sem trava dos
    dois lados prendendo a pessoa."""
    marcados = {str(n).lower() for n in (marcados or ())}
    travados = set()
    for pai in marcados:
        travados |= with_dependencies([pai]) - {pai}
    for group in groups or ():
        if (group.get("is_webview") and not group.get("orphan")
                and group.get("owner") in marcados):
            travados.add(group["lower"])
    presentes = {g["lower"] for g in groups or ()}
    return travados & presentes


def linhas_filhos(group, groups):
    """Textos indentados embaixo do pai: familia que vai junto
    (dependencia, filho conhecido, WebView2 do dono) e filho direto
    rodando agora. Vazio = pai sem filhos, sem setinha na lista."""
    linhas = []
    mostrados = set()
    for outro in grupos_que_vao_junto(group["lower"], groups):
        mostrados.add(outro["lower"])
        mb = outro["memory"] / (1024 * 1024)
        linhas.append(
            f"\u21b3 {outro['name']}  -  {mb:.0f} MB  -  "
            f"vai junto ({len(outro['pids'])} parte(s) aberta(s))")
    for filho in group.get("filhos", []):
        if filho["lower"] in mostrados:
            continue
        mb = filho["memory"] / (1024 * 1024)
        linhas.append(
            f"\u21b3 {filho['name']}  -  {mb:.0f} MB  -  "
            f"ajudante dele aberto agora ({len(filho['pids'])} parte(s) aberta(s))")
    return linhas


GENERIC_FOLDERS = {"windows", "system32", "syswow64", "program files",
                   "program files (x86)", "programdata", "users", "appdata",
                   "local", "roaming", "temp", "microsoft", "common files"}


def _folder(path):
    import ntpath
    return ntpath.dirname(path or "").lower().replace("/", "\\")


def related_apps(lower, groups):
    """Familia de um aplicativo, descoberta sozinha:
    - quem ele abriu e quem abriu ele (pai e filho);
    - quem mora na mesma pasta de instalacao;
    - ajudante com nome derivado (steam -> steamwebhelper).
    Pasta generica do Windows nao conta, para nao juntar o que nao e familia.
    """
    by_lower = {g["lower"]: g for g in groups}
    if lower not in by_lower:
        return set()
    me = by_lower[lower]
    result = set()
    my_pids, my_parents = set(me.get("pids", [])), set(me.get("parents", []))
    my_folder = _folder(me.get("path", ""))
    folder_ok = bool(my_folder) and \
        my_folder.rsplit("\\", 1)[-1] not in GENERIC_FOLDERS
    stem = lower[:-4] if lower.endswith(".exe") else lower
    for group in groups:
        other = group["lower"]
        if other == lower:
            continue
        if set(group.get("parents", [])) & my_pids:
            result.add(other)
        elif set(group.get("pids", [])) & my_parents:
            result.add(other)
        elif folder_ok and _folder(group.get("path", "")) == my_folder:
            result.add(other)
        elif len(stem) >= 4 and other.startswith(stem):
            result.add(other)
    return result


# --- WebView2 por dono -------------------------------------------------
# msedgewebview2.exe e o motor do Edge embutido dentro de outro
# programa. Fechar solto, com o dono aberto, deixa painel em branco e
# o dono recria: por isso ele NUNCA entra como item generico. Cada
# grupo aparece pelo dono ("WebView2 do Muse") e so fecha junto com
# ele, ou sozinho quando e orfao (dono ja morreu). Na duvida sobre
# quem e o dono, o grupo nem aparece. Chrome nao usa WebView2.
WEBVIEW_EXE = "msedgewebview2.exe"
WEBVIEW_OWNER_NAMES = {
    "muse.exe": "Muse", "claude.exe": "Muse",
    "ms-teams.exe": "Teams", "teams.exe": "Teams",
    "outlook.exe": "Outlook", "olk.exe": "Outlook",
    "whatsapp.exe": "WhatsApp", "whatsapp.root.exe": "WhatsApp",
    "discord.exe": "Discord", "spotify.exe": "Spotify",
    "notion.exe": "Notion", "obsidian.exe": "Obsidian",
    "chatgpt.exe": "ChatGPT", "copilot.exe": "Copilot",
    "msedge.exe": "Edge",
}
# Nome declarado na linha de comando nem sempre e o nome do processo
# rodando (o Teams novo roda como ms-teams.exe, por exemplo).
WEBVIEW_OWNER_ALIASES = {
    "msteams.exe": "ms-teams.exe", "teams.exe": "ms-teams.exe",
}
# Tokens de pasta de dados que confirmam cada dono. A pasta real e
# tipo ...\Packages\MSTeams_8wekyb3d8bbwe\...\EBWebView ou
# ...\5319275A.WhatsAppDesktop_...\EBWebView: o nome do aplicativo
# aparece grudado em outro texto, nao como componente exato.
WEBVIEW_DATA_DIR_TOKENS = {
    "muse.exe": ("muse",), "claude.exe": ("claude",),
    "ms-teams.exe": ("msteams", "teams"),
    "outlook.exe": ("outlook",), "olk.exe": ("outlook",),
    "whatsapp.exe": ("whatsapp",),
    "whatsapp.root.exe": ("whatsapp",),
    "discord.exe": ("discord",), "spotify.exe": ("spotify",),
    "notion.exe": ("notion",), "obsidian.exe": ("obsidian",),
    "chatgpt.exe": ("chatgpt",), "copilot.exe": ("copilot",),
}


def webview_key(owner_lower):
    return f"webview2:{owner_lower or 'orfa'}"


def _normalizar_dono_declarado(nome):
    nome = (nome or "").replace("/", "\\").rsplit("\\", 1)[-1].lower()
    return WEBVIEW_OWNER_ALIASES.get(nome, nome)


def _webview_owner_from_command_line(command_line):
    """Dono declarado na linha de comando do WebView2, se houver."""
    match = re.search(r"--webview-exe-name[= ]\"?([^\"\s]+)",
                      command_line or "", re.IGNORECASE)
    if match:
        return _normalizar_dono_declarado(match.group(1))
    return ""


def _webview_data_dir(command_line):
    # Sem aspas, a pasta pode ter espaco: captura ate o proximo
    # argumento (--alguma-coisa), nao ate o primeiro espaco.
    match = re.search(
        r"--user-data-dir=(?:\"([^\"]+)\"|(.+?)(?=\s+--\w|$))",
        command_line or "", re.IGNORECASE)
    if match:
        return (match.group(1) or match.group(2) or "").strip().lower()
    return ""


def _owner_from_data_dir(data_dir, candidatos):
    """Pasta de dados confirma o dono quando um token conhecido do
    aplicativo aparece num componente do caminho. So dono plausivel
    de WebView2 entra, e so quando UM candidato casa: dois donos
    possiveis e duvida, e na duvida nao aparece."""
    if not data_dir:
        return ""
    componentes = [c for c in re.split(r"[\\/]", data_dir) if c]
    casados = set()
    for lower in candidatos:
        tokens = WEBVIEW_DATA_DIR_TOKENS.get(lower)
        if not tokens:
            continue
        for componente in componentes:
            limpo = re.sub(r"[^a-z0-9]", "", componente)
            if any(token in limpo for token in tokens):
                casados.add(lower)
                break
    # whatsapp.exe e whatsapp.root.exe sao o mesmo dono na pratica:
    # se os dois casaram e um esta rodando, quem manda e o que roda.
    if len(casados) > 1:
        nomes = {WEBVIEW_OWNER_NAMES.get(c, c) for c in casados}
        if len(nomes) == 1:
            rodando = [c for c in casados if c in candidatos]
            return sorted(rodando)[0] if rodando else sorted(casados)[0]
        return ""
    return casados.pop() if casados else ""


def _webview_analise(processes):
    """Analise de cada grupo de WebView2: dono, orfao, visivel e o
    motivo. webview_groups mostra os visiveis; o diagnostico explica
    os escondidos (dono do Windows, conflito, duvida)."""
    by_pid = {p["pid"]: p for p in processes}
    running = {p["lower"] for p in processes}
    webviews = [p for p in processes if p["lower"] == WEBVIEW_EXE]

    def root_of(proc):
        seen = set()
        atual = proc
        while True:
            pai = by_pid.get(atual.get("parent", 0))
            if (pai is None or pai["lower"] != WEBVIEW_EXE
                    or pai["pid"] in seen):
                return atual
            seen.add(atual["pid"])
            atual = pai

    trees = {}
    for proc in webviews:
        trees.setdefault(root_of(proc)["pid"], []).append(proc)

    analises = []
    for root_pid, members in trees.items():
        root = by_pid[root_pid]
        parent = by_pid.get(root.get("parent", 0))
        declared = ""
        data_dir = ""
        for member in members:
            declared = declared or _webview_owner_from_command_line(
                member.get("command_line", ""))
            data_dir = data_dir or _webview_data_dir(
                member.get("command_line", ""))

        # Sobe a arvore a partir do gerente: dono conhecido pode
        # estar alguns niveis acima (dono -> ajudante -> WebView2).
        # Para no primeiro protegido/Explorer/servico: acima dele
        # nao e dono, e o Windows.
        ancestor_owner = ""
        ancestor_blocked = ""
        atual = parent
        seen = set()
        while atual is not None and atual["pid"] not in seen:
            seen.add(atual["pid"])
            lower = atual["lower"]
            if lower == "chrome.exe":
                ancestor_blocked = "chrome"
                break
            if lower in CLOSEABLE and lower not in PROTECTED:
                ancestor_owner = lower
                break
            if lower in PROTECTED or lower in (
                    "services.exe", "svchost.exe"):
                ancestor_blocked = lower
                break
            atual = by_pid.get(atual.get("parent", 0))

        data_owner = _owner_from_data_dir(
            data_dir, running & set(WEBVIEW_DATA_DIR_TOKENS))
        candidatos = {c for c in (ancestor_owner, data_owner)
                      if c and c in running}
        if declared in CLOSEABLE and declared in running:
            candidatos.add(declared)
        # whatsapp.exe x whatsapp.root.exe: mesmo dono, sem conflito.
        if len(candidatos) > 1 and len(
                {WEBVIEW_OWNER_NAMES.get(c, c) for c in candidatos}) == 1:
            candidatos = {ancestor_owner or declared or data_owner}
        conflito = len(candidatos) > 1 or (
            bool(ancestor_owner) and declared in CLOSEABLE
            and declared != ancestor_owner
            and WEBVIEW_OWNER_NAMES.get(declared, declared)
            != WEBVIEW_OWNER_NAMES.get(ancestor_owner, ancestor_owner))

        owner = ""
        orphan = False
        visible = False
        if conflito:
            motivo = "conflito entre pai e dono declarado"
        elif len(candidatos) == 1:
            owner = candidatos.pop()
            visible = True
            motivo = "dono conhecido rodando"
        elif parent is None or (
                declared in CLOSEABLE and declared not in running
                and parent is not None
                and parent["lower"] == "explorer.exe"):
            # Pai morto (ou dono declarado morto com o Explorer de
            # pai): orfao de verdade, fecha sozinho. Rotulo so se
            # a pasta/declarado casar com dono conhecido.
            orphan = True
            visible = True
            owner = declared if declared in CLOSEABLE else \
                _owner_from_data_dir(
                    data_dir, set(WEBVIEW_DATA_DIR_TOKENS))
            if owner in running:
                # Dono vivo nao e orfao: sem confirmacao de que este
                # grupo e dele, nao aparece (nunca fechar motor com
                # dono aberto).
                orphan = False
                visible = False
                motivo = "pai morto mas dono possivel vivo, sem certeza"
            else:
                motivo = "orfao, sem dono vivo"
        elif ancestor_blocked == "chrome":
            motivo = "Chrome nao usa WebView2"
        elif ancestor_blocked:
            motivo = f"dono e do Windows ({ancestor_blocked})"
        else:
            motivo = "dono desconhecido ou incerto"
        analises.append({
            "root_pid": root_pid, "members": members,
            "parent_name": parent["name"] if parent else "",
            "parent_lower": parent["lower"] if parent else "",
            "declared": declared, "data_dir": data_dir,
            "owner": owner, "orphan": orphan, "visible": visible,
            "motivo": motivo,
            "memory": sum(m["memory"] for m in members),
            "pids": [m["pid"] for m in members],
        })
    return analises


def webview_diagnostico(processes):
    """Resumo por grupo de WebView2, incluindo os escondidos e o
    porque. Serve para explicar a memoria que nao aparece na lista."""
    return [{k: a[k] for k in ("root_pid", "parent_name", "declared",
                                "data_dir", "owner", "orphan",
                                "visible", "motivo", "memory", "pids")}
            for a in _webview_analise(processes)]


def webview_groups(processes):
    """Grupos de WebView2 por dono, no mesmo formato de group_apps.

    So aparece grupo com dono conhecido da lista fechada e vivo, ou
    grupo orfao (pai morto). Dono protegido, desconhecido ou incerto:
    o grupo nao aparece e nunca fecha.
    """
    groups = {}
    for analise in _webview_analise(processes):
        if not analise["visible"]:
            continue
        owner = analise["owner"]
        orphan = analise["orphan"]
        key = webview_key(owner or None)
        if orphan:
            label = (f"WebView2 do "
                     f"{WEBVIEW_OWNER_NAMES.get(owner, owner[:-4])} "
                     "(aplicativo fechado)"
                     if owner else
                     "WebView2 sem aplicativo principal")
        else:
            label = ("WebView2 do "
                     + WEBVIEW_OWNER_NAMES.get(
                         owner, owner[:-4] if owner.endswith(".exe")
                         else owner))
        group = groups.setdefault(key, {
            "name": label, "lower": key, "pids": [], "memory": 0,
            "path": "", "has_window": False, "parents": [],
            "is_webview": True, "owner": owner, "orphan": orphan,
            "filhos": [],
        })
        for member in analise["members"]:
            group["pids"].append(member["pid"])
            group["parents"].append(member.get("parent", 0))
            group["memory"] += member["memory"]
    return list(groups.values())


def expand_webview_allowed(allowed, groups):
    """Dono permitido puxa o WebView2 dele; WebView2 permitido puxa o
    dono. Sem cadeia: um dono nunca puxa o WebView2 de outro."""
    result = set(allowed)
    for group in groups:
        if not group.get("is_webview") or group.get("orphan"):
            continue
        if group.get("owner") in result or group["lower"] in result:
            result.add(group["lower"])
            if group.get("owner"):
                result.add(group["owner"])
    return result


# --- Limitador de CPU --------------------------------------------------
# Teto duro por Job Object do Windows, familia somada num job so.
# Quem esta no perfil (pai e filhos) nunca e limitado. Desconhecido
# fora do perfil pode, menos: protegido, sessao 0, conta SYSTEM,
# filho de servico (services.exe) e caminho dentro de C:\Windows.
# Na duvida (sem sessao, sem conta, sem caminho), nao limita.
CPU_CORE_OPTIONS = {"Meio núcleo": 0.5, "Um núcleo": 1.0,
                    "Dois núcleos": 2.0}
CPU_CUSTOM_LABEL = "Personalizado"
CPU_MIN_CORES = 0.5
# Personalizado e porcentagem direta do total da maquina (ex.: 6,2),
# nao quantidade de nucleos: com poucos nucleos, passo de meio nucleo
# e grosso demais para ajuste fino. Faixa livre de 0,1% a 100%; abaixo
# de 1% a aba avisa que o aplicativo pode parecer travado, mas quem
# decide e o usuario.
CPU_MIN_PERCENT = 0.1
CPU_MAX_PERCENT = 100.0
CPU_PERCENT_AVISO = 1.0
# Compensacao declarada do teto: o CpuRate enviado ao Job Object fica
# 8% abaixo do teto escolhido. O Windows segura a MEDIA numa janela
# de tempo, nao instante a instante, e a media observada vinha acima
# do pedido (log real de 2026-12-28: teto 6,25%, media 6,72%, +7,5%).
# Com 8% a menos no CpuRate, a media observada cola no valor
# escolhido. Nao e promessa de nunca passar do teto numa amostra
# curta: rajada em janela de meio segundo continua possivel, e
# nenhum texto do app promete o contrario. Piso: a compensacao nunca
# empurra o teto efetivo para baixo de 0,5% quando o escolhido ja e
# maior que isso, para nao parecer congelado; escolhido menor que o
# piso vai sem compensacao, do jeito que o usuario pediu.
CPU_COMPENSACAO = 0.08
CPU_TETO_EFETIVO_PISO = 0.5
# Gatilho zero = limita na primeira amostra acima do teto. A saida
# nao acompanha o zero: continua exigindo este tempo calmo abaixo do
# teto, para nao ficar entra-sai a cada oscilacao.
CPU_SAIDA_GATILHO_ZERO_SEG = 3
# Ciclo de vigilancia do limitador. Gatilho maior que zero: ciclo
# economico de 1 segundo. Gatilho zero promete "limita na primeira
# amostra acima do teto", entao o ciclo encurta para 0,25s: com
# ciclo de 1s, o zero virava espera de ate 1 segundo na pratica
# (log real de 2026-12-28: queda so em 2,5s). Custo: o ciclo lista
# os processos (caminho/sessao vem do cache) e le o tempo de CPU de
# cada um; sao 4 ciclos por segundo, so enquanto o foco estiver
# ativo, o limitador ligado E o gatilho for zero. Fora disso, 1s.
CPU_CICLO_NORMAL_SEG = 1.0
CPU_CICLO_GATILHO_ZERO_SEG = 0.25


def intervalo_ciclo_cpu(segundos_gatilho, limitador_ligado=True):
    """Intervalo entre ciclos do limitador, em segundos. Zero de
    verdade exige ciclo rapido; o resto fica no ciclo economico."""
    if limitador_ligado and clamp_gatilho_segundos(
            segundos_gatilho) == 0:
        return CPU_CICLO_GATILHO_ZERO_SEG
    return CPU_CICLO_NORMAL_SEG


def clamp_nucleos(valor, maximo):
    """Quantidade de nucleos do teto dentro da faixa da maquina:
    minimo meio nucleo, maximo os nucleos fisicos detectados."""
    try:
        maximo = float(maximo)
    except (TypeError, ValueError):
        maximo = CPU_MIN_CORES
    if maximo != maximo or maximo in (float("inf"), float("-inf")):
        maximo = CPU_MIN_CORES
    maximo = max(CPU_MIN_CORES, maximo)
    try:
        valor = float(valor)
    except (TypeError, ValueError):
        return CPU_MIN_CORES
    if valor != valor or valor in (float("inf"), float("-inf")):
        return CPU_MIN_CORES
    return max(CPU_MIN_CORES, min(maximo, valor))


def parse_nucleos(texto, maximo, ultimo_valido=1.0):
    """Le a quantidade digitada (virgula ou ponto decimal) e corrige
    para a faixa da maquina. Texto invalido volta ao ultimo valido."""
    if isinstance(texto, (int, float)):
        return clamp_nucleos(texto, maximo)
    limpo = str(texto or "").strip().replace(",", ".")
    try:
        valor = float(limpo)
    except ValueError:
        return clamp_nucleos(ultimo_valido, maximo)
    if valor != valor or valor in (float("inf"), float("-inf")):
        return clamp_nucleos(ultimo_valido, maximo)
    return clamp_nucleos(valor, maximo)


def formatar_nucleos(valor):
    """1.5 -> '1,5'; 3.0 -> '3' (como o usuario digita)."""
    texto = f"{float(valor):.2f}".rstrip("0").rstrip(".")
    return texto.replace(".", ",")


def clamp_percent(valor, ultimo_valido=None):
    """Porcentagem do teto personalizado dentro da faixa livre:
    0,1% a 100%. Valor invalido volta ao ultimo valido (ou ao
    minimo, sem ultimo)."""
    try:
        valor = float(valor)
    except (TypeError, ValueError):
        valor = float("nan")
    if valor != valor or valor in (float("inf"), float("-inf")):
        if ultimo_valido is None:
            return CPU_MIN_PERCENT
        return clamp_percent(ultimo_valido)
    return max(CPU_MIN_PERCENT, min(CPU_MAX_PERCENT, valor))


def parse_percent(texto, ultimo_valido=12.5):
    """Le a porcentagem digitada (virgula ou ponto: '6,2' e '6.2')
    e corrige para 0,1 a 100. Texto invalido volta ao ultimo
    valido."""
    if isinstance(texto, (int, float)):
        return clamp_percent(texto, ultimo_valido)
    limpo = str(texto or "").strip().replace(",", ".")
    try:
        valor = float(limpo)
    except ValueError:
        return clamp_percent(ultimo_valido)
    return clamp_percent(valor, ultimo_valido)


def formatar_percent(valor):
    """6.2 -> '6,2'; 25.0 -> '25' (como o usuario digita)."""
    return formatar_nucleos(clamp_percent(valor))


def percent_para_nucleos(percent, base):
    """Equivalente em nucleos de uma porcentagem, na base dos
    nucleos fisicos (6,25% em 8 nucleos = 0,5 nucleo)."""
    base = max(1, int(base or 1))
    return clamp_percent(percent) * base / 100.0


def teto_efetivo_percent(percent_escolhido):
    """Percentual que vai de verdade para o CpuRate do Job Object:
    o escolhido menos a compensacao declarada (ver CPU_COMPENSACAO),
    respeitando o piso. A lista e a aba continuam mostrando o teto
    que o usuario escolheu; a compensacao so faz a media observada
    colar nele."""
    escolhido = clamp_percent(percent_escolhido)
    efetivo = escolhido * (1.0 - CPU_COMPENSACAO)
    piso = min(escolhido, CPU_TETO_EFETIVO_PISO)
    return max(piso, efetivo)


def clamp_gatilho_segundos(valor, padrao=3):
    """Tempo do gatilho em segundos: inteiro de 0 a 30. Zero vale
    (limita na primeira amostra acima do teto); invalido volta ao
    padrao."""
    try:
        segundos = int(float(valor))
    except (TypeError, ValueError, OverflowError):
        segundos = padrao
    return max(0, min(CPU_TRIGGER_MAX_SECONDS, segundos))


def nucleos_do_config(config, maximo):
    """(opcao, nucleos efetivos, valor personalizado) a partir das
    configuracoes salvas, corrigidos para os nucleos desta maquina.
    Config antiga sem opcao: preset se casar, senao Personalizado."""
    config = config or {}
    salvo = config.get("limitador_cpu_nucleos", 1.0)
    personalizado = clamp_nucleos(
        config.get("limitador_cpu_personalizado", salvo), maximo)
    opcao = config.get("limitador_cpu_opcao")
    if opcao == CPU_CUSTOM_LABEL:
        return opcao, personalizado, personalizado
    if opcao in CPU_CORE_OPTIONS:
        return opcao, clamp_nucleos(CPU_CORE_OPTIONS[opcao], maximo), \
            personalizado
    for label, valor in CPU_CORE_OPTIONS.items():
        try:
            if float(salvo) == valor:
                return label, clamp_nucleos(valor, maximo), personalizado
        except (TypeError, ValueError):
            break
    return CPU_CUSTOM_LABEL, personalizado, personalizado


def teto_do_config(config, base):
    """(opcao, teto escolhido em %, personalizado em %) a partir das
    configuracoes salvas.

    Config nova guarda o personalizado em porcentagem
    (limitador_cpu_personalizado_percent). Config antiga guardava em
    nucleos (limitador_cpu_personalizado): migra convertendo na base
    dos nucleos fisicos desta maquina, sem quebrar nem mudar o teto
    que o usuario tinha (0,5 nucleo em 8 vira 6,25%)."""
    config = config or {}
    base = max(1, int(base or 1))
    _opcao_antiga, _nucleos, personalizado_nucleos = nucleos_do_config(
        config, base)
    # Equivalente em nucleos gravado pela config nova pode ser menor
    # que meio nucleo (6,2% = 0,496): migrar pelo valor cru, sem o
    # piso antigo de meio nucleo, para nao mudar o teto do usuario.
    try:
        cru = float(config.get(
            "limitador_cpu_personalizado", personalizado_nucleos))
    except (TypeError, ValueError):
        cru = personalizado_nucleos
    if cru != cru or cru in (float("inf"), float("-inf")) or cru <= 0:
        cru = personalizado_nucleos
    migrado = clamp_percent(cru * 100.0 / base)
    bruto = config.get("limitador_cpu_personalizado_percent")
    if bruto is None:
        personalizado = migrado
    else:
        personalizado = parse_percent(bruto, migrado)
    opcao = config.get("limitador_cpu_opcao")
    if opcao == CPU_CUSTOM_LABEL:
        return opcao, personalizado, personalizado
    if opcao in CPU_CORE_OPTIONS:
        return opcao, cpu_cap_percent(
            base, clamp_nucleos(CPU_CORE_OPTIONS[opcao], base)), \
            personalizado
    # Sem opcao salva: decide pelo valor antigo em nucleos, como
    # nucleos_do_config ja fazia (preset se casar, senao personalizado).
    opcao_antiga, nucleos_antigos, _p = nucleos_do_config(config, base)
    if opcao_antiga == CPU_CUSTOM_LABEL:
        return opcao_antiga, personalizado, personalizado
    return opcao_antiga, cpu_cap_percent(base, nucleos_antigos), \
        personalizado


def cpu_cap_percent(cores, nucleos):
    """Teto em % do total da maquina, na base dos nucleos FISICOS:
    1 nucleo fisico em 8 = 12,5%. E esse percentual que vai para o
    CpuRate do Job Object, e o mesmo que o texto da aba mostra."""
    cores = max(1, int(cores or 1))
    return max(0.01, min(100.0, float(nucleos) * 100.0 / cores))


def contar_nucleos_fisicos_ex(buffer):
    """Conta entradas RelationProcessorCore (0) no buffer de
    GetLogicalProcessorInformationEx: cada entrada comeca com
    Relationship (DWORD) e Size (DWORD), tamanho variavel."""
    import struct
    count = 0
    offset = 0
    while offset + 8 <= len(buffer):
        relationship, size = struct.unpack_from("<II", buffer, offset)
        if size < 8 or offset + size > len(buffer):
            break
        if relationship == 0:
            count += 1
        offset += size
    return count


_nucleos_fisicos_cache = "nao-detectado-ainda"


def nucleos_fisicos():
    """Nucleos fisicos de verdade, via GetLogicalProcessorInformationEx
    (RelationProcessorCore). None quando nao da para detectar: ai o
    texto e o teto usam as threads logicas e dizem isso."""
    global _nucleos_fisicos_cache
    if _nucleos_fisicos_cache != "nao-detectado-ainda":
        return _nucleos_fisicos_cache
    result = None
    if kernel32 is not None:
        try:
            length = wt.DWORD(0)
            kernel32.GetLogicalProcessorInformationEx(
                0, None, ctypes.byref(length))
            if length.value:
                buffer = ctypes.create_string_buffer(length.value)
                if kernel32.GetLogicalProcessorInformationEx(
                        0, buffer, ctypes.byref(length)):
                    count = contar_nucleos_fisicos_ex(
                        buffer.raw[:length.value])
                    logicos = os.cpu_count() or 0
                    if 1 <= count <= max(logicos, count):
                        result = count
        except Exception:
            result = None
    _nucleos_fisicos_cache = result
    return result


def base_teto_cpu():
    """(base do teto, nucleos fisicos ou None, threads logicas).
    Base = nucleos fisicos quando detectados, senao as threads."""
    logicos = os.cpu_count() or 1
    fisicos = nucleos_fisicos()
    return (fisicos or logicos), fisicos, logicos


def texto_teto_cpu(nucleos, fisicos, logicos):
    """Texto da aba, consistente com o limite aplicado. Nucleo e
    uma parte do processador; o usuario nao precisa saber o que e
    thread para entender quanto do computador o limite usa."""
    base = fisicos or logicos or 1
    percent = cpu_cap_percent(base, nucleos)
    percent_txt = f"{percent:.1f}".replace(".", ",")
    if fisicos:
        return (f"Isso é cerca de {percent_txt}% de todo o "
                f"processador. Esta máquina tem {fisicos} núcleos "
                "(partes do processador).")
    return (f"Isso é cerca de {percent_txt}% de todo o "
            "processador. Não deu para contar os núcleos desta "
            "máquina, então a conta usa a capacidade detectada.")


def texto_teto_percent(percent, fisicos, logicos):
    """Texto da aba para qualquer limite (pronto ou porcentagem
    personalizada): quanto do computador ele usa e o equivalente
    em nucleos. O ajuste enviado ao Windows vai em texto proprio
    (texto_compensacao_teto), para nao esconder nada."""
    base = fisicos or logicos or 1
    percent = clamp_percent(percent)
    percent_txt = f"{percent:.1f}".replace(".", ",")
    nucleos_txt = formatar_nucleos(percent_para_nucleos(percent, base))
    if fisicos:
        return (f"Isso é cerca de {percent_txt}% de todo o "
                f"processador, mais ou menos {nucleos_txt} "
                f"núcleo(s). Esta máquina tem {fisicos} núcleos "
                "(partes do processador).")
    return (f"Isso é cerca de {percent_txt}% de todo o "
            "processador. Não deu para contar os núcleos desta "
            "máquina, então a conta usa a capacidade detectada.")


def texto_compensacao_teto(percent):
    """Aviso honesto embaixo do limite: ajuste declarado e, se o
    limite for muito baixo, o risco de parecer travado. Nunca
    promete que nenhuma medicao curta passa do limite."""
    percent = clamp_percent(percent)
    efetivo = teto_efetivo_percent(percent)
    if efetivo < percent:
        texto = ("Para a média ficar no limite escolhido, o "
                 "Windows recebe um valor um pouco menor "
                 f"({formatar_percent(efetivo)}%). Em medições bem "
                 "curtas o uso pode passar um pouco do limite, "
                 "mas a média fica nele.")
    else:
        texto = ("Limite tão baixo que vai sem ajuste. Em "
                 "medições bem curtas o uso pode passar um pouco "
                 "do limite, mas a média fica nele.")
    if percent < CPU_PERCENT_AVISO:
        texto += (" Abaixo de 1% o aplicativo limitado pode parecer "
                  "travado.")
    return texto


def cpu_rate_value(percent):
    """CpuRate do Job Object: percentual x 100 (10000 = 100%)."""
    return max(1, min(10000, int(round(float(percent) * 100))))


def _path_in_windows(path):
    normalized = (path or "").replace("/", "\\").lower()
    return bool(re.match(r"^[a-z]:\\windows(\\|$)", normalized))


def motivo_nao_limitar(proc, allowed, by_pid=None):
    """None se pode limitar; senao o motivo, em portugues simples.

    O motivo vai para a aba: processo acima do teto que nao e
    limitado precisa dizer por que, nunca sumir da lista em silencio
    (foi assim que o BF4 a 26,9% apareceu como "nada limitado")."""
    lower = proc["lower"]
    if proc["pid"] in (os.getpid(), os.getppid()):
        return "é o próprio Modo Foco"
    if lower == WEBVIEW_EXE:
        # WebView2 so limita dentro do job do dono, nunca solto:
        # limitar o motor de um dono permitido quebraria o painel dele.
        return "parte da tela de outro aplicativo; só limita junto com ele"
    if lower in PROTECTED:
        return "protegido; nunca é tocado"
    if lower in allowed:
        return "está no perfil, pode rodar"
    if proc.get("session") is None:
        return "não deu para confirmar se é parte do Windows; na dúvida, não limita"
    if proc.get("session") == 0:
        return "parte interna do Windows; nunca é tocado"
    if proc.get("is_system") is True:
        return "parte interna do Windows; nunca é tocado"
    if proc.get("is_system") is not False:
        return "não deu para confirmar de quem ele é; na dúvida, não limita"
    if not proc.get("path"):
        return "não deu para confirmar onde ele está; na dúvida, não limita"
    if _path_in_windows(proc["path"]):
        return "parte do Windows; nunca é tocado"
    parent = (by_pid or {}).get(proc.get("parent", 0))
    if parent is not None and parent["lower"] == "services.exe":
        return "ajudante de um serviço do Windows; nunca é tocado"
    if proc.get("parent_lower") == "services.exe":
        return "ajudante de um serviço do Windows; nunca é tocado"
    # Filho de quem esta no perfil tambem esta no perfil.
    seen = set()
    atual = proc
    while by_pid:
        pai = by_pid.get(atual.get("parent", 0))
        if pai is None or pai["pid"] in seen:
            break
        if pai["lower"] in allowed:
            return "ajudante de aplicativo do perfil, pode rodar"
        seen.add(pai["pid"])
        atual = pai
    return None


def pode_limitar(proc, allowed, by_pid=None):
    """Decisao pura: este processo pode entrar no limitador?"""
    return motivo_nao_limitar(proc, allowed, by_pid) is None


def nome_base_cpu(nome):
    """Nome sem o sufixo da copia: 'node.exe (cópia 123)' ->
    'node.exe'. O historico e a lista distinguem copias abertas
    pelo numero; quem abre de novo toda hora continua sendo
    reconhecido pelo nome base. O sufixo antigo com pid tambem e
    aceito, para historico ja montado nao quebrar."""
    return re.sub(r" \((?:cópia|pid) \d+\)$", "", str(nome or ""))


def nome_exibicao_cpu(proc):
    """Nome na lista do limitador. Conhecido vai pelo nome, porque
    o limite dele soma o aplicativo inteiro. Desconhecido leva o
    numero da copia aberta, porque dez copias com o mesmo nome
    tem limite proprio e a lista precisa distinguir uma da outra
    sem jargao: "copia 123", nao "pid 123"."""
    if proc["lower"] in CLOSEABLE:
        return proc["name"]
    return f"{proc['name']} (cópia {proc['pid']})"


def _representante_cpu(proc, by_pid, filhos_por_pai, allowed):
    """Chave da familia deste processo, ou None se nao pode limitar.

    Conhecido: familia pelo nome. Filho de conhecido (ajudante,
    WebView2 nao entra aqui) soma na familia do ancestral conhecido
    mais alto da cadeia: BF4 filho da Steam soma na Steam, como
    sempre foi.

    Desconhecido: familia pela arvore dele, NUNCA pelo nome e nunca
    pelo lancador comum. So sobe para o pai quando o pai tem o
    mesmo nome (filho do mesmo aplicativo) ou quando ele e o unico
    filho do pai (cadeia coisa.exe -> ajudante.exe). Dez node.exe
    lancados pelo mesmo pai sao dez familias com teto proprio:
    subir ate o pai comum juntava as dez num teto so e estrangulava
    todas (log real de 2026-12-28: depois somado 6,72% contra
    62% esperados). Na duvida entre juntar e separar, separa: teto
    a mais por instancia nao prejudica ninguem; teto dividido entre
    instancias estrangula todas."""
    if not pode_limitar(proc, allowed, by_pid):
        return None
    # Ancestral conhecido mais alto da cadeia limitavel.
    conhecido = proc if proc["lower"] in CLOSEABLE else None
    atual = proc
    vistos = {proc["pid"]}
    while True:
        pai = by_pid.get(atual.get("parent", 0))
        if (pai is None or pai["pid"] in vistos
                or not pode_limitar(pai, allowed, by_pid)):
            break
        vistos.add(pai["pid"])
        if pai["lower"] in CLOSEABLE:
            conhecido = pai
        atual = pai
    if conhecido is not None:
        return conhecido["lower"]
    # Desconhecido sem ancestral conhecido: sobe so na cadeia do
    # mesmo nome ou de filho unico, ate a raiz da arvore dele.
    raiz = proc
    vistos = {proc["pid"]}
    while True:
        pai = by_pid.get(raiz.get("parent", 0))
        if (pai is None or pai["pid"] in vistos
                or pai["lower"] in CLOSEABLE
                or not pode_limitar(pai, allowed, by_pid)):
            break
        unico_filho = len(filhos_por_pai.get(pai["pid"], ())) == 1
        if pai["lower"] != raiz["lower"] and not unico_filho:
            break
        vistos.add(pai["pid"])
        raiz = pai
    return f"pid:{raiz['pid']}"


def cpu_family(proc, processes, allowed):
    """Familia do processo para somar no job: (chave, nome, pids).

    Cada processo limitavel pertence a exatamente uma familia, entao
    nenhum pid entra em dois jobs nem e contado duas vezes. Nome de
    exibicao de desconhecido leva o pid da raiz, para a lista e o
    historico distinguirem instancias com o mesmo nome.
    Devolve None quando nao pode limitar.
    """
    by_pid = {p["pid"]: p for p in processes}
    filhos_por_pai = {}
    for outro in processes:
        filhos_por_pai.setdefault(outro.get("parent", 0),
                                  []).append(outro["pid"])
    chave = _representante_cpu(proc, by_pid, filhos_por_pai, allowed)
    if chave is None:
        return None
    pids = []
    raiz = None
    for outro in processes:
        if _representante_cpu(outro, by_pid, filhos_por_pai,
                              allowed) != chave:
            continue
        pids.append(outro["pid"])
        if chave == f"pid:{outro['pid']}":
            raiz = outro
    if chave in CLOSEABLE:
        nome = next((p["name"] for p in processes
                     if p["lower"] == chave), chave)
        # WebView2 do dono soma na familia dele, como sempre foi;
        # solto ele nunca e limitado (motivo_nao_limitar barra).
        for group in webview_groups(processes):
            if group.get("owner") == chave and not group.get("orphan"):
                pids.extend(group["pids"])
        return chave, nome, sorted(set(pids))
    if raiz is None:
        raiz = by_pid.get(int(chave.split(":", 1)[1]), proc)
    return chave, nome_exibicao_cpu(raiz), sorted(set(pids))

class GatilhoCpu:
    """Estilo Process Lasso: so limita quem passar do teto pelo tempo
    do gatilho, sem parar. Gatilho zero limita na primeira amostra
    acima do teto. Limitado, so sai quando o uso cair bem abaixo do
    teto pelo tempo de saida (uso colado no teto e o limite
    segurando, nao calmaria). Com gatilho zero a saida nao e zero:
    exige CPU_SAIDA_GATILHO_ZERO_SEG de calmaria, para nao ficar
    entra-sai a cada oscilacao."""

    def __init__(self, limite_percent, segundos=3):
        self.limite = float(limite_percent)
        self.segundos = clamp_gatilho_segundos(segundos)
        self.segundos_saida = self.segundos or \
            CPU_SAIDA_GATILHO_ZERO_SEG
        self._acima_desde = {}
        self._abaixo_desde = {}
        self.limitados = set()

    def update(self, key, uso_percent, agora):
        if key in self.limitados:
            if uso_percent >= self.limite * 0.9:
                self._abaixo_desde.pop(key, None)
                return True
            desde = self._abaixo_desde.setdefault(key, agora)
            if agora - desde >= self.segundos_saida:
                self.limitados.discard(key)
                self._abaixo_desde.pop(key, None)
                self._acima_desde.pop(key, None)
                return False
            return True
        if uso_percent <= self.limite:
            self._acima_desde.pop(key, None)
            return False
        desde = self._acima_desde.setdefault(key, agora)
        if agora - desde >= self.segundos:
            self.limitados.add(key)
            self._acima_desde.pop(key, None)
            return True
        return False

    def forget(self, key):
        self.limitados.discard(key)
        self._acima_desde.pop(key, None)
        self._abaixo_desde.pop(key, None)


class RastreadorRenasce:
    """Processo limitado que morre e volta com o mesmo nome varias
    vezes em pouco tempo: desiste dele na sessao, sem brigar."""

    def __init__(self, limite=3, janela_segundos=60):
        self.limite = limite
        self.janela = janela_segundos
        self._voltas = {}
        self.desistidos = set()

    def registrar_volta(self, nome, agora):
        nome = str(nome).lower()
        if nome in self.desistidos:
            return True
        voltas = [t for t in self._voltas.get(nome, [])
                  if agora - t <= self.janela]
        voltas.append(agora)
        self._voltas[nome] = voltas
        if len(voltas) >= self.limite:
            self.desistidos.add(nome)
            return True
        return False


class HistoricoLimitadosCpu:
    """Quem ja foi limitado NESTA ativacao do foco.

    A lista ao vivo some quando o processo acalma; o historico nao:
    enquanto o foco estiver ativo, quem entrou no teto continua
    visivel, com estado atual, uso de agora (quando ainda roda),
    pico observado e hora em que foi limitado pela primeira vez.
    Desativar o foco limpa; reativar comeca vazio. Reabrir o app
    com foco religado pelo estado salvo recomeca vazio, porque o
    historico e da ativacao em memoria, nao um arquivo."""

    def __init__(self):
        self._itens = {}

    def limpar(self):
        self._itens.clear()

    def registrar_limitado(self, name, pids, uso, teto, agora):
        chave = str(name).lower()
        item = self._itens.get(chave)
        if item is None:
            item = {"name": name, "uso": uso, "teto": teto,
                    "processos": len(pids), "pico": uso,
                    "desde": agora, "limitado_agora": True,
                    "rodando": True}
            self._itens[chave] = item
        else:
            item.update(name=name, uso=uso, teto=teto,
                        processos=len(pids),
                        pico=max(item.get("pico", uso), uso),
                        limitado_agora=True, rodando=True)
        return dict(item)

    def atualizar(self, usos_atuais, limitados=()):
        """Atualiza estado/uso de quem ja entrou no historico.

        usos_atuais: nome minusculo -> (nome, pids, uso) de quem
        esta rodando neste ciclo (familias e excluidos). Ausente
        daqui = fechado. limitados: nomes com teto aplicado agora."""
        limitados = {str(n).lower() for n in limitados}
        for chave, item in self._itens.items():
            atual = (usos_atuais or {}).get(chave)
            if atual is None:
                item["uso"] = None
                item["rodando"] = False
            else:
                _nome, pids, uso = atual
                item["uso"] = uso
                item["processos"] = len(pids)
                item["pico"] = max(item.get("pico", uso), uso)
                item["rodando"] = True
            item["limitado_agora"] = chave in limitados

    def marcar_inativos(self):
        """Limitador desligado no meio do foco: ninguem esta sob
        teto agora, mas o historico da ativacao continua visivel.
        Uso atual vira desconhecido, nao um numero velho."""
        for item in self._itens.values():
            item["limitado_agora"] = False
            item["uso"] = None
            item["rodando"] = None

    def snapshot(self):
        return [dict(item) for item in self._itens.values()]

    def __len__(self):
        return len(self._itens)

    def __bool__(self):
        return bool(self._itens)


def status_cpu_ciclo(familias, excluidos, teto, gatilho, agora,
                     desistidos=()):
    """Decisao pura de um ciclo do limitador.

    familias: chave -> (nome, pids, uso). excluidos: chave ->
    (nome, pids, uso, motivo). Devolve (status, chaves_para_limitar):
    status e o que a aba mostra, incluindo quem esta acima do teto
    e NAO foi limitado, com o motivo. Lista vazia so quando ninguem
    esta acima do teto de verdade."""
    status = {}
    para_limitar = []
    # Desistidos sao por nome base: instancia nova de nome que
    # renasce sem parar tambem fica de fora, mesmo com pid novo.
    desistidos = {nome_base_cpu(n).lower() for n in desistidos}
    for key, (name, pids, uso) in familias.items():
        if nome_base_cpu(name).lower() in desistidos:
            gatilho.forget(key)
            if uso > teto:
                status[key] = {
                    "name": name, "uso": uso, "teto": teto,
                    "processos": len(pids),
                    "motivo": "abre de novo toda hora; o limitador "
                              "desistiu desta vez"}
            continue
        if gatilho.update(key, uso, agora):
            para_limitar.append(key)
            status[key] = {"name": name, "uso": uso, "teto": teto,
                           "processos": len(pids), "motivo": ""}
        elif uso > teto:
            status[key] = {
                "name": name, "uso": uso, "teto": teto,
                "processos": len(pids),
                "motivo": "acima do limite, esperando o tempo "
                          "escolhido para limitar"}
    for key, (name, pids, uso, motivo) in excluidos.items():
        if uso > teto:
            status[key] = {"name": name, "uso": uso, "teto": teto,
                           "processos": len(pids), "motivo": motivo}
    return status, para_limitar


def _linha_historico_cpu(info, desistido=False):
    desde = time.strftime("%H:%M:%S",
                          time.localtime(info.get("desde", 0)))
    pico = info.get("pico", info.get("uso") or 0)
    if info.get("limitado_agora"):
        uso = info.get("uso") or 0
        linha = (f"{info['name']}  -  limitado agora  -  usando "
                 f"{uso:.1f}%  -  limite {info.get('teto', 0):.1f}%  "
                 f"({info.get('processos', 0)} parte(s) do aplicativo)")
    elif info.get("rodando") is True:
        uso = info.get("uso") or 0
        linha = (f"{info['name']}  -  já limitado nesta ativação  -  "
                 f"usando {uso:.1f}% agora")
    elif info.get("rodando") is False:
        linha = (f"{info['name']}  -  já limitado nesta ativação; "
                 "fechado")
    else:
        linha = f"{info['name']}  -  já limitado nesta ativação"
    linha += f"  -  pico {pico:.1f}%  -  desde {desde}"
    if desistido:
        linha += ("  -  abre de novo toda hora; o limitador "
                  "desistiu desta vez")
    return linha


def linhas_status_cpu(status, desistidos=(), foco_ativo=True,
                      limitador_ligado=True, idade_heartbeat=None,
                      erro="", historico=()):
    """Texto da lista do limitador. Nunca mente: foco desligado,
    limitador desligado, worker morto ou erro interno aparecem
    escritos, em vez de um "nada limitado" vazio.

    Quem ja foi limitado nesta ativacao continua na lista mesmo
    depois de acalmar ou fechar (historico), sem duplicar quem o
    status atual ja mostra acima do teto/limitado agora."""
    if not foco_ativo:
        return ["Foco desativado: o limitador só vigia durante o foco."]
    historico = list(historico or ())
    nomes_historico = {str(i.get("name", "")).lower()
                       for i in historico}
    bases_historico = {nome_base_cpu(n).lower()
                       for n in nomes_historico}
    desistidos = [str(n) for n in (desistidos or ())]
    nomes_desistidos = {nome_base_cpu(n).lower()
                        for n in desistidos}
    lines = []
    if erro:
        lines.append(f"O limitador encontrou um erro: {erro}")
    if idade_heartbeat is not None and idade_heartbeat > 5:
        lines.append(
            "O limitador parou de vigiar "
            f"(há {idade_heartbeat:.0f} segundos sem conferir). "
            "Desative e ative o foco; se voltar, é defeito.")
    if not limitador_ligado:
        lines.append("Limitador desligado na opção acima.")
        # Historico da ativacao continua visivel com o foco ligado,
        # mesmo se o limitador for desligado no meio dele.
        for info in historico:
            lines.append(_linha_historico_cpu(
                info, nome_base_cpu(info.get("name", "")).lower()
                in nomes_desistidos))
        return lines
    nomes_status = set()
    for info in sorted((status or {}).values(),
                       key=lambda i: -i.get("uso", 0)):
        nomes_status.add(str(info.get("name", "")).lower())
        linha = (f"{info['name']}  -  usando {info['uso']:.1f}%  -  "
                 f"limite {info['teto']:.1f}%  ({info['processos']} "
                 f"parte(s) do aplicativo)")
        if info.get("motivo"):
            linha += f"  -  {info['motivo']}"
        else:
            linha += "  -  limitado"
        lines.append(linha)
    bases_status = {nome_base_cpu(n).lower()
                    for n in nomes_status}
    for nome in desistidos:
        if nome_base_cpu(nome).lower() not in bases_status \
                and nome_base_cpu(nome).lower() \
                not in bases_historico:
            lines.append(f"{nome}  -  abre de novo toda hora; "
                         "o limitador desistiu desta vez")
    for info in historico:
        nome = str(info.get("name", "")).lower()
        if nome in nomes_status:
            continue
        lines.append(_linha_historico_cpu(
            info, nome_base_cpu(nome).lower()
            in nomes_desistidos))
    if not lines:
        lines = ["Nada limitado nesta ativação, e ninguém acima "
                 "do limite."]
    if len(lines) > 50:
        lines = lines[:50] + [f"... e mais {len(lines) - 50} "
                              "nesta ativação (lista cortada)"]
    return lines

def estado_para_retomar(state):
    """Perfil salvo no estado.json para religar guarda e limitador
    ao reabrir o aplicativo com o foco ativo. None quando o estado
    nao traz o perfil: sem saber quem pode rodar, nao se fecha nem
    se limita ninguem por chute."""
    if not isinstance(state, dict):
        return None
    allowed = state.get("allowed")
    if not isinstance(allowed, list):
        return None
    return {str(name).lower() for name in allowed}


# ------------------------------------------------------------------
# Valvula de escape, vinculo de processo, afinidade, disco e
# assistente inicial. Logica pura primeiro (testavel sem janela):
# quem decide e numero fechado com o usuario, nao palpite.
# ------------------------------------------------------------------
VALVULA_ERROS_LIMITE = 5
VALVULA_JANELA_SEG = 120
VALVULA_RENASCIMENTOS_LIMITE = 5
VALVULA_CPU_PROPRIA_PERCENT = 10.0
VALVULA_CPU_PROPRIA_PERCENT_MIN = 1.0
VALVULA_CPU_PROPRIA_PERCENT_MAX = 50.0
# Janela de verificacao do peso proprio, desenho do Josue:
# ligou o foco, espera 1 minuto, verifica por 30 segundos a
# cada segundo; 10 verificacoes acima do limite nessa janela
# desligam o foco na hora, com aviso. Terminou a janela sem
# bater, espera 1 minuto de novo e refaz.
VALVULA_CPU_ESPERA_SEG = 60
VALVULA_CPU_JANELA_SEG = 30
VALVULA_CPU_ACIMA_LIMITE = 10


def clamp_valvula_cpu_percent(valor, padrao=VALVULA_CPU_PROPRIA_PERCENT):
    """Limite do peso proprio entre 1% e 50%: abaixo de 1% o uso
    normal da janela dispararia a toa; acima de 50% a protecao
    nao protegeria nada. Valor que nao da para ler volta ao
    padrao de 10%."""
    try:
        valor = float(str(valor).replace(",", "."))
    except (TypeError, ValueError):
        valor = padrao
    return max(VALVULA_CPU_PROPRIA_PERCENT_MIN,
               min(VALVULA_CPU_PROPRIA_PERCENT_MAX, valor))


def valvula_cpu_percent(config):
    """Limite escolhido nas configuracoes, padrao 10%."""
    return clamp_valvula_cpu_percent(
        (config or {}).get("valvula_cpu_propria_percent"))
# Desenho novo do Josue: a valvula ignora o que ia dar errado e
# avisa depois, sem estragar a experiencia. So na decima vez do
# mesmo problema ela desliga a parte com problema, porque
# continuar ignorando viraria esconder defeito.
VALVULA_IGNORADOS_LIMITE = 10


def valvula_ligada(config):
    """Ligada por padrao: seguranca nasce ligada."""
    return bool((config or {}).get("valvula_escape_ligada", True))


def pode_fechar_pela_valvula(nome):
    """Conferencia ANTES de fechar: so lista conhecida (ou o grupo
    de paginas dentro de aplicativo, que ja nasce por dono).
    Jogo desconhecido nunca fecha; isto e trava contra defeito
    nosso, nao comportamento normal."""
    lower = str(nome or "").lower()
    if lower.startswith("webview2:"):
        return True
    return lower in CLOSEABLE and lower not in PROTECTED


class ValvulaEscape:
    """Ignora e avisa depois, com os numeros fechados pelo Josue.

    Problema detectado nao desliga nada de imediato: a valvula
    ignora o que ia dar errado (nao fecha fora da lista, nao
    desliga foco nem limitador), registra e deixa o aviso
    esperando na telinha de registro e nos pendentes, para o
    usuario ver depois: tentou tal coisa, nao conseguiu, foi
    ignorado. So quando o MESMO problema se repete
    VALVULA_IGNORADOS_LIMITE vezes ela desliga a parte com
    problema e avisa, porque ignorar para sempre esconderia o
    defeito. Abaixo disso, ignora e registra. Nenhum evento
    rouba a tela no meio da partida: grave nao existe mais como
    pop-up na hora; o aviso espera desativar o foco ou reabrir.

    Gatilhos (o que conta como um problema): erro interno 5x em
    120s impedindo o trabalho, renascimento 5x em 120s, recusa
    de teto em mais da metade num ciclo, tentativa de fechar
    fora da lista. Excecao: o peso do proprio Modo Foco nao
    espera 10 problemas ignorados. Ele e verificado em janela
    (espera 1 minuto, verifica 30 segundos a cada segundo) e
    10 verificacoes acima do limite na janela desligam o foco
    na hora, com aviso, porque peso atrapalha na hora.
    Evento: {tipo, acao, grave, ignorado, vezes, motivo}; acao
    "ignorar" abaixo do limite, senao "limitador", "foco",
    "tudo" ou "desistir". Desligada, nenhuma protecao age."""

    def __init__(self, ligada=True,
                 limite_cpu_percent=VALVULA_CPU_PROPRIA_PERCENT):
        self.ligada = bool(ligada)
        self.limite_cpu_percent = clamp_valvula_cpu_percent(
            limite_cpu_percent)
        self._erros = {}
        self._renascimentos = {}
        self._cpu_ciclo_inicio = None
        self._cpu_amostras = 0
        self._cpu_acima = 0
        self._cpu_ultima_amostra = None
        self._ignorados = {}
        self._recusas_episodio = False

    def _contar(self, mapa, chave, agora, limite):
        tempos = [t for t in mapa.get(chave, [])
                  if agora - t <= VALVULA_JANELA_SEG]
        tempos.append(agora)
        mapa[chave] = tempos
        return len(tempos) >= limite

    def _evento(self, chave_problema, tipo, acao_final, descricao,
                desligou):
        """Conta o problema: abaixo de 10 ignora e registra; na
        decima desliga a parte com problema e zera a conta, para
        quem religar comecar limpo."""
        vezes = self._ignorados.get(chave_problema, 0) + 1
        if vezes < VALVULA_IGNORADOS_LIMITE:
            self._ignorados[chave_problema] = vezes
            return {"tipo": tipo, "acao": "ignorar",
                    "grave": False, "ignorado": True,
                    "vezes": vezes,
                    "motivo": (f"{descricao} Ignorei e continuei "
                               f"rodando ({vezes} de "
                               f"{VALVULA_IGNORADOS_LIMITE}); nada "
                               "foi desligado. Se o mesmo problema "
                               f"chegar a {VALVULA_IGNORADOS_LIMITE} "
                               "vezes, desligo a parte com "
                               "problema e aviso.")}
        self._ignorados.pop(chave_problema, None)
        return {"tipo": tipo, "acao": acao_final,
                "grave": False, "ignorado": False,
                "vezes": vezes,
                "motivo": (f"{descricao} O mesmo problema chegou "
                           f"a {VALVULA_IGNORADOS_LIMITE} vezes, "
                           f"então {desligou} Continuar ignorando "
                           "esconderia o defeito.")}

    def registrar_erro(self, chave, agora, impede_vigilancia=False,
                       parte="limitador"):
        if not self.ligada or not impede_vigilancia:
            return None
        if not self._contar(self._erros, str(chave), agora,
                            VALVULA_ERROS_LIMITE):
            return None
        self._erros[str(chave)] = []
        acoes = {"vigilancia": ("foco",
                                "desliguei o foco inteiro."),
                 "fundo": ("fundo",
                           "desliguei mandar o fundo para poucos "
                           "núcleos e baixar a prioridade de "
                           "disco dele.")}
        acao, desligou = acoes.get(
            parte, ("limitador",
                    "desliguei só o limitador de CPU."))
        return self._evento(
            ("erro", parte, str(chave)), "erro_interno",
            acao,
            (f"O mesmo erro interno se repetiu "
             f"{VALVULA_ERROS_LIMITE} vezes em "
             f"{VALVULA_JANELA_SEG} segundos e estava impedindo "
             "o trabalho."),
            desligou)

    def registrar_renascimento(self, nome, agora):
        if not self.ligada:
            return None
        base = nome_base_cpu(str(nome)).lower()
        if not self._contar(self._renascimentos, base, agora,
                            VALVULA_RENASCIMENTOS_LIMITE):
            return None
        self._renascimentos[base] = []
        return self._evento(
            ("renasce", base), "renascendo", "desistir",
            (f"{nome} fechou e voltou "
             f"{VALVULA_RENASCIMENTOS_LIMITE} vezes em "
             f"{VALVULA_JANELA_SEG} segundos."),
            "o limitador desistiu dele desta vez, sem brigar.")

    def registrar_recusas_teto(self, recusas, total):
        if not self.ligada:
            return None
        try:
            recusas, total = int(recusas), int(total)
        except (TypeError, ValueError):
            return None
        if total < 3 or recusas * 2 <= total:
            # Recusa isolada (1 de 1, 2 de 3) e normal e nao
            # conta problema; episodio acabou, proximo conta.
            self._recusas_episodio = False
            return None
        if self._recusas_episodio:
            return None
        self._recusas_episodio = True
        return self._evento(
            "recusas", "windows_recusando", "limitador",
            ("O Windows recusou o limite de CPU em mais da "
             "metade dos aplicativos de uma vez."),
            "desliguei só o limitador; o foco continua.")

    def registrar_cpu_propria(self, uso_percent, agora,
                              limite_percent=None):
        """Janela de verificacao do peso proprio.

        Ciclo de 90 segundos a partir da ativacao do foco:
        60 de espera sem contar nada, 30 de janela com uma
        verificacao por segundo. Na janela, 10 verificacoes
        acima do limite desligam o foco NA HORA, com aviso
        grave, sem passar pela conta de problemas ignorados.
        Janela que termina sem bater recomeca o ciclo: mais
        60 de espera e outra janela. Amostra fora da janela,
        ou mais rapida que 1 por segundo, nao conta."""
        if not self.ligada:
            self._cpu_ciclo_inicio = None
            self._cpu_amostras = 0
            self._cpu_acima = 0
            self._cpu_ultima_amostra = None
            return None
        try:
            uso = float(uso_percent)
            agora = float(agora)
        except (TypeError, ValueError):
            return None
        limite = clamp_valvula_cpu_percent(
            self.limite_cpu_percent if limite_percent is None
            else limite_percent)
        ciclo = VALVULA_CPU_ESPERA_SEG + VALVULA_CPU_JANELA_SEG
        if self._cpu_ciclo_inicio is None:
            self._cpu_ciclo_inicio = agora
            self._cpu_amostras = 0
            self._cpu_acima = 0
            self._cpu_ultima_amostra = None
            return None
        # Ciclo vencido (janela terminou ou o trabalhador
        # dormiu): avanca para o ciclo atual sem contar o
        # passado, e a janela nova comeca limpa.
        while agora - self._cpu_ciclo_inicio >= ciclo:
            self._cpu_ciclo_inicio += ciclo
            self._cpu_amostras = 0
            self._cpu_acima = 0
            self._cpu_ultima_amostra = None
        decorrido = agora - self._cpu_ciclo_inicio
        if decorrido < VALVULA_CPU_ESPERA_SEG:
            return None
        if (self._cpu_ultima_amostra is not None
                and agora - self._cpu_ultima_amostra < 1.0):
            return None
        self._cpu_ultima_amostra = agora
        self._cpu_amostras += 1
        if uso > limite:
            self._cpu_acima += 1
        if self._cpu_acima < VALVULA_CPU_ACIMA_LIMITE:
            return None
        acima = self._cpu_acima
        amostras = self._cpu_amostras
        # Desligou: o proximo foco comeca ciclo novo do zero.
        self._cpu_ciclo_inicio = None
        self._cpu_amostras = 0
        self._cpu_acima = 0
        self._cpu_ultima_amostra = None
        limite_texto = (f"{limite:.0f}" if limite == int(limite)
                        else f"{limite:.1f}".replace(".", ","))
        return {"tipo": "cpu_propria", "acao": "foco",
                "grave": True, "ignorado": False,
                "vezes": acima,
                "motivo": (
                    f"O próprio Modo Foco passou de "
                    f"{limite_texto}% do processador em {acima} "
                    f"de {amostras} verificações na janela de "
                    f"{VALVULA_CPU_JANELA_SEG} segundos. Peso "
                    "atrapalha na hora, então desliguei o foco "
                    "inteiro e avisei, sem esperar repetir. "
                    "Quem deveria liberar o PC não pode virar "
                    "o peso.")}

    def conferir_fechamento(self, nome):
        """None = pode fechar. Evento ignorado = fora da lista:
        nao fecha aquele aplicativo, continua o resto e avisa
        depois. Na decima tentativa do mesmo nome, desliga tudo
        e avisa. Jogo desconhecido nunca e fechado."""
        if pode_fechar_pela_valvula(nome):
            return None
        if not self.ligada:
            return None
        return self._evento(
            ("fechamento", str(nome).lower()),
            "fechamento_fora_da_lista", "tudo",
            (f"Algo tentou fechar {nome}, que não está na lista "
             "de aplicativos conhecidos. Não fechei nada dele. "
             "Isso nunca deveria acontecer; é defeito nosso."),
            "desliguei o foco inteiro.")


# --------------------------------------------------------------
# Gancho do teste real da valvula (teste-valvula-real.pyw)
# --------------------------------------------------------------
# Existe para o Josue ver a valvula desligando foco e limitador
# de verdade, no aplicativo aberto, sem simulacao isolada. So
# acorda se o arquivo de teste estiver na mesma pasta do
# aplicativo: instalacao comum nao tem esse arquivo, entao
# usuario comum nunca alcanca o gancho. Comando e de uso unico
# (apagado antes de executar), com validade curta e acoes de
# uma lista fechada. Removivel: apagar o arquivo de teste
# desliga o gancho na hora; tirar este bloco e o poll no
# __init__ remove o mecanismo inteiro.
TESTE_VALVULA_ARQUIVO = "teste-valvula-real.pyw"
TESTE_UM_CLIQUE_ARQUIVO = "teste-tudo-um-clique.pyw"
# O teste de um clique abre o aplicativo com esta marca no
# ambiente: assistente e demais cartoes de abertura ficam
# adiados naquela abertura, sem gravar versao apresentada e
# sem roubar a apresentacao real depois do teste.
TESTE_UM_CLIQUE_AMBIENTE = "MODO_FOCO_TESTE_UM_CLIQUE"
TESTE_VALVULA_MAGIA = "teste-valvula-real-v1"
TESTE_VALVULA_COMANDO = "teste-valvula-comando.json"
TESTE_VALVULA_RESPOSTA = "teste-valvula-resposta.json"
TESTE_VALVULA_ACOES = ("estado", "erro_limitador",
                       "erro_vigilancia", "fechamento_fora",
                       "cpu_propria", "restaurar_config",
                       "preparar_teste", "religar_teste",
                       "desativar_teste", "restaurar_tudo")
# Perfil temporario do teste de um clique: vive so na memoria,
# nunca vai para perfis.json, e permite todo aplicativo
# conhecido para a ativacao nao fechar nada real do usuario.
TESTE_PERFIL_TEMPORARIO = "Teste um clique (temporário)"
# Chaves que o teste de um clique guarda, troca e restaura.
# Fora desta lista, o gancho nao aceita nada.
TESTE_CONFIG_BOOL = (
    "limitador_cpu_ligado", "afinidade_ligada",
    "prioridade_disco_ligada", "valvula_escape_ligada",
    "reabrir_fechadas", "restaurar_ao_fechar_jogo",
    "ativar_ao_abrir_jogo")
TESTE_CONFIG_NUM = (
    "limitador_cpu_percent",
    "limitador_cpu_personalizado_percent",
    "limitador_cpu_nucleos", "limitador_cpu_personalizado",
    "limitador_cpu_gatilho_seg", "afinidade_nucleos_fundo",
    "valvula_cpu_propria_percent")
TESTE_CONFIG_TEXTO = ("limitador_cpu_opcao",
                      "perfil_foco_selecionado")
TESTE_VALVULA_VALIDADE_SEG = 60


def gancho_teste_valvula_ativo(app_dir):
    """True so com arquivo de teste ao lado do aplicativo."""
    return any(os.path.exists(os.path.join(app_dir or "", nome))
               for nome in (TESTE_VALVULA_ARQUIVO,
                            TESTE_UM_CLIQUE_ARQUIVO))


def teste_um_clique_adiar_abertura(ambiente=None, app_dir=None):
    """True quando o teste de um clique abriu esta copia.

    A marca so vale com o arquivo do teste ao lado do
    aplicativo: instalacao comum nao tem o arquivo, entao a
    variavel sozinha nao adia assistente de ninguem."""
    ambiente = os.environ if ambiente is None else ambiente
    app_dir = APP_DIR if app_dir is None else app_dir
    return ambiente.get(TESTE_UM_CLIQUE_AMBIENTE) == "1" and \
        os.path.exists(os.path.join(
            app_dir or "", TESTE_UM_CLIQUE_ARQUIVO))


def config_teste_um_clique_valida(dados):
    """Snapshot do teste de um clique limpo ou None: so as
    chaves da lista fechada, com tipo e tamanho limitados.
    Valor None significa "a chave nao existia antes" e a
    restauracao apaga a chave, devolvendo o arquivo ao
    estado exato de antes."""
    if not isinstance(dados, dict):
        return None
    config = dados.get("config_antes")
    if not isinstance(config, dict):
        return None
    limpo = {}
    for chave in TESTE_CONFIG_BOOL:
        valor = config.get(chave)
        if valor is not None and not isinstance(valor, bool):
            return None
        limpo[chave] = valor
    for chave in TESTE_CONFIG_NUM:
        valor = config.get(chave)
        if valor is not None and (
                isinstance(valor, bool)
                or not isinstance(valor, (int, float))
                or not -1000 <= float(valor) <= 1000):
            return None
        limpo[chave] = valor
    for chave in TESTE_CONFIG_TEXTO:
        valor = config.get(chave)
        if valor is not None and (
                not isinstance(valor, str) or len(valor) > 200):
            return None
        limpo[chave] = valor
    registro = dados.get("registro_antes")
    pendentes = dados.get("pendentes_antes")
    if not isinstance(registro, list) or len(registro) > 50:
        return None
    if not isinstance(pendentes, list) or len(pendentes) > 10:
        return None
    registro_limpo = []
    for item in registro:
        if not isinstance(item, dict):
            return None
        registro_limpo.append({
            "quando": item.get("quando", 0),
            "tipo": str(item.get("tipo", ""))[:60],
            "motivo": str(item.get("motivo", ""))[:500],
            "grave": bool(item.get("grave")),
            "ignorado": bool(item.get("ignorado")),
            "vezes": item.get("vezes", 0)
            if isinstance(item.get("vezes", 0), int) else 0})
    if not all(isinstance(x, str) and len(x) <= 500
               for x in pendentes):
        return None
    perfil = dados.get("perfil_antes")
    if perfil is not None and (
            not isinstance(perfil, str) or len(perfil) > 200):
        return None
    return {"config": limpo, "registro": registro_limpo,
            "pendentes": list(pendentes), "perfil": perfil}


def validar_comando_teste_valvula(dados, agora):
    """Acao valida ou None. Lista fechada, magia certa, nonce
    presente e comando fresco: comando velho ou inventado nao
    executa nada."""
    if not isinstance(dados, dict):
        return None
    if dados.get("magia") != TESTE_VALVULA_MAGIA:
        return None
    acao = dados.get("acao")
    if acao not in TESTE_VALVULA_ACOES:
        return None
    nonce = dados.get("nonce")
    if not isinstance(nonce, str) or not 8 <= len(nonce) <= 64:
        return None
    try:
        quando = float(dados.get("quando"))
    except (TypeError, ValueError):
        return None
    if abs(float(agora) - quando) > TESTE_VALVULA_VALIDADE_SEG:
        return None
    return acao


def restaurar_config_teste_valido(dados):
    """Payload do restaurar_config limpo ou None: so as tres
    chaves booleanas e o registro/pendentes de antes, com
    tamanho limitado. Nada alem disso o gancho aceita."""
    if not isinstance(dados, dict):
        return None
    config = dados.get("config_restaurar")
    if not isinstance(config, dict):
        return None
    limpo = {}
    for chave in ("limitador_cpu_ligado",
                  "prioridade_disco_ligada",
                  "valvula_escape_ligada"):
        if not isinstance(config.get(chave), bool):
            return None
        limpo[chave] = config[chave]
    registro = dados.get("registro_antes")
    pendentes = dados.get("pendentes_antes")
    if not isinstance(registro, list) or len(registro) > 50:
        return None
    if not isinstance(pendentes, list) or len(pendentes) > 10:
        return None
    registro_limpo = []
    for item in registro:
        if not isinstance(item, dict):
            return None
        registro_limpo.append({
            "quando": item.get("quando", 0),
            "tipo": str(item.get("tipo", ""))[:60],
            "motivo": str(item.get("motivo", ""))[:500],
            "grave": bool(item.get("grave"))})
    if not all(isinstance(p, str) and len(p) <= 500
               for p in pendentes):
        return None
    return {"config": limpo, "registro": registro_limpo,
            "pendentes": list(pendentes)}


def normalizar_vinculos_processo(dados, perfis_foco):
    """Vinculo processo -> perfil de foco, limpo: nome de arquivo
    simples terminando em .exe (sem caminho) e perfil que existe.
    O que nao passa sai, sem derrubar o resto."""
    resultado = {}
    if not isinstance(dados, dict):
        return resultado
    perfis = set(perfis_foco or ())
    for nome, perfil in dados.items():
        lower = str(nome or "").strip().lower()
        if (not lower.endswith(".exe") or "/" in lower
                or "\\" in lower or len(lower) <= 4):
            continue
        if perfil in perfis:
            resultado[lower] = perfil
    return resultado


def aplicativos_para_desativar_ao_fechar(vinculos, perfil_atual,
                                         aplicativo_sessao=None):
    """Aplicativos cujo fechamento desativa o foco, se a opcao
    estiver ligada: qualquer aplicativo vinculado ao perfil em
    uso, nao so jogo conhecido. O aplicativo da oferta aceita
    entra junto, mesmo se a pessoa escolheu outro perfil na
    oferta. Vinculado a outro perfil nao desativa este foco."""
    resultado = {exe for exe, perfil in (vinculos or {}).items()
                 if perfil == perfil_atual}
    if aplicativo_sessao:
        resultado.add(str(aplicativo_sessao).lower())
    return resultado


def vinculos_que_abriram(anteriores, atuais, vinculos):
    """Processos vinculados que abriram agora. anteriores None =
    primeira foto ao abrir o aplicativo: quem ja estava aberto
    nao gera oferta. Pergunta toda vez que abrir de novo."""
    if anteriores is None:
        return []
    novos = {str(n).lower() for n in (atuais or ())} - \
        {str(n).lower() for n in (anteriores or ())}
    return [(nome, vinculos[nome]) for nome in sorted(novos)
            if nome in (vinculos or {})]


def prioridades_ligadas_ao_perfil(dados_prioridade, perfil_foco):
    """Perfis de prioridade ligados a este perfil de foco: marcar
    o pai marca o filho junto."""
    links = (dados_prioridade or {}).get("links", {})
    ligados = links.get(perfil_foco, []) if isinstance(links, dict) else []
    existentes = (dados_prioridade or {}).get("profiles", {})
    return [nome for nome in ligados if nome in existentes]


def opcoes_nucleos_fundo(nucleos_fisicos):
    """Quantidades oferecidas para o fundo, pelos nucleos reais da
    maquina: nunca mais do que existe, e sempre sobra pelo menos
    um nucleo para o jogo quando a maquina tem mais de um."""
    try:
        fisicos = int(nucleos_fisicos)
    except (TypeError, ValueError):
        fisicos = 1
    if fisicos <= 1:
        return [1]
    return list(range(1, fisicos))


def clamp_nucleos_fundo(valor, nucleos_fisicos):
    opcoes = opcoes_nucleos_fundo(nucleos_fisicos)
    try:
        valor = int(valor)
    except (TypeError, ValueError):
        valor = 2
    return max(opcoes[0], min(opcoes[-1], valor))


def mascara_nucleos_fundo(nucleos_fundo, nucleos_fisicos,
                          processadores_logicos):
    """Mascara dos ultimos processadores logicos, na proporcao dos
    nucleos fisicos escolhidos. Nunca prende em processador que
    nao existe nem ocupa a maquina inteira."""
    try:
        fisicos = max(1, int(nucleos_fisicos))
        logicos = max(1, int(processadores_logicos))
    except (TypeError, ValueError):
        return 1
    escolhidos = clamp_nucleos_fundo(nucleos_fundo, fisicos)
    por_nucleo = max(1, logicos // fisicos)
    quantidade = min(logicos - 1 if logicos > 1 else 1,
                     escolhidos * por_nucleo)
    quantidade = max(1, quantidade)
    mascara = 0
    for indice in range(logicos - quantidade, logicos):
        mascara |= 1 << indice
    return mascara


# Assistente inicial: explica CADA coisa, um item por vez,
# dentro de cada aba. Continuar avanca para o proximo item da
# mesma aba; Pular etapa pula a explicacao da aba inteira e vai
# para a proxima aba; Pular assistente encerra tudo. Cada item
# sabe desde qual versao ele existe: instalacao pura ve tudo,
# atualizacao ve so o que mudou depois da versao ja apresentada.
VERSAO_RECURSOS_NOVOS = "1.14.0.0"
ETAPAS_ASSISTENTE = (
    # ---- Aba Foco ----
    {"chave": "bem_vindo", "aba": "Foco", "desde": "1.0.0.0",
     "titulo": "Bem-vindo ao Modo Foco",
     "texto": "Que bom que você chegou. Vamos passear aba por "
              "aba, uma coisa de cada vez. Continuar mostra a "
              "próxima coisa desta aba; Pular etapa pula a aba "
              "inteira. Aqui na Foco você marca o que PODE "
              "continuar aberto: o resto fecha com educação, "
              "pedindo para salvar antes."},
    {"chave": "foco_lista_ajudantes", "aba": "Foco",
     "desde": "1.0.0.0",
     "titulo": "A lista e os ajudantes",
     "texto": "Só aplicativo conhecido entra na lista. "
              "Desconhecido, serviço e coisa do Windows nunca "
              "fecham, pode ficar tranquilo. A setinha ao lado "
              "de um aplicativo mostra os ajudantes dele: "
              "marcou o principal, os ajudantes vêm junto, "
              "igual pai e filho."},
    {"chave": "foco_perfis", "aba": "Foco", "desde": "1.0.0.0",
     "titulo": "Perfis de foco",
     "texto": "No topo fica o perfil: um conjunto pronto do "
              "que pode rodar, tipo um para o jogo e outro para "
              "estudar. Salvar perfil guarda as marcações de "
              "agora, Novo perfil cria outro e Excluir perfil "
              "apaga o escolhido. Nome de perfil não tem "
              "limite de tamanho."},
    {"chave": "foco_compartilhar", "aba": "Foco",
     "desde": "1.12.0.0",
     "titulo": "Exportar e importar perfil",
     "texto": "Exportar perfil junta os perfis que você "
              "marcar num arquivo só, ou um arquivo para cada "
              "um, para mandar para um amigo. Perfil de foco "
              "leva junto os aplicativos vinculados a ele, "
              "para o amigo importar já com o vínculo. "
              "Importar perfil recebe esse arquivo e confere "
              "tudo antes: se vier algo fora do padrão, ele "
              "recusa inteiro e não mexe em nada seu."},
    {"chave": "vinculo_processo", "aba": "Foco",
     "desde": VERSAO_RECURSOS_NOVOS,
     "titulo": "Vincular um aplicativo a um perfil",
     "texto": "Novidade boa: em \"Quando abrir\", escreva o "
              "nome de um jogo, ou de qualquer aplicativo, "
              "escolha o perfil e clique em Vincular. Quando "
              "ele abrir com o Modo Foco aberto, a gente "
              "pergunta qual perfil você quer usar, toda vez, "
              "porque um dia você pode querer outro."},
    {"chave": "vinculo_prioridade", "aba": "Foco",
     "desde": VERSAO_RECURSOS_NOVOS,
     "titulo": "Na oferta, a prioridade vem junto",
     "texto": "Na pergunta que aparece quando o aplicativo "
              "vinculado abre, dá para escolher também o perfil "
              "de prioridade, o negócio da CPU. O que já está "
              "ligado ao perfil de foco vem marcado junto, "
              "igual pai e filho. Nada ativa sem você aceitar, "
              "e Remover vínculo desfaz a ligação quando "
              "quiser. Exportar o perfil leva o vínculo junto "
              "para o amigo."},
    {"chave": "foco_ativar", "aba": "Foco", "desde": "1.0.0.0",
     "titulo": "O botão grande de ativar",
     "texto": "O botão azul ATIVAR FOCO liga tudo, depois de "
              "confirmar a lista do que vai fechar. O mesmo "
              "botão, vermelho, desativa e volta tudo ao "
              "normal. Embaixo ficam o estado e o registro do "
              "que aconteceu. O atalho Ctrl+Alt+F liga e "
              "desliga de qualquer lugar."},
    # ---- Aba Prioridade ----
    {"chave": "prioridade_lista", "aba": "Prioridade",
     "desde": "1.0.0.0",
     "titulo": "Quem passa na frente",
     "texto": "Sabe quando o jogo disputa atenção com tudo "
              "que está aberto? Nesta aba você marca quem passa "
              "na frente na fila do processador e clica em "
              "Aplicar prioridade. O perfil salvo é reaplicado "
              "sozinho somente durante o foco; sem foco, nada "
              "é reaplicado. Quem não está marcado continua "
              "rodando, só espera um pouco mais."},
    {"chave": "prioridade_perfis", "aba": "Prioridade",
     "desde": "1.0.0.0",
     "titulo": "Perfis de prioridade",
     "texto": "Igual na aba Foco: dá para salvar, criar e "
              "excluir perfis de prioridade, e também exportar "
              "e importar para compartilhar com um amigo, com "
              "a mesma conferência de segurança na importação."},
    {"chave": "prioridade_ligados", "aba": "Prioridade",
     "desde": "1.9.0.0",
     "titulo": "Ligar prioridade ao perfil de foco",
     "texto": "Aqui você liga este perfil de prioridade aos "
              "perfis de foco que quiser. Marcou o perfil de "
              "foco, a prioridade ligada vem junto, sem você "
              "precisar lembrar de nada. É a mesma lógica de "
              "pai e filho da lista de aplicativos."},
    # ---- Aba Limitador de CPU ----
    {"chave": "limitador_ligar", "aba": "Limitador de CPU",
     "desde": "1.11.0.0",
     "titulo": "Ligar o limitador de CPU",
     "texto": "Tem aplicativo de fundo que adora comer o "
              "processador bem na hora da partida. Ligando o "
              "limitador, durante o foco ele segura esse "
              "aplicativo no limite que você escolher, em "
              "silêncio e sem fechar nada. Nasce desligado: "
              "quem decide é você. Quem está no perfil nunca "
              "é limitado."},
    {"chave": "limitador_limite", "aba": "Limitador de CPU",
     "desde": "1.11.0.0",
     "titulo": "Limite por aplicativo",
     "texto": "O limite é por aplicativo, somado com os "
              "ajudantes dele, em porcentagem do processador. "
              "Dá para escolher meio núcleo, um núcleo, dois, "
              "ou escrever o número exato, tipo 6,2. Cópias "
              "abertas do mesmo programa desconhecido têm "
              "limite próprio, cada uma o seu."},
    {"chave": "limitador_esperar", "aba": "Limitador de CPU",
     "desde": "1.11.0.0",
     "titulo": "Esperar antes de limitar",
     "texto": "É o tempo que o aplicativo precisa ficar "
              "acima do limite antes de ser segurado, de 0 a "
              "30 segundos. Zero segura na primeira amostra. "
              "O Windows segura pela média, então uma amostra "
              "curta pode passar um pouquinho: a média é que "
              "fica no limite que você escolheu."},
    {"chave": "afinidade", "aba": "Limitador de CPU",
     "desde": VERSAO_RECURSOS_NOVOS,
     "titulo": "Mandar o fundo para poucos núcleos",
     "texto": "Novidade: você pode mandar o aplicativo de "
              "fundo morar só em poucos núcleos do "
              "processador, deixando os outros livres para o "
              "jogo. Você escolhe quantos, pelas opções reais "
              "da sua máquina, sempre sobrando núcleo para o "
              "jogo. Nasce desligado e volta ao normal ao "
              "desativar o foco."},
    {"chave": "prioridade_disco", "aba": "Limitador de CPU",
     "desde": VERSAO_RECURSOS_NOVOS,
     "titulo": "Baixar a prioridade de disco do fundo",
     "texto": "Quando o jogo carrega o mapa e outro "
              "aplicativo está usando o disco ao mesmo tempo, "
              "os dois esperam na fila. Ligando isto, o "
              "aplicativo de fundo vai para trás na fila e o "
              "jogo passa na frente. Não para o outro, só faz "
              "ele esperar um pouco mais. Também nasce "
              "desligado e restaura ao desativar."},
    {"chave": "limitador_lista", "aba": "Limitador de CPU",
     "desde": "1.11.0.0",
     "titulo": "Limitados nesta ativação",
     "texto": "Embaixo fica a lista de quem foi limitado "
              "nesta ativação do foco, e ela mantém quem já "
              "foi limitado mesmo depois de acalmar ou fechar. "
              "Quem está acima do limite e não foi limitado "
              "aparece com o motivo, em linguagem simples. "
              "Sem aviso na tela durante o jogo: a lista espera "
              "você aqui."},
    # ---- Aba Valvula de escape ----
    {"chave": "valvula_ligar", "aba": "Válvula de escape",
     "desde": VERSAO_RECURSOS_NOVOS,
     "titulo": "Sua rede de segurança",
     "texto": "Esta aba é nova: a válvula de escape nasce "
              "ligada e tem liga e desliga. Se der problema, ela "
              "ignora o que ia dar errado, continua rodando e "
              "deixa o aviso esperando na telinha da aba Foco, "
              "sem desligar nada nem roubar sua tela. Só se o "
              "mesmo problema se repetir 10 vezes ela desliga a "
              "parte com problema e avisa. Exceção: o peso do "
              "próprio Modo Foco desliga na hora quando bate o "
              "limite na janela de verificação. Desligada por "
              "você, nenhuma proteção age, e a aba deixa isso "
              "claro."},
    {"chave": "valvula_protecoes", "aba": "Válvula de escape",
     "desde": VERSAO_RECURSOS_NOVOS,
     "titulo": "Quando ela age",
     "texto": "Cada proteção tem sua explicação na setinha: "
              "o mesmo erro interno 5 vezes em 120 segundos "
              "impedindo o trabalho, aplicativo limitado que "
              "fecha e volta 5 vezes em 120 segundos, o "
              "Windows recusando o limite em massa. Cada "
              "problema desses é ignorado e registrado; só na "
              "décima vez do mesmo problema ela desliga a parte "
              "com problema, para não esconder defeito nem "
              "estragar seu jogo à toa. O peso do próprio Modo "
              "Foco é diferente: espera 1 minuto depois de "
              "ligar o foco, verifica por 30 segundos a cada "
              "segundo e, passando do limite em 10 das 30 "
              "verificações, desliga o foco na hora e avisa. "
              "O limite nasce em 10% e dá para mudar de 1% a "
              "50% nesta aba."},
    {"chave": "valvula_fechamento", "aba": "Válvula de escape",
     "desde": VERSAO_RECURSOS_NOVOS,
     "titulo": "Nunca fechar o que não deve",
     "texto": "Antes de fechar qualquer coisa, a lista de "
              "aplicativos conhecidos é conferida. Fora dela, "
              "não fecha: ignora a tentativa, continua o resto "
              "e o aviso fica esperando na telinha, mostrando "
              "qual aplicativo era. Jogo novo, que não está na "
              "lista, nunca é fechado: roda livre. Isto é trava "
              "contra defeito nosso, não comportamento normal."},
    {"chave": "valvula_registro", "aba": "Válvula de escape",
     "desde": VERSAO_RECURSOS_NOVOS,
     "titulo": "O registro do que ela fez",
     "texto": "Tudo que ela ignorou e o que ela desligou fica "
              "registrado nesta aba, com motivo e contagem. O "
              "aviso espera na telinha da aba Foco e aparece ao "
              "desativar o foco ou reabrir o aplicativo, para "
              "nunca roubar sua tela no meio da partida."},
    # ---- Aba Configuracoes ----
    {"chave": "config_reabrir_jogo", "aba": "Configurações",
     "desde": "1.0.0.0",
     "titulo": "Reabrir e o aplicativo fechar",
     "texto": "Aqui mora o seu jeito de usar. Reabrir "
              "aplicações fechadas ao desativar traz de volta o "
              "que o foco fechou, reabrindo o aplicativo e não "
              "a sessão: aba e documento como estavam não "
              "voltam. Desativar sozinho quando o "
              "aplicativo vinculado fechar encerra o foco junto "
              "com ele, qualquer aplicativo vinculado ao perfil "
              "em uso, e Oferecer ativar quando um jogo abrir "
              "pergunta antes, sem ativar nada sozinho."},
    {"chave": "config_atualizacao", "aba": "Configurações",
     "desde": "1.0.0.0",
     "titulo": "Perguntas de atualização",
     "texto": "Atualização sempre pede sua permissão, nunca "
              "é silenciosa. Aqui você escolhe se ele pergunta "
              "também com o aplicativo aberto e de quanto em "
              "quanto tempo. Seus perfis e configurações ficam "
              "guardados na pasta de dados do usuário, então "
              "atualizar nunca apaga perfil de ninguém."},
    {"chave": "config_voltar", "aba": "Configurações",
     "desde": "1.0.0.0",
     "titulo": "Fechar de novo quem voltar",
     "texto": "Aplicativo conhecido fora do perfil que "
              "reabrir durante o foco pode ser fechado de novo, "
              "se passar do tamanho de memória que você "
              "escolher. Desligado é o padrão e ninguém é "
              "fechado de novo. Ligado, cuidado com aplicativo "
              "que o Windows reabre sozinho: ele pode entrar "
              "num ciclo de fechar e voltar."},
    {"chave": "config_janela", "aba": "Configurações",
     "desde": "1.13.0.0",
     "titulo": "Minimizar e fechar a janela",
     "texto": "Minimizar fica na barra de tarefas, do jeito "
              "que você já conhece. Fechar no X vai para os "
              "ícones ocultos e o Modo Foco continua rodando; "
              "sair de verdade é pelo menu do ícone. Se "
              "preferir, dá para mandar o minimizar para os "
              "ícones ocultos também."},
    {"chave": "config_assistente_limpeza", "aba": "Configurações",
     "desde": "1.12.0.0",
     "titulo": "Rever o assistente e limpar cópias",
     "texto": "O botão Reabrir o assistente inicial "
              "reapresenta esta voltinha inteira quando você "
              "quiser, item por item. E Limpar cópias antigas "
              "da pasta tira, para a Lixeira, as cópias velhas "
              "que ficaram na pasta do aplicativo de versões "
              "antigas."},
    {"chave": "config_limpar_desinstalar", "aba": "Configurações",
     "desde": "1.13.0.0",
     "titulo": "Limpar e desinstalar, separados",
     "texto": "Dois botões vermelhos, cada um com sua "
              "confirmação: Limpar perfis e configurações "
              "deixa o aplicativo como novo, continuando "
              "instalado. Desinstalar o Modo Foco remove tudo "
              "de verdade. Os dois mandam para a Lixeira, "
              "recuperável, e nenhum apaga nada com o foco "
              "ativo."},
    # ---- Aba Novidades ----
    {"chave": "novidades_versoes", "aba": "Novidades",
     "desde": "1.12.0.0",
     "titulo": "O que mudou nas últimas versões",
     "texto": "A aba Novidades conta, curtinho, o que mudou "
              "nas últimas três versões. Cada versão tem sua "
              "setinha, e dentro dela cada assunto também: "
              "clicou, desce a explicação. Tudo nasce fechado, "
              "para não virar textão."},
    {"chave": "novidades_site", "aba": "Novidades",
     "desde": "1.12.0.0",
     "titulo": "Versões antigas no site",
     "texto": "Embaixo da aba fica o link para o site, onde "
              "dá para ver as versões mais antigas a fundo e "
              "baixar o aplicativo direto, sem extrair nada. "
              "Baixar e abrir, só isso."},
    # ---- Aba Ajuda ----
    {"chave": "ajuda", "aba": "Ajuda", "desde": "1.0.0.0",
     "titulo": "Ajuda, sem pressa",
     "texto": "Para fechar: a aba Ajuda explica tudo com "
              "calma, quando você quiser reler. Pronto, a casa "
              "é sua. Bom jogo, e que nada roube sua partida."},
)


def etapas_assistente(versao_apresentada=None, instalacao_pura=False):
    """Itens para mostrar, um por coisa de cada aba: instalacao
    pura (ou nada apresentado) ve tudo; atualizacao ve so itens
    mais novos que a versao ja apresentada. Ja viu tudo: lista
    vazia, sem incomodar."""
    if instalacao_pura or not versao_apresentada:
        return list(ETAPAS_ASSISTENTE)
    vista = version_parts(versao_apresentada)
    return [etapa for etapa in ETAPAS_ASSISTENTE
            if version_parts(etapa["desde"]) > vista]


def proximo_item_assistente(itens, indice):
    """Continuar: proximo item, ainda explicando a mesma aba
    enquanto houver coisa nela. None no ultimo item: concluir."""
    if indice + 1 < len(itens or ()):
        return indice + 1
    return None


def pular_aba_assistente(itens, indice):
    """Pular etapa: salta a explicacao da aba inteira e vai
    para o primeiro item da proxima aba. None se ja esta na
    ultima aba: pular encerra o assistente."""
    itens = list(itens or ())
    if not itens or indice >= len(itens):
        return None
    aba_atual = itens[indice]["aba"]
    for seguinte in range(indice + 1, len(itens)):
        if itens[seguinte]["aba"] != aba_atual:
            return seguinte
    return None


def posicao_na_aba_assistente(itens, indice):
    """(posicao, total) do item dentro da aba dele, para o
    cartao dizer \"item 2 de 7 nesta aba\"."""
    itens = list(itens or ())
    aba = itens[indice]["aba"]
    da_aba = [i for i, item in enumerate(itens)
              if item["aba"] == aba]
    return da_aba.index(indice) + 1, len(da_aba)


def versao_apresentada_apos(etapas, versao_atual=None):
    """Versao a guardar depois de apresentar (ou pular): a maior
    entre a atual e a das etapas mostradas, para a proxima
    abertura nao repetir o que ja foi apresentado."""
    atual = versao_atual or VERSION
    candidatas = [atual]
    candidatas += [e["desde"] for e in (etapas or ())]
    maior = max(candidatas, key=version_parts)
    # Nunca gravar versao maior que a do aplicativo: build de
    # teste apresentando recurso da proxima versao nao pode
    # calar a apresentacao de verdade quando ela sair.
    return atual if version_parts(maior) > version_parts(atual) \
        else maior


def linhas_registro_valvula(registro):
    """Registro da valvula em linguagem de usuario, mais novo
    primeiro. Vazio diz a verdade: ela nunca precisou agir."""
    itens = [i for i in (registro or ()) if isinstance(i, dict)]
    if not itens:
        return ["A válvula nunca precisou agir neste computador."]
    linhas = []
    for item in reversed(itens[-50:]):
        quando = item.get("quando")
        hora = (time.strftime("%d/%m %H:%M", time.localtime(quando))
                if isinstance(quando, (int, float)) else "sem hora")
        linhas.append(f"{hora}  -  {item.get('motivo', '')}")
    return linhas


JOB_OBJECT_CPU_RATE_CONTROL = 15
JOB_CPU_ENABLE = 0x00000001
JOB_CPU_HARD_CAP = 0x00000004
PROCESS_SET_QUOTA = 0x0100


class _JOBOBJECT_CPU_RATE_CONTROL(ctypes.Structure):
    _fields_ = [("ControlFlags", wt.DWORD), ("CpuRate", wt.DWORD)]


def job_criar():
    """Handle do job ou None. Falha aqui vira motivo visivel na aba
    ("Windows recusou criar o controle"), nao erro do ciclo."""
    if kernel32 is None:
        return None
    handle = leitura_auxiliar_segura(
        kernel32.CreateJobObjectW, None, None, None)
    return handle or None


def job_definir_teto(job, percent):
    """percent None/0 desliga o teto (processo continua no job, sem
    limite: nao existe sair de job, entao o mesmo job liga e desliga).
    False quando o Windows recusa ou a chamada falha."""
    if kernel32 is None or not job:
        return False
    info = _JOBOBJECT_CPU_RATE_CONTROL()
    if percent:
        info.ControlFlags = JOB_CPU_ENABLE | JOB_CPU_HARD_CAP
        info.CpuRate = cpu_rate_value(percent)
    return bool(leitura_auxiliar_segura(
        kernel32.SetInformationJobObject, False,
        job, JOB_OBJECT_CPU_RATE_CONTROL, ctypes.byref(info),
        ctypes.sizeof(info)))


def job_adicionar(job, pid):
    if kernel32 is None or not job:
        return False
    handle = leitura_auxiliar_segura(
        kernel32.OpenProcess, None,
        PROCESS_SET_QUOTA | PROCESS_TERMINATE, False, pid)
    if not handle:
        return False
    try:
        return bool(leitura_auxiliar_segura(
            kernel32.AssignProcessToJobObject, False, job, handle))
    finally:
        _fechar_handle(handle)


def terminate(pid):
    if kernel32 is None:
        return False
    handle = leitura_auxiliar_segura(
        kernel32.OpenProcess, None, PROCESS_TERMINATE, False, pid)
    if not handle:
        return False
    try:
        return bool(leitura_auxiliar_segura(
            kernel32.TerminateProcess, False, handle, 0))
    finally:
        _fechar_handle(handle)


def set_priority(pid, priority):
    if kernel32 is None:
        return False
    handle = leitura_auxiliar_segura(
        kernel32.OpenProcess, None,
        PROCESS_SET_INFORMATION, False, pid)
    if not handle:
        return False
    try:
        return bool(leitura_auxiliar_segura(
            kernel32.SetPriorityClass, False, handle, priority))
    finally:
        _fechar_handle(handle)


def afinidade_atual(pid):
    """Mascara atual do processo, ou None se nao der para ler."""
    if kernel32 is None:
        return None
    handle = _open_process_query(pid)
    if not handle:
        return None
    try:
        processo = ctypes.c_size_t(0)
        sistema = ctypes.c_size_t(0)
        ok = leitura_auxiliar_segura(
            kernel32.GetProcessAffinityMask, False, handle,
            ctypes.byref(processo), ctypes.byref(sistema))
        return processo.value if ok and processo.value else None
    finally:
        _fechar_handle(handle)


def definir_afinidade(pid, mascara):
    if kernel32 is None or not mascara:
        return False
    handle = leitura_auxiliar_segura(
        kernel32.OpenProcess, None, PROCESS_SET_INFORMATION,
        False, pid)
    if not handle:
        return False
    try:
        return bool(leitura_auxiliar_segura(
            kernel32.SetProcessAffinityMask, False, handle,
            ctypes.c_size_t(mascara)))
    finally:
        _fechar_handle(handle)


# Prioridade de disco (IO): classe 33 do NtSetInformationProcess,
# valores 0 muito baixa, 1 baixa, 2 normal. Baixa faz o fundo
# esperar na fila; o original e lido antes e restaurado depois.
PROCESS_IO_PRIORITY = 33
IO_PRIORITY_LOW = 1


def prioridade_disco_atual(pid):
    if ntdll is None:
        return None
    handle = _open_process_query(pid)
    if not handle:
        return None
    try:
        valor = ctypes.c_int(2)
        retorno = leitura_auxiliar_segura(
            ntdll.NtQueryInformationProcess, -1, handle,
            PROCESS_IO_PRIORITY, ctypes.byref(valor),
            ctypes.sizeof(valor), None)
        return valor.value if retorno == 0 else None
    finally:
        _fechar_handle(handle)


def definir_prioridade_disco(pid, valor):
    if ntdll is None:
        return False
    handle = leitura_auxiliar_segura(
        kernel32.OpenProcess, None, PROCESS_SET_INFORMATION,
        False, pid) if kernel32 is not None else None
    if not handle:
        return False
    try:
        dado = ctypes.c_int(int(valor))
        retorno = leitura_auxiliar_segura(
            ntdll.NtSetInformationProcess, -1, handle,
            PROCESS_IO_PRIORITY, ctypes.byref(dado),
            ctypes.sizeof(dado))
        return retorno == 0
    finally:
        _fechar_handle(handle)


class MEMORYSTATUSEX(ctypes.Structure):
    _fields_ = [
        ("dwLength", wt.DWORD), ("dwMemoryLoad", wt.DWORD),
        ("ullTotalPhys", ctypes.c_ulonglong), ("ullAvailPhys", ctypes.c_ulonglong),
        ("ullTotalPageFile", ctypes.c_ulonglong), ("ullAvailPageFile", ctypes.c_ulonglong),
        ("ullTotalVirtual", ctypes.c_ulonglong), ("ullAvailVirtual", ctypes.c_ulonglong),
        ("ullAvailExtendedVirtual", ctypes.c_ulonglong),
    ]


def ram_status():
    status = MEMORYSTATUSEX()
    if kernel32 is None:
        return None
    status.dwLength = ctypes.sizeof(status)
    if not leitura_auxiliar_segura(
            kernel32.GlobalMemoryStatusEx, False, ctypes.byref(status)):
        return None
    gb = 1024 ** 3
    total = status.ullTotalPhys / gb
    free = status.ullAvailPhys / gb
    return total, total - free, free, status.dwMemoryLoad


# Barra de tarefas quieta durante o foco: pesquisa e Widgets chamam o
# Edge de volta. Desliga ao ativar, restaura exatamente ao desativar.
TASKBAR_VALUES = ("SearchboxTaskbarMode", "TaskbarDa")


def taskbar_quiet(on, previous=None):
    """on=True desliga pesquisa e Widgets e devolve os valores antigos.
    on=False restaura os valores guardados."""
    if os.name != "nt":
        return {}
    import winreg
    path = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced"
    saved = {}
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, path, 0,
                            winreg.KEY_READ | winreg.KEY_SET_VALUE) as key:
            for name in TASKBAR_VALUES:
                try:
                    saved[name] = winreg.QueryValueEx(key, name)[0]
                except OSError:
                    saved[name] = None
                if on:
                    winreg.SetValueEx(key, name, 0, winreg.REG_DWORD, 0)
                elif previous and previous.get(name) is not None:
                    winreg.SetValueEx(key, name, 0, winreg.REG_DWORD,
                                      int(previous[name]))
    except OSError:
        return {}
    if user32 is not None:
        leitura_auxiliar_segura(
            user32.SendMessageTimeoutW, None,
            0xFFFF, 0x001A, 0, "TraySettings", 0, 1000, None)
    return saved


def power_scheme():
    try:
        out = subprocess.run(["powercfg", "/getactivescheme"], capture_output=True,
                             text=True, timeout=10, creationflags=0x08000000)
        match = re.search(r"([0-9a-fA-F-]{36})", out.stdout)
        return match.group(1) if match else None
    except Exception:
        return None


def set_power_scheme(guid):
    try:
        subprocess.run(["powercfg", "/setactive", guid], capture_output=True,
                       timeout=10, creationflags=0x08000000)
        return True
    except Exception:
        return False



HELP_TEXT = """COMO USAR

1. Escolha o perfil no topo: Battlefield solo, Battlefield + WhatsApp ou Estudo.
2. Marque o que PODE rodar. O resto da lista fecha ao ativar.
3. Clique no botão azul ATIVAR FOCO e confirme a lista do que vai fechar.
4. Para voltar ao normal, clique no mesmo botão, agora vermelho: DESATIVAR FOCO.

PERFIS

Salvar perfil: ajuste as marcações e clique em Salvar perfil.
Novo perfil: clique em Novo perfil, dê um nome e ajuste as marcações.
Exemplo: perfil "Battlefield + Discord", marcando o jogo e o Discord.
Compartilhar perfil: Exportar perfil abre a lista de todos os perfis, de foco e de prioridade, para marcar os que quer exportar, do jeito que estão salvos. Perfil de foco leva junto os aplicativos vinculados a ele, para quem importar já ficar com o vínculo. Com a caixa "Juntar os perfis marcados num arquivo só" marcada, sai um arquivo com todos; desmarcada, sai um arquivo para cada perfil. Importar perfil lê arquivo de um perfil ou de vários juntos, e vínculo pode apontar para perfil que veio no mesmo arquivo. Só entra aplicativo que o Modo Foco já conhece e nível de prioridade que existe; se um perfil do arquivo estiver errado ou oferecer risco, o arquivo inteiro é recusado com o motivo, sem mexer nos seus perfis e sem importar metade. Se já existir perfil com o mesmo nome, você escolhe substituir ou guardar os dois, perfil por perfil.
Onde ficam os dados: perfis, prioridades e configurações moram na pasta de dados do usuário do Windows, fora da pasta do aplicativo. Atualizar o aplicativo não apaga perfil nenhum. Se ainda houver cópia antiga na pasta do aplicativo, ele pergunta se quer mandar para a Lixeira para deixar a pasta limpa; mantendo, não pergunta de novo, e dá para limpar depois em Configurações, em "Limpar cópias antigas da pasta". Durante o foco esse aviso espera, para não aparecer no meio do jogo.

Perfis que já vêm prontos:

- Battlefield solo: só o Battlefield 4, o EA app e a Steam rodam. Todo o resto fecha. Para jogar sem nada disputando memória e processador.
- Battlefield + WhatsApp: o mesmo do solo, mas o WhatsApp fica aberto junto, para não perder mensagem enquanto joga.
- Estudo: só o VS Code e o Chrome rodam. Fecha jogo, loja, conversa e o resto, para estudar e programar sem distração pesando no PC.

SEGURANÇA

- Só fecha aplicativo conhecido: navegador, Steam, Epic, Discord, WhatsApp, VS Code, ChatGPT, BlueStacks, OneDrive e parecidos.
- Serviço, parte interna do Windows, licença e qualquer aplicativo desconhecido NUNCA fecham, nem aparecem na lista. Acer, AMD, Realtek, AVG, CODESYS e proteção contra trapaça em jogo ficam intocados.
- Aplicativo com trabalho não salvo pede para salvar antes de fechar.
- Antes de fechar qualquer coisa, o programa mostra a lista e pede sua confirmação.

DESEMPENHO

Ao ativar: energia em desempenho máximo e prioridade alta no que ficou rodando, como o jogo.
Ao desligar: a energia volta ao plano anterior e o que foi fechado reabre.

ABA PRIORIDADE

Lista os aplicativos conhecidos que estão rodando. Marque o aplicativo, escolha o nível (Tempo real, Alta, Acima do normal, Normal, Abaixo do normal ou Baixa, igual ao Gerenciador de Tarefas) e clique em Aplicar prioridade. O perfil de prioridade salvo é reaplicado sozinho a cada 30 segundos somente durante o foco; sem foco, nada é reaplicado.
Tempo real pode travar o PC: use só se souber o que está fazendo.

PÁGINAS DENTRO DE APLICATIVOS (WEBVIEW2)

Alguns programas mostram página da internet por dentro usando uma parte do Edge chamada WebView2. Ela aparece na lista com o nome do aplicativo principal, por exemplo "WebView2 do Muse", e só fecha junto com ele, nunca sozinha com ele aberto. Se o aplicativo principal já fechou e ela ficou aberta, fecha sozinha.
A parte do Edge usada pelo próprio Windows (Widgets, pesquisa) não aparece nem fecha; o rodapé da lista mostra quanta memória ela ocupa.
Na lista, aplicativo com setinha ao lado tem ajudantes: clique na setinha para ver, um pouco para dentro, quem vai junto com ele. Fechado, os ajudantes não ocupam espaço.
Nas abas, assunto com setinha ao lado tem texto escondido: clique na setinha para ler, clique de novo para esconder. Fechado, só o nome do assunto aparece e a tela fica limpa.

ABA LIMITADOR DE CPU

Durante o foco, aplicativo fora do perfil que passar do limite pelo tempo escolhido fica segurado nesse limite. O limite vale para o aplicativo somado com os ajudantes dele. Se o mesmo programa desconhecido estiver aberto em várias cópias, cada cópia tem o próprio limite.
Você pode escolher meio, um ou dois núcleos (núcleo é uma parte do processador), ou escrever a porcentagem de todo o processador, por exemplo 6,2. A aba mostra quanto isso representa nesta máquina.
Esperar zero segundo limita assim que o uso passar do limite. Para liberar, o uso precisa acalmar abaixo do limite por alguns segundos.
Para a média ficar no limite escolhido, o Windows recebe um valor um pouco menor. Em medições bem curtas o uso pode passar um pouco do limite, mas a média fica nele.
Quem está no perfil nunca é limitado. Parte interna do Windows e serviço nunca são tocados. Na dúvida, o Modo Foco não limita e escreve o motivo na lista.
Desligado é o padrão: quem decide é você. Sem aviso na tela durante o foco: a lista de quem está limitado fica na própria aba e mantém, enquanto o foco estiver ativo, quem já foi limitado desta vez, mesmo depois de acalmar ou fechar. Desativar o foco limpa a lista.

VÍNCULO DE APLICATIVO A PERFIL

Na aba Foco, escreva o nome de um jogo ou qualquer aplicativo e vincule a um perfil. Quando ele abrir com o Modo Foco aberto, ele pergunta qual perfil usar, toda vez, e dá para escolher também o perfil de prioridade; o ligado ao perfil de foco já vem marcado junto. Nada ativa sozinho sem você aceitar. Exportar o perfil leva o vínculo junto.

CONFIGURAÇÕES

Reabrir aplicações fechadas ao desativar: reabre o aplicativo, não a sessão. Aba, documento ou conversa do jeito que estava não volta; o programa abre de novo do começo.
Desativar o foco sozinho quando o aplicativo vinculado fechar: vale para qualquer aplicativo vinculado ao perfil em uso, não só jogo conhecido. Ele fechou e ficou fechado por alguns segundos, o foco desliga sozinho.
Fechar quem voltar com mais de X MB: desligado é o padrão e ninguém é fechado de novo. Escolhendo um valor, aplicativo conhecido fora do perfil que reabrir durante o foco usando mais memória que ele é fechado de novo. Cuidado com aplicativo que o Windows reabre sozinho: ele pode entrar num ciclo de fechar e voltar.

VÁLVULA DE ESCAPE

Aba própria, ligada por padrão, com liga e desliga. Se der problema, ela ignora o que ia dar errado, continua rodando e deixa o aviso esperando na telinha de registro da aba Foco, para você ver depois: tentou tal coisa, não conseguiu, foi ignorado. Nada desliga e nenhum aviso rouba a tela no meio da partida. Só se o mesmo problema se repetir 10 vezes ela desliga a parte com problema e avisa, porque ignorar para sempre esconderia o defeito. Exceção: o peso do próprio Modo Foco é verificado em janela: ligou o foco, espera 1 minuto, verifica por 30 segundos a cada segundo e, passando do limite em 10 das 30 verificações, desliga o foco na hora e avisa. O limite nasce em 10% do processador e dá para mudar de 1% a 50% na aba da válvula. Antes de fechar qualquer coisa, a lista de aplicativos conhecidos é conferida: fora dela, não fecha.

NÚCLEOS E FILA DO DISCO

Na aba Limitador de CPU, duas opções desligadas por padrão: mandar o aplicativo de fundo para poucos núcleos (você escolhe quantos, pelos núcleos reais da máquina) e baixar a prioridade de disco dele para o jogo passar na frente na fila. Só durante o foco, só fora do perfil, e tudo volta ao desativar.

ASSISTENTE INICIAL

Na instalação nova ele apresenta tudo, aba por aba e uma coisa de cada vez: Continuar mostra a próxima coisa da mesma aba, Pular etapa pula a aba inteira e Pular assistente encerra tudo. Numa atualização, ele apresenta só o que mudou naquela versão. Dá para reabrir quando quiser em Configurações.

ÍCONES OCULTOS

Aqueles ícones são programas em segundo plano. Quando o Modo Foco fecha o programa, o ícone some junto.
"""

HIGH_PERFORMANCE = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c"


# --- Icones ocultos (bandeja do sistema), so com ctypes, sem dependencia ---
TRAY_CALLBACK = 0x8001  # WM_APP + 1
TRAY_OPEN, TRAY_EXIT, TRAY_CONFIG, TRAY_TOGGLE = 1001, 1002, 1003, 1004


class NOTIFYICONDATAW(ctypes.Structure):
    _fields_ = [
        ("cbSize", wt.DWORD), ("hWnd", wt.HWND), ("uID", wt.UINT),
        ("uFlags", wt.UINT), ("uCallbackMessage", wt.UINT),
        ("hIcon", wt.HICON), ("szTip", wt.WCHAR * 128),
        ("dwState", wt.DWORD), ("dwStateMask", wt.DWORD),
        ("szInfo", wt.WCHAR * 256), ("uTimeoutOrVersion", wt.UINT),
        ("szInfoTitle", wt.WCHAR * 64), ("dwInfoFlags", wt.DWORD),
        ("guidItem", ctypes.c_byte * 16), ("hBalloonIcon", wt.HICON),
    ]


class TrayIcon:
    """Icone nos icones ocultos: duplo clique abre, botao direito tem
    Abrir e Sair. Roda numa thread com janela escondida propria e
    avisa a interface pela fila, sem tocar no tkinter de fora."""

    def __init__(self, events, icon_path, state=None):
        self.events = events
        self.state = state if state is not None else {}
        self.icon_path = icon_path
        self.hwnd = None
        self.nid = None
        self._wndproc = None
        threading.Thread(target=self._run, daemon=True).start()

    def _run(self):
        if user32 is None or shell32 is None or kernel32 is None:
            return
        # Assinaturas (argtypes/restype) ja configuradas na abertura
        # do app, em _configurar_assinaturas: sem restype de ponteiro
        # o ctypes cortaria o endereco da janela em 32 bits.
        WNDPROC = ctypes.WINFUNCTYPE(
            ctypes.c_ssize_t, wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM)

        def proc(hwnd, msg, wparam, lparam):
            if msg == TRAY_CALLBACK:
                if lparam == 0x0203:  # WM_LBUTTONDBLCLK
                    self.events.put("open")
                elif lparam == 0x0205:  # WM_RBUTTONUP
                    self._menu(hwnd)
                return 0
            if msg == 0x0111:  # WM_COMMAND
                cmd = wparam & 0xFFFF
                if cmd == TRAY_OPEN:
                    self.events.put("open")
                elif cmd == TRAY_CONFIG:
                    self.events.put("config")
                elif cmd == TRAY_TOGGLE:
                    self.events.put("toggle")
                elif cmd == TRAY_EXIT:
                    self.events.put("exit")
                return 0
            return user32.DefWindowProcW(hwnd, msg, wparam, lparam)

        self._wndproc = WNDPROC(proc)

        class WNDCLASSW(ctypes.Structure):
            _fields_ = [
                ("style", wt.UINT), ("lpfnWndProc", WNDPROC),
                ("cbClsExtra", ctypes.c_int), ("cbWndExtra", ctypes.c_int),
                ("hInstance", wt.HINSTANCE), ("hIcon", wt.HICON),
                ("hCursor", wt.HANDLE), ("hbrBackground", wt.HANDLE),
                ("lpszMenuName", wt.LPCWSTR), ("lpszClassName", wt.LPCWSTR),
            ]

        wc = WNDCLASSW()
        wc.lpfnWndProc = self._wndproc
        wc.hInstance = kernel32.GetModuleHandleW(None)
        wc.lpszClassName = "ModoFocoTray"
        user32.RegisterClassW(ctypes.byref(wc))
        self.hwnd = user32.CreateWindowExW(
            0, "ModoFocoTray", "Modo Foco", 0, 0, 0, 0, 0,
            None, None, wc.hInstance, None)
        icon = user32.LoadImageW(None, self.icon_path, 1, 16, 16, 0x0010)
        if not icon:
            icon = user32.LoadIconW(None, ctypes.c_void_p(32512))
        nid = NOTIFYICONDATAW()
        nid.cbSize = ctypes.sizeof(nid)
        nid.hWnd = self.hwnd
        nid.uID = 1
        nid.uFlags = 0x0001 | 0x0002 | 0x0004  # mensagem, icone, dica
        nid.uCallbackMessage = TRAY_CALLBACK
        nid.hIcon = icon
        nid.szTip = "Modo Foco"
        self.nid = nid
        added = shell32.Shell_NotifyIconW(0, ctypes.byref(nid))  # NIM_ADD
        if not added:
            # Sem icone valido o Windows recusa calado: tenta de novo
            # com o icone padrao do sistema.
            nid.hIcon = user32.LoadIconW(None, ctypes.c_void_p(32512))
            added = shell32.Shell_NotifyIconW(0, ctypes.byref(nid))
        try:
            with open(LOG_FILE, "a",
                      encoding="utf-8") as fh:
                fh.write(f"hwnd={self.hwnd} icone={icon} "
                         f"caminho={self.icon_path} adicionado={added}\n")
        except Exception:
            pass
        msg = wt.MSG()
        while user32.GetMessageW(ctypes.byref(msg), None, 0, 0) > 0:
            user32.TranslateMessage(ctypes.byref(msg))
            user32.DispatchMessageW(ctypes.byref(msg))

    def _menu(self, hwnd):
        menu = user32.CreatePopupMenu()
        user32.AppendMenuW(menu, 0, TRAY_OPEN, "Abrir o Modo Foco")
        user32.AppendMenuW(menu, 0, TRAY_CONFIG, "Configurações")
        user32.AppendMenuW(menu, 0x0800, 0, None)  # separador
        label = ("Desativar foco" if self.state.get("active")
                 else "Ativar foco")
        user32.AppendMenuW(menu, 0, TRAY_TOGGLE, label)
        user32.AppendMenuW(menu, 0x0800, 0, None)
        user32.AppendMenuW(menu, 0, TRAY_EXIT, "Fechar")
        point = wt.POINT()
        user32.GetCursorPos(ctypes.byref(point))
        user32.SetForegroundWindow(hwnd)
        user32.TrackPopupMenu(menu, 0x0002, point.x, point.y, 0, hwnd, None)
        user32.DestroyMenu(menu)

    def remove(self):
        if self.nid is not None and shell32 is not None:
            leitura_auxiliar_segura(
                shell32.Shell_NotifyIconW, False,
                2, ctypes.byref(self.nid))  # NIM_DELETE
            self.nid = None


class ModoFoco(tk.Tk):
    def __init__(self):
        super().__init__()
        self.title(f"Modo Foco v{VERSION}")
        for _ico in (os.path.join(getattr(sys, "_MEIPASS", APP_DIR), "modo_foco.ico"),
                     os.path.join(APP_DIR, "modo_foco.ico")):
            if os.path.exists(_ico):
                try:
                    self.iconbitmap(_ico)
                except Exception:
                    pass
                break
        _icon = os.path.join(APP_DIR, "modo_foco.ico")
        if os.path.exists(_icon):
            self.iconbitmap(_icon)
        style = ttk.Style(self)
        try:
            style.theme_use("clam")
        except Exception:
            pass
        style.configure("TCombobox", foreground="#0d1117",
                        fieldbackground="#ffffff")
        style.map("TCombobox", fieldbackground=[("readonly", "#ffffff")],
                  foreground=[("readonly", "#0d1117")])
        self.geometry("640x720")
        self.minsize(520, 560)
        self._instalacao_pura = (
            not os.path.exists(CONFIG_FILE)
            and not os.path.exists(PROFILES_FILE))
        self.profiles = self.load_profiles()
        self.check_vars = {}
        self.groups = []
        # Textos explicativos que quebram linha com a janela:
        # encolheu, a palavra desce em vez de cortar na lateral.
        self._textos_reativos = []
        self._largura_janela = 640
        self._explicacoes_abertas = set()
        self._controles_explicacoes = {}
        # Assistente e pergunta do atalho moram dentro da janela,
        # um cartao de cada vez: quem chegar com outro aberto
        # espera na fila, sem empilhar.
        self._painel_assistente = None
        self._painel_atalho = None
        self._fila_paineis_internos = []
        # Teste de um clique: cartao de abertura nenhum segura
        # a resposta do gancho nem rouba a apresentacao real.
        # Adiado nao grava versao apresentada; no fim do teste
        # (ou na proxima abertura) o assistente aparece normal.
        self._abertura_adiada_teste = \
            teste_um_clique_adiar_abertura()
        self._assistente_adiado_teste = False
        self._atalho_adiado_teste = False
        self._copias_adiadas_teste = False
        self._pendentes_adiados_teste = False
        self._aviso_pasta_adiado_teste = False
        self._atualizacao_adiada_teste = None
        self._fechar_assistente_sem_gravar = None
        self._fechar_atalho_sem_responder = None
        self.build_ui()
        if ARQUIVOS_MIGRADOS:
            self.write_log(
                "Perfis e configurações agora ficam na pasta de "
                f"dados do usuário do Windows ({DATA_DIR}). As "
                "cópias antigas ficaram na pasta do aplicativo "
                "como reserva; pode apagar quando conferir que "
                "está tudo aqui.")
        if AVISO_PASTA_DADOS:
            self.write_log(AVISO_PASTA_DADOS)
            if self._abertura_adiada_teste:
                self._aviso_pasta_adiado_teste = True
            else:
                self.after(400, lambda: messagebox.showwarning(
                    "Modo Foco", AVISO_PASTA_DADOS))
        self.bind("<Configure>", self._ajustar_textos_reativos,
                  add="+")
        self.refresh()
        self.update_ram()
        self.auto_refresh()
        self._copias_antigas_pendentes = False
        self._popup_copias_aberto = False
        self._retomar_foco_ativo()
        # Assistente primeiro, pergunta do atalho depois: os dois
        # dentro da janela, um de cada vez, sem empilhar.
        self.after(900, self._assistente_inicial_se_preciso)
        self.after(1400, self.offer_desktop_shortcut)
        # Pop-up das copias antigas depois, um de cada vez: abrir
        # o aplicativo nao vira fila de janelinhas.
        self.after(1900, self._oferecer_limpeza_copias_antigas)
        threading.Thread(target=self.check_update, daemon=True).start()
        # Com o aplicativo aberto tambem confere, a cada 30 minutos:
        # lancou versao nova, a caixinha aparece na hora, sem reabrir.
        self._last_update_check = time.time()
        self.after(60 * 1000, self._periodic_update_check)
        self.after(30 * 1000, self._apply_priority_profile)
        self.tray_events = queue.Queue()
        self.tray_state = {"active": bool(getattr(self, "focus_active", False))}
        self.tray = None
        self.bind("<Unmap>", self._on_minimize)
        self.protocol("WM_DELETE_WINDOW", self._on_close)
        self._games_seen = set()
        threading.Thread(target=self._hotkey_worker, daemon=True).start()
        self.after(300, self._poll_tray)
        self.valvula = ValvulaEscape(
            valvula_ligada(getattr(self, "config", {})),
            valvula_cpu_percent(getattr(self, "config", {})))
        self._processos_vistos = None
        self._oferta_vinculo_aberta = False
        # Aviso nao grave da valvula espera sair do jogo: ao abrir
        # de novo ele aparece, sem ter roubado foco na partida.
        self.after(2000, self._mostrar_pendentes_valvula)
        # Gancho do teste real da valvula: so acorda com o
        # arquivo de teste ao lado do aplicativo (ver bloco
        # TESTE_VALVULA_*). Sem ele, este poll so confere que o
        # arquivo nao existe e nao faz mais nada.
        self.after(100, self._poll_gancho_teste_valvula)

    def _estado_teste_valvula(self):
        config = getattr(self, "config", {}) or {}
        return {
            "foco_ativo": bool(getattr(self, "focus_active", False)),
            "limitador_cpu_ligado": bool(
                config.get("limitador_cpu_ligado", False)),
            "prioridade_disco_ligada": bool(
                config.get("prioridade_disco_ligada", False)),
            "valvula_escape_ligada": valvula_ligada(config),
            "registro_total": len(
                config.get("valvula_registro") or []),
            "pendentes_total": len(
                config.get("valvula_pendentes") or []),
            "ignorados_total": sum(
                getattr(getattr(self, "valvula", None),
                        "_ignorados", {}).values()),
            "afinidade_ligada": bool(
                config.get("afinidade_ligada", False)),
            "afinidade_nucleos_fundo": config.get(
                "afinidade_nucleos_fundo"),
            "limitador_cpu_percent": config.get(
                "limitador_cpu_percent"),
            "limitador_cpu_gatilho_seg": config.get(
                "limitador_cpu_gatilho_seg"),
            "perfil_atual": self._nome_perfil_atual()
            if hasattr(self, "profile_var") else None,
            "teste_um_clique_ativo": bool(getattr(
                self, "_teste_um_clique_ativo", False)),
            "assistente_aberto": bool(getattr(
                self, "_painel_assistente", None)),
            "atalho_aberto": bool(getattr(
                self, "_painel_atalho", None)),
            "cartoes_abertura_adiados_teste": bool(getattr(
                self, "_abertura_adiada_teste", False)),
            "assistente_adiado_teste": bool(getattr(
                self, "_assistente_adiado_teste", False)),
        }

    def _adiar_cartoes_abertura_teste(self):
        """Teste de um clique mandou: cartao de abertura sai da
        frente sem responder por ninguem e sem gravar versao
        apresentada. O assistente volta no fim do teste, ou na
        proxima abertura se o teste parar no meio."""
        ja_adiado = getattr(self, "_abertura_adiada_teste", False)
        self._abertura_adiada_teste = True
        self._fila_paineis_internos = []
        if getattr(self, "_painel_assistente", None) is not None:
            self._assistente_adiado_teste = True
            fechar = getattr(
                self, "_fechar_assistente_sem_gravar", None)
            if fechar is not None:
                fechar()
            elif self._painel_assistente is not None:
                self._painel_assistente.destroy()
                self._painel_assistente = None
                self._assistente_aberto = False
        if getattr(self, "_painel_atalho", None) is not None:
            self._atalho_adiado_teste = True
            fechar = getattr(
                self, "_fechar_atalho_sem_responder", None)
            if fechar is not None:
                fechar()
            elif self._painel_atalho is not None:
                self._painel_atalho.destroy()
                self._painel_atalho = None
        if not ja_adiado:
            self.write_log(
                "Teste de um clique: assistente e cartoes de "
                "abertura adiados nesta abertura, sem gravar "
                "versao apresentada.")

    def _liberar_cartoes_abertura_teste(self):
        """Fim do teste: o que foi adiado aparece normal, na
        mesma ordem de uma abertura comum."""
        if not getattr(self, "_abertura_adiada_teste", False):
            return
        self._abertura_adiada_teste = False
        if getattr(self, "_aviso_pasta_adiado_teste", False):
            self._aviso_pasta_adiado_teste = False
            if AVISO_PASTA_DADOS:
                self.after(400, lambda: messagebox.showwarning(
                    "Modo Foco", AVISO_PASTA_DADOS))
        if getattr(self, "_assistente_adiado_teste", False):
            self._assistente_adiado_teste = False
            self.after(600, self._assistente_inicial_se_preciso)
        if getattr(self, "_atalho_adiado_teste", False):
            self._atalho_adiado_teste = False
            self.after(1100, self.offer_desktop_shortcut)
        if getattr(self, "_copias_adiadas_teste", False):
            self._copias_adiadas_teste = False
            self.after(1600, self._oferecer_limpeza_copias_antigas)
        if getattr(self, "_pendentes_adiados_teste", False):
            self._pendentes_adiados_teste = False
            self.after(2000, self._mostrar_pendentes_valvula)
        atualizacao = getattr(
            self, "_atualizacao_adiada_teste", None)
        if atualizacao:
            self._atualizacao_adiada_teste = None
            self.after(2200, self.offer_update, *atualizacao)
        self.after(800, self._proxima_oferta_vinculo)

    def _responder_teste_valvula(self, nonce, acao, evento=None,
                                 erro=None):
        resposta = {"nonce": nonce, "acao": acao,
                    "estado": self._estado_teste_valvula(),
                    "evento": evento, "erro": erro}
        destino = os.path.join(DATA_DIR, TESTE_VALVULA_RESPOSTA)
        try:
            with open(destino + ".tmp", "w",
                      encoding="utf-8") as fh:
                json.dump(resposta, fh, ensure_ascii=False)
            os.replace(destino + ".tmp", destino)
        except OSError:
            pass

    def _poll_gancho_teste_valvula(self):
        try:
            if gancho_teste_valvula_ativo(APP_DIR):
                caminho = os.path.join(
                    DATA_DIR, TESTE_VALVULA_COMANDO)
                if os.path.exists(caminho):
                    dados = None
                    try:
                        with open(caminho, encoding="utf-8") as fh:
                            dados = json.load(fh)
                    except (OSError, ValueError):
                        dados = None
                    try:
                        os.remove(caminho)  # uso unico
                    except OSError:
                        pass
                    acao = validar_comando_teste_valvula(
                        dados, time.time())
                    if acao is not None:
                        self._executar_teste_valvula(acao, dados)
        except Exception:
            pass  # gancho de teste nunca derruba o aplicativo
        self.after(700, self._poll_gancho_teste_valvula)

    def _executar_teste_valvula(self, acao, dados):
        """Provocacao real e controlada, so pelo arquivo de
        teste: o erro entra na valvula de verdade deste
        aplicativo aberto. Ignorado nao desliga nada; na decima
        vez do mesmo problema quem desliga e o
        _acionar_valvula de sempre, na frente do usuario."""
        nonce = dados.get("nonce", "")
        if dados.get("um_clique") is True:
            # Mesmo com o aplicativo ja aberto e o assistente na
            # tela, o teste de um clique nao espera clique de
            # ninguem: adia os cartoes e responde na hora.
            self._adiar_cartoes_abertura_teste()
        if acao == "preparar_teste":
            self._teste_preparar(nonce)
            return
        if acao == "religar_teste":
            self._teste_religar(nonce)
            return
        if acao == "desativar_teste":
            if getattr(self, "focus_active", False):
                self.restore()
            self._responder_teste_valvula(nonce, acao)
            return
        if acao == "restaurar_tudo":
            erro = self._teste_restaurar_tudo(dados)
            self._responder_teste_valvula(nonce, acao, erro=erro)
            if erro is None and \
                    dados.get("liberar_abertura") is True:
                # So a restauracao final libera: restaurar
                # pendencia no comeco nao pode jogar o
                # assistente na frente do teste de novo.
                self.after(
                    300, self._liberar_cartoes_abertura_teste)
            return
        if acao == "estado":
            self._responder_teste_valvula(nonce, acao)
            return
        if acao == "restaurar_config":
            limpo = restaurar_config_teste_valido(dados)
            if limpo is None:
                self._responder_teste_valvula(
                    nonce, acao, erro="payload recusado")
                return
            self.config.update(limpo["config"])
            self.config["valvula_registro"] = limpo["registro"]
            self.config["valvula_pendentes"] = limpo["pendentes"]
            if hasattr(self, "cpu_on_var"):
                self.cpu_on_var.set(
                    limpo["config"]["limitador_cpu_ligado"])
            if hasattr(self, "disco_var"):
                self.disco_var.set(
                    limpo["config"]["prioridade_disco_ligada"])
            if hasattr(self, "valvula_var"):
                self.valvula_var.set(
                    limpo["config"]["valvula_escape_ligada"])
            if hasattr(self, "valvula"):
                self.valvula.ligada = \
                    limpo["config"]["valvula_escape_ligada"]
                # Restaurar encerra o teste: conta de ignorados
                # zerada, para provocacao de teste nao desligar
                # nada depois, no uso normal.
                self.valvula._ignorados = {}
                self.valvula._erros = {}
                self.valvula._renascimentos = {}
                self.valvula._cpu_ciclo_inicio = None
                self.valvula._cpu_amostras = 0
                self.valvula._cpu_acima = 0
                self.valvula._cpu_ultima_amostra = None
            self._salvar_config_arquivo()
            self._atualizar_aba_valvula()
            self.write_log(
                "Teste real da válvula: configuração de antes "
                "restaurada pelo arquivo de teste.")
            self._responder_teste_valvula(nonce, acao)
            return
        evento = None
        if acao in ("erro_limitador", "erro_vigilancia"):
            parte = ("limitador" if acao == "erro_limitador"
                     else "vigilancia")
            chave = f"teste-real-{parte}"
            for _ in range(VALVULA_ERROS_LIMITE):
                evento = self.valvula.registrar_erro(
                    chave, time.time(), impede_vigilancia=True,
                    parte=parte) or evento
        elif acao == "fechamento_fora":
            evento = self.valvula.conferir_fechamento(
                "jogo-desconhecido-teste.exe")
        elif acao == "cpu_propria":
            # Janela provocada na valvula de verdade: espera de
            # 1 minuto ja vencida e 10 verificacoes acima do
            # limite, uma por segundo. Quem conta, decide e
            # desliga e o produto; o peso e que e injetado,
            # declarado no arquivo de teste.
            limite = valvula_cpu_percent(
                getattr(self, "config", {}))
            base = time.time()
            self.valvula._cpu_ciclo_inicio = \
                base - VALVULA_CPU_ESPERA_SEG
            self.valvula._cpu_amostras = 0
            self.valvula._cpu_acima = 0
            self.valvula._cpu_ultima_amostra = None
            for segundo in range(VALVULA_CPU_ACIMA_LIMITE):
                evento = self.valvula.registrar_cpu_propria(
                    limite + 5.0, base + segundo, limite) or evento
        if evento is None:
            self._responder_teste_valvula(
                nonce, acao,
                erro="válvula não disparou (desligada?)")
            return
        self.write_log(
            "Teste real da válvula: provocação aceita pelo "
            f"arquivo de teste ({acao}).")
        # Quem age e o _acionar_valvula de sempre: ignorado nao
        # desliga nada e o aviso espera na telinha; o evento
        # final desliga a parte com problema, sem pop-up.
        self._acionar_valvula(evento)
        self._responder_teste_valvula(nonce, acao, evento=evento)

    # ------------------------------------------------------
    # Teste de um clique (teste-tudo-um-clique.pyw)
    # ------------------------------------------------------
    def _teste_snapshot_atual(self):
        config = getattr(self, "config", {}) or {}
        return {
            "config_antes": {
                chave: config.get(chave)
                for chave in (TESTE_CONFIG_BOOL
                              + TESTE_CONFIG_NUM
                              + TESTE_CONFIG_TEXTO)},
            "registro_antes": list(
                config.get("valvula_registro") or [])[-50:],
            "pendentes_antes": list(
                config.get("valvula_pendentes") or [])[-10:],
            "perfil_antes": self._nome_perfil_atual(),
        }

    def _teste_sincronizar_vars(self):
        config = self.config
        pares = (("cpu_on_var", "limitador_cpu_ligado"),
                  ("afinidade_var", "afinidade_ligada"),
                  ("disco_var", "prioridade_disco_ligada"),
                  ("valvula_var", "valvula_escape_ligada"))
        for var, chave in pares:
            if hasattr(self, var):
                getattr(self, var).set(bool(config.get(chave)))
        if hasattr(self, "cpu_cap_var"):
            self.cpu_cap_var.set(
                config.get("limitador_cpu_opcao") or "Um núcleo")
        if hasattr(self, "cpu_custom_var"):
            valor = config.get(
                "limitador_cpu_personalizado_percent")
            if isinstance(valor, (int, float)):
                self.cpu_custom_var.set(formatar_percent(valor))
                self._cpu_custom_last = float(valor)
        if hasattr(self, "cpu_trigger_var"):
            self.cpu_trigger_var.set(str(
                config.get("limitador_cpu_gatilho_seg", 3)))
        if hasattr(self, "afinidade_nucleos_var"):
            self.afinidade_nucleos_var.set(str(
                config.get("afinidade_nucleos_fundo", 2)))
        if hasattr(self, "valvula_cpu_var"):
            self.valvula_cpu_var.set(formatar_percent(
                valvula_cpu_percent(config)))
        if hasattr(self, "valvula"):
            self.valvula.ligada = valvula_ligada(config)
            self.valvula.limite_cpu_percent = \
                valvula_cpu_percent(config)

    def _teste_ativar_seguro(self):
        """Ativa o foco com o perfil temporario que permite
        todo aplicativo conhecido: nada real fecha. Sem
        dialogo de confirmacao porque nao ha nada para
        fechar; se um dia houver, o teste para em vez de
        fechar (conferido antes, aqui)."""
        self.refresh()
        allowed = self.selected_allowed()
        para_fechar = [g for g in self.groups
                       if g["lower"] not in allowed]
        if para_fechar:
            return ("ativacao fecharia aplicativo real: "
                    + ", ".join(g["name"]
                                for g in para_fechar[:5]))
        if getattr(self, "_atualizando", False):
            return "atualizacao baixando; espere terminar"
        self.toggle_btn.configure(state="disabled")
        threading.Thread(target=self._activate_worker,
                         args=(allowed,), daemon=True).start()
        return None

    def _teste_preparar(self, nonce):
        if getattr(self, "focus_active", False):
            self._responder_teste_valvula(
                nonce, "preparar_teste",
                erro="foco ja ativo: desative o foco e clique "
                     "no teste de novo, para ele nao mexer na "
                     "sua sessao")
            return
        if getattr(self, "_teste_um_clique_ativo", False):
            self._responder_teste_valvula(
                nonce, "preparar_teste",
                erro="teste ja em andamento")
            return
        snapshot = self._teste_snapshot_atual()
        self._teste_snapshot = snapshot
        self._teste_um_clique_ativo = True
        # Combinacao de teste, so durante o teste.
        base, _fis, _log = base_teto_cpu()
        self.config.update({
            "valvula_escape_ligada": True,
            "limitador_cpu_ligado": True,
            "limitador_cpu_opcao": CPU_CUSTOM_LABEL,
            "limitador_cpu_percent": 6.2,
            "limitador_cpu_personalizado_percent": 6.2,
            "limitador_cpu_nucleos":
                percent_para_nucleos(6.2, base),
            "limitador_cpu_personalizado":
                percent_para_nucleos(6.2, base),
            "limitador_cpu_gatilho_seg": 0,
            "afinidade_ligada": True,
            "afinidade_nucleos_fundo": 2,
            "prioridade_disco_ligada": True,
            # Nada reabre, oferece ou desativa sozinho no meio
            # do teste: quem manda e o arquivo de teste.
            "reabrir_fechadas": False,
            "restaurar_ao_fechar_jogo": False,
            "ativar_ao_abrir_jogo": False,
        })
        # Perfil temporario so na memoria, nunca salvo.
        self.profiles[TESTE_PERFIL_TEMPORARIO] = sorted(CLOSEABLE)
        self._definir_opcoes_perfil(TESTE_PERFIL_TEMPORARIO)
        self.apply_profile_checks()
        self._teste_sincronizar_vars()
        self._salvar_config_arquivo()
        self._atualizar_aba_valvula()
        self.write_log(
            "Teste de um clique: configuracao de teste aplicada "
            "(valvula, limitador 6,2% espera 0, afinidade 2 "
            "nucleos, disco, perfil temporario que permite "
            "tudo). A de antes volta no fim.")
        erro = self._teste_ativar_seguro()
        resposta = {"snapshot": snapshot}
        if erro:
            self._teste_restaurar_tudo(snapshot)
            self._responder_teste_valvula(
                nonce, "preparar_teste", erro=erro,
                evento=resposta)
            return
        self._responder_teste_valvula(
            nonce, "preparar_teste", evento=resposta)

    def _teste_religar(self, nonce):
        """Entre itens: religa limitador e foco sozinho, sem
        clique do usuario e sem fechar nada real."""
        if not getattr(self, "_teste_um_clique_ativo", False):
            self._responder_teste_valvula(
                nonce, "religar_teste",
                erro="teste nao esta em andamento")
            return
        self.config["limitador_cpu_ligado"] = True
        self.config["afinidade_ligada"] = True
        self.config["prioridade_disco_ligada"] = True
        self.config["valvula_escape_ligada"] = True
        self._teste_sincronizar_vars()
        self._salvar_config_arquivo()
        if getattr(self, "focus_active", False):
            self._responder_teste_valvula(nonce, "religar_teste")
            return
        erro = self._teste_ativar_seguro()
        self._responder_teste_valvula(
            nonce, "religar_teste", erro=erro)

    def _teste_restaurar_tudo(self, snapshot):
        """Devolve configuracao, registro, pendentes e perfil
        exatamente como estavam; perfil temporario some da
        memoria e nunca foi salvo. Foco desligado no fim."""
        limpo = config_teste_um_clique_valida(snapshot)
        if limpo is None:
            return "snapshot recusado"
        if getattr(self, "focus_active", False):
            self.restore()
        for chave, valor in limpo["config"].items():
            if valor is None:
                self.config.pop(chave, None)
            else:
                self.config[chave] = valor
        self.config["valvula_registro"] = limpo["registro"]
        self.config["valvula_pendentes"] = limpo["pendentes"]
        self.profiles.pop(TESTE_PERFIL_TEMPORARIO, None)
        perfil = limpo["perfil"]
        if perfil not in self.profiles:
            perfil = next(iter(self.profiles))
        self._teste_um_clique_ativo = False
        self._teste_snapshot = None
        self._definir_opcoes_perfil(perfil)
        self.apply_profile_checks()
        self._teste_sincronizar_vars()
        if hasattr(self, "valvula"):
            self.valvula._ignorados = {}
            self.valvula._erros = {}
            self.valvula._renascimentos = {}
            self.valvula._cpu_ciclo_inicio = None
            self.valvula._cpu_amostras = 0
            self.valvula._cpu_acima = 0
            self.valvula._cpu_ultima_amostra = None
        self._salvar_config_arquivo()
        self._atualizar_aba_valvula()
        self.write_log(
            "Teste de um clique: configuracao de antes "
            "restaurada, perfil temporario removido.")
        return None

    def _mostrar_nos_ocultos(self):
        self.withdraw()
        if self.tray is None:
            icon = next((c for c in (
                os.path.join(getattr(sys, "_MEIPASS", APP_DIR),
                             "modo_foco.ico"),
                os.path.join(APP_DIR, "modo_foco.ico"))
                if os.path.exists(c)), "")
            self.tray = TrayIcon(self.tray_events, icon,
                                 self.tray_state)

    def _on_minimize(self, _event=None):
        # Padrao novo: minimizar fica na barra de tarefas, como
        # a pessoa ja espera. So some para os icones ocultos se
        # ela ligou essa opcao nas Configuracoes.
        config = getattr(self, "config", None) or self.load_config()
        comportamento = comportamento_janela(config)
        if self.state() == "iconic" and \
                comportamento["minimizar_ocultos"]:
            self._mostrar_nos_ocultos()

    def _on_close(self):
        # Fechar no X vai para os icones ocultos e continua
        # rodando (padrao novo): o foco, a vigilancia e o
        # limitador nao param porque a janela fechou. Sair de
        # verdade e pelo menu do icone, em Fechar. Quem desligar
        # a opcao nas Configuracoes volta ao fechar de verdade.
        config = getattr(self, "config", None) or self.load_config()
        if comportamento_janela(config)["fechar_ocultos"]:
            self._mostrar_nos_ocultos()
            return
        self._sair_de_verdade()

    def _hotkey_worker(self):
        # Atalho global Ctrl+Alt+F: liga/desliga o foco de qualquer
        # lugar, sem abrir a janela.
        if user32 is None:
            return
        if not user32.RegisterHotKey(None, 1, 0x0002 | 0x0001, 0x46):
            return
        msg = wt.MSG()
        while user32.GetMessageW(ctypes.byref(msg), None, 0, 0) > 0:
            if msg.message == 0x0312:  # WM_HOTKEY
                self.tray_events.put("toggle")

    def _sair_de_verdade(self):
        # Sair com foco ativo sem restaurar deixava energia,
        # barra e prioridade mexidas: pergunta antes.
        if getattr(self, "focus_active", False):
            if not messagebox.askyesno(
                    "Modo Foco",
                    "O foco está ativo. Desativar o foco, "
                    "restaurando tudo, e sair?"):
                return False
            self.restore()
        if self.tray is not None:
            self.tray.remove()
            self.tray = None
        self.destroy()
        return True

    def _poll_tray(self):
        # Segunda instancia (atalho clicado com a janela nos
        # icones ocultos) deixa um sinal; quem ja esta aberto
        # mostra a janela em vez de nada acontecer.
        sinal = os.path.join(DATA_DIR, "mostrar-janela.txt")
        try:
            if os.path.exists(sinal):
                os.remove(sinal)
                self.deiconify()
                self.lift()
                self.focus_force()
        except OSError:
            pass
        try:
            while True:
                event = self.tray_events.get_nowait()
                if event in ("open", "config"):
                    self.deiconify()
                    self.lift()
                    self.focus_force()
                    if event == "config":
                        self.notebook.select(self.config_tab)
                elif event == "toggle":
                    # Atalho global e menu alternam sem abrir a
                    # janela na cara do jogo.
                    self.toggle_focus()
                elif event == "exit":
                    if self._sair_de_verdade():
                        return
        except queue.Empty:
            pass
        self.after(300, self._poll_tray)

    def _apply_priority_profile(self):
        # Perfil de Prioridade reaplicado a cada 30 segundos SO
        # durante o foco: pega aplicativo que abriu depois, sem
        # brigar a cada 4 segundos com ajuste manual feito no
        # Gerenciador de Tarefas. Sem foco, nada e reaplicado:
        # prioridade salva nao manda no PC o dia todo. O botao
        # Aplicar prioridade continua manual, quando a pessoa
        # clica.
        if not getattr(self, "focus_active", False):
            self.after(30 * 1000, self._apply_priority_profile)
            return
        try:
            sessao = getattr(self, "_prioridade_sessao", None)
            if sessao is None:
                niveis = linked_levels(
                    self.priority_data, self._nome_perfil_atual())
            elif sessao:
                niveis = self.priority_data["profiles"].get(
                    sessao, {})
            else:
                niveis = {}
            for lower, level in niveis.items():
                row = self.prio_rows.get(lower)
                if row:
                    for pid in row[2]:
                        set_priority(pid, PRIORITY_LEVELS[level])
        except Exception:
            pass
        self.after(30 * 1000, self._apply_priority_profile)

    def _periodic_update_check(self):
        config = getattr(self, "config", None) or self.load_config()
        minutos = update_interval_minutes(config)
        if (config.get("perguntar_atualizacao_aberto", True)
                and not getattr(self, "focus_active", False)
                and update_due(
                    getattr(self, "_last_update_check", 0),
                    time.time(), minutos)):
            self._last_update_check = time.time()
            threading.Thread(target=self.check_update, args=(True,),
                             daemon=True).start()
        self.after(60 * 1000, self._periodic_update_check)

    def check_update(self, periodic=False):
        # Confere a ultima release no GitHub. Atualizar troca so os
        # arquivos do aplicativo: perfis e configuracoes moram na
        # pasta de dados do usuario, fora da pasta do aplicativo,
        # entao ninguem perde as listas que fez.
        try:
            import urllib.request
            req = urllib.request.Request(
                UPDATE_API, headers={"User-Agent": "ModoFoco"})
            with urllib.request.urlopen(req, timeout=10) as resp:
                data = json.load(resp)
            # "latest" do GitHub e a criada por ultimo, nao a maior versao:
            # compara todas e fica com a maior.
            rel = max(data, key=lambda r: version_parts(r.get("tag_name", "")),
                      default={})
            latest = str(rel.get("tag_name", "")).lstrip("v")
            assets = rel.get("assets", [])
            url = next((a["browser_download_url"] for a in assets
                        if a.get("name", "").lower().endswith(".zip")), None)
            if not url:
                url = next((a["browser_download_url"] for a in assets
                            if a.get("name", "").lower().endswith(".exe")), None)
            if not latest or not url:
                return
            if version_parts(latest) <= version_parts(VERSION):
                return
            self.after(0, self.offer_update, latest, url, periodic)
        except Exception:
            # API do GitHub limita consultas por hora e o pop-up some.
            # Plano B sem API: o endereco latest redireciona para a tag.
            try:
                import urllib.request
                req = urllib.request.Request(
                    "https://github.com/developer-freitas/Modo-Foco/releases/latest",
                    headers={"User-Agent": "ModoFoco"})
                with urllib.request.urlopen(req, timeout=10) as resp:
                    final = resp.geturl()
                latest = final.rstrip("/").rsplit("/", 1)[-1].lstrip("v")
                if latest and version_parts(latest) > version_parts(VERSION):
                    url = ("https://github.com/developer-freitas/Modo-Foco/"
                           f"releases/download/v{latest}/ModoFoco.zip")
                    self.after(0, self.offer_update, latest, url, periodic)
            except Exception:
                pass

    def offer_update(self, latest, url, periodic=False):
        if getattr(self, "_abertura_adiada_teste", False) or \
                getattr(self, "_teste_um_clique_ativo", False):
            self._atualizacao_adiada_teste = (
                latest, url, periodic)
            return
        if getattr(self, "focus_active", False) or \
                self._painel_interno_aberto():
            # Atualizacao nunca rouba a tela no meio do jogo nem
            # empilha sobre assistente ou pergunta do atalho:
            # espera e oferece depois, com o foco desligado.
            self.after(60 * 1000, self.offer_update,
                       latest, url, periodic)
            return
        # Abrindo: sempre pergunta, sem "nao perguntar mais".
        # Ja aberto: a caixinha ganha "Nao perguntar mais desta
        # versao", e a escolha fica salva nas configuracoes,
        # persistindo entre aberturas e atualizacoes. So volta a
        # perguntar quando sair versao mais nova que a silenciada.
        config = getattr(self, "config", None) or self.load_config()
        self.config = config
        if periodic and update_silenced(config, latest):
            return
        if not periodic:
            if not messagebox.askyesno(
                    "Modo Foco",
                    f"Saiu a versao {latest} do Modo Foco (a sua e a {VERSION}).\n"
                    "Atualizar agora? Seus perfis ficam como estao."):
                return
        else:
            dialog = tk.Toplevel(self)
            dialog.title("Modo Foco")
            dialog.configure(bg="#0d1117")
            dialog.resizable(False, False)
            dialog.transient(self)
            dialog.grab_set()
            ttk.Label(dialog, padding=(16, 14), justify="center",
                      text=f"Saiu a versão {latest} do Modo Foco "
                           f"(a sua é a {VERSION}).\n"
                           "Atualizar agora? Seus perfis ficam como estão."
                      ).pack()
            result = {"value": "nao"}
            def choose(value):
                result["value"] = value
                dialog.destroy()
            row = ttk.Frame(dialog)
            row.pack(pady=(0, 14))
            ttk.Button(row, text="Sim", command=lambda: choose("sim")).pack(
                side="left", padx=4)
            ttk.Button(row, text="Não", command=lambda: choose("nao")).pack(
                side="left", padx=4)
            ttk.Button(row, text="Não perguntar mais desta versão",
                       command=lambda: choose("silencio")).pack(side="left", padx=4)
            dialog.protocol("WM_DELETE_WINDOW", lambda: choose("nao"))
            self.wait_window(dialog)
            if result["value"] == "silencio":
                self.config["atualizacao_silenciada_ate"] = latest
                try:
                    with open(CONFIG_FILE, "w", encoding="utf-8") as fh:
                        json.dump(self.config, fh, ensure_ascii=False,
                                  indent=2)
                except OSError:
                    pass
                return
            if result["value"] != "sim":
                return
        threading.Thread(target=self.do_update, args=(url,),
                         daemon=True).start()

    def do_update(self, url):
        # Pacote novo e so o executavel visivel (o lancador, com
        # o aplicativo dentro dele). Ao reabrir, ele monta as
        # pecas novas na pasta de dados e limpa as antigas;
        # perfis e configuracoes nao sao tocados.
        self._atualizando = True
        try:
            import tempfile
            import urllib.request
            import zipfile
            self.after(0, self.write_log, "Baixando atualizacao...")
            fd, pacote = tempfile.mkstemp(suffix=".zip", prefix="ModoFoco-")
            os.close(fd)
            req = urllib.request.Request(url, headers={"User-Agent": "ModoFoco"})
            with urllib.request.urlopen(req, timeout=180) as resp, \
                    open(pacote, "wb") as fh:
                while True:
                    chunk = resp.read(1 << 16)
                    if not chunk:
                        break
                    fh.write(chunk)
            destino = tempfile.mkdtemp(prefix="ModoFoco-novo-")
            with zipfile.ZipFile(pacote) as zf:
                zf.extractall(destino)
            origem = destino
            for raiz, _dirs, arquivos in os.walk(destino):
                if "ModoFoco.exe" in arquivos:
                    origem = raiz
                    break
            current = EXECUTAVEL_VISIVEL or os.path.join(
                APP_DIR, "ModoFoco.exe")
            bat = os.path.join(tempfile.gettempdir(), "modofoco-atualizar.bat")
            with open(bat, "w", encoding="ascii") as fh:
                fh.write("@echo off\r\n"
                         "timeout /t 3 /nobreak >nul\r\n"
                         ":tentar\r\n"
                         f'xcopy /e /y /q "{origem}\\*" "{APP_DIR}\\" >nul 2>nul\r\n'
                         "if errorlevel 1 (\r\n"
                         "timeout /t 2 /nobreak >nul\r\n"
                         "goto tentar\r\n"
                         ")\r\n"
                         # Versao antiga em pasta deixava _internal
                         # do lado do executavel. O pacote novo e
                         # so o executavel visivel e as pecas moram
                         # na pasta de dados: o _internal antigo da
                         # pasta visivel sai, perfil nao e tocado.
                         f'rmdir /s /q "{APP_DIR}\\_internal" >nul 2>nul\r\n' 
                         "timeout /t 2 /nobreak >nul\r\n"
                         f'start "" "{current}"\r\n'
                         f'rmdir /s /q "{destino}"\r\n'
                         f'del "{pacote}"\r\n'
                         'del "%~f0"\r\n')
            subprocess.Popen(["cmd", "/c", bat],
                             creationflags=0x08000000)
            self.after(0, self.destroy)
        except Exception:
            self._atualizando = False
            self.after(0, self.write_log,
                       "Atualizacao falhou. Tente baixar pelo site.")

    def write_shortcut(self, shortcut, target, arguments):
        script = (
            "$sh = New-Object -ComObject WScript.Shell; "
            "$s = $sh.CreateShortcut($env:MF_LNK); "
            "$old = $s.TargetPath + ' ' + $s.Arguments; "
            "$s.TargetPath = $env:MF_TARGET; $s.Arguments = $env:MF_ARGS; "
            "$s.WorkingDirectory = $env:MF_DIR; $s.Save(); "
            "Write-Output $old"
        )
        env = dict(os.environ, MF_LNK=shortcut, MF_TARGET=target,
                   MF_ARGS=arguments, MF_DIR=APP_DIR)
        result = subprocess.run(
            ["powershell", "-NoProfile", "-Command", script], env=env,
            capture_output=True, text=True,
            creationflags=0x08000000, timeout=20)
        return result.stdout.strip()

    def offer_desktop_shortcut(self):
        if getattr(self, "_abertura_adiada_teste", False):
            self._atalho_adiado_teste = True
            return
        # Atalho existente apontando para versao antiga (codigo .pyw ou
        # executavel em outra pasta) e corrigido para este executavel.
        # Vale para Area de Trabalho e atalho fixado na barra de tarefas.
        desktop = os.path.join(os.path.expanduser("~"), "Desktop")
        try:
            import winreg
            with winreg.OpenKey(
                    winreg.HKEY_CURRENT_USER,
                    r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders") as key:
                desktop = winreg.QueryValueEx(key, "Desktop")[0]
        except Exception:
            pass
        shortcut = os.path.join(desktop, "Modo Foco.lnk")
        pinned = os.path.join(
            os.environ.get("APPDATA", ""), "Microsoft", "Internet Explorer",
            "Quick Launch", "User Pinned", "TaskBar", "Modo Foco.lnk")
        # Toda abertura confere: se nao tem atalho, pergunta. Quem
        # escolheu "Nao perguntar novamente" nao e incomodado mais.
        if getattr(sys, "frozen", False):
            for path in (shortcut, pinned):
                if os.path.exists(path):
                    try:
                        old = self.write_shortcut(
                            path, EXECUTAVEL_VISIVEL, "")
                        if old and os.path.abspath(
                                EXECUTAVEL_VISIVEL) not in old:
                            self.write_log(
                                "Atalho antigo corrigido para esta versao.")
                    except Exception:
                        pass
        if os.path.exists(shortcut) or os.path.exists(pinned):
            return
        config = getattr(self, "config", None) or self.load_config()
        if config.get("nao_perguntar_atalho"):
            return
        self.ask_shortcut(
            lambda resposta: self._resposta_atalho(
                resposta, config, shortcut))

    def _resposta_atalho(self, resposta, config, shortcut):
        if resposta == "nunca":
            config["nao_perguntar_atalho"] = True
            self.config = config
            try:
                with open(CONFIG_FILE, "w", encoding="utf-8") as fh:
                    json.dump(config, fh, ensure_ascii=False, indent=2)
            except OSError:
                pass
            return
        if resposta != "sim":
            return
        if getattr(sys, "frozen", False):
            target, arguments = EXECUTAVEL_VISIVEL, ""
        else:
            target = sys.executable.replace("python.exe", "pythonw.exe")
            arguments = f'"{os.path.abspath(__file__)}"'
        try:
            self.write_shortcut(shortcut, target, arguments)
            if os.path.exists(shortcut):
                self.write_log("Atalho criado na Area de Trabalho.")
        except Exception:
            pass

    def _painel_interno_aberto(self):
        return bool(getattr(self, "_painel_assistente", None)
                    or getattr(self, "_painel_atalho", None))

    def _proximo_painel_interno(self):
        fila = getattr(self, "_fila_paineis_internos", [])
        if fila and not self._painel_interno_aberto():
            self.after(60, fila.pop(0))

    def ask_shortcut(self, ao_responder):
        """Pergunta do atalho dentro da propria janela, igual ao
        assistente: cartao sobre as abas, aplicativo visivel ao
        redor, nada de janela separada fria. Sim, Nao e Nao
        perguntar novamente, comportamento igual ao de antes;
        so mudou onde aparece. Se o assistente estiver aberto,
        espera na fila e aparece quando ele fechar."""
        if getattr(self, "_abertura_adiada_teste", False):
            self._atalho_adiado_teste = True
            return
        if getattr(self, "_painel_atalho", None) is not None:
            return
        if getattr(self, "_painel_assistente", None) is not None:
            self._fila_paineis_internos.append(
                lambda: self.ask_shortcut(ao_responder))
            return
        fundo = "#161b22"
        painel = tk.Frame(
            self, bg=fundo, bd=0, highlightthickness=2,
            highlightbackground="#58a6ff",
            highlightcolor="#58a6ff")
        self._painel_atalho = painel
        painel.place(relx=0.5, rely=0.985, anchor="s",
                     relwidth=0.9)
        painel.lift()
        tk.Label(painel, text="Um atalho para abrir rapidinho?",
                 bg=fundo, fg="#58a6ff",
                 font=("Segoe UI", 10, "bold")).pack(
                     anchor="w", padx=18, pady=(14, 0))
        pergunta = tk.Label(
            painel, bg=fundo, fg="#e6edf3", justify="left",
            wraplength=420, font=("Segoe UI", 12),
            text="Quer criar um atalho do Modo Foco na "
                 "Área de Trabalho?")
        pergunta.pack(anchor="w", fill="x", padx=18, pady=(6, 0))

        def ajustar_texto(event=None):
            largura = painel.winfo_width()
            if largura > 80:
                pergunta.configure(wraplength=largura - 36)

        painel.bind("<Configure>", ajustar_texto)
        estado = {"respondido": False}

        def choose(value):
            if estado["respondido"]:
                return
            estado["respondido"] = True
            self._painel_atalho = None
            self._fechar_atalho_sem_responder = None
            painel.destroy()
            ao_responder(value)
            self._proximo_painel_interno()

        def fechar_sem_responder():
            # Teste de um clique adiou a pergunta: nao vale
            # como Sim, Nao nem Nao perguntar novamente.
            if estado["respondido"]:
                return
            estado["respondido"] = True
            self._painel_atalho = None
            self._fechar_atalho_sem_responder = None
            painel.destroy()

        self._fechar_atalho_sem_responder = fechar_sem_responder

        botoes = tk.Frame(painel, bg=fundo)
        botoes.pack(fill="x", padx=18, pady=(12, 16))

        def botao(texto, valor, destaque=False):
            return tk.Button(
                botoes, text=texto,
                command=lambda: choose(valor),
                bg="#1f6feb" if destaque else "#21262d",
                fg="white" if destaque else "#e6edf3",
                activebackground="#388bfd" if destaque else "#30363d",
                activeforeground="white",
                font=("Segoe UI", 10,
                      "bold" if destaque else "normal"),
                relief="flat", bd=0, padx=12, pady=6,
                cursor="hand2")

        sim = botao("Sim", "sim", destaque=True)
        sim.pack(side="left", padx=(0, 6))
        nao = botao("Não", "nao")
        nao.pack(side="left", padx=6)
        nunca = botao("Não perguntar novamente", "nunca")
        nunca.pack(side="right", padx=(6, 0))
        for widget in (painel, sim, nao, nunca):
            widget.bind("<Escape>", lambda _e: choose("nao"))
        ajustar_texto()
        sim.focus_set()

    def _salvar_config_direto(self):
        """Grava a configuracao atual sem passar pelos controles
        da aba: usado pelas escolhas de pop-up, que nao podem
        depender de a aba Configuracoes ter sido montada."""
        try:
            with open(CONFIG_FILE, "w", encoding="utf-8") as fh:
                json.dump(self.config, fh, ensure_ascii=False,
                          indent=2)
            return True
        except OSError:
            return False

    def _oferecer_limpeza_copias_antigas(self, manual=False):
        """Pop-up da migracao: copias antigas na pasta do
        aplicativo, depois que os dados ja moram no lugar novo.

        So aparece com copia antiga E dado novo conferido, nunca
        durante o foco (adiado para desativar ou proxima
        abertura, para nao roubar a tela no meio do jogo) e nunca
        empilhado em outro pop-up. Manter lembra a escolha daquelas
        copias; limpar depois continua possivel em Configuracoes,
        pelo botao que chama isto com manual=True."""
        if not manual and getattr(
                self, "_abertura_adiada_teste", False):
            self._copias_adiadas_teste = True
            return
        if getattr(self, "_popup_copias_aberto", False):
            return
        config = getattr(self, "config", None) or self.load_config()
        self.config = config
        foco_ativo = bool(getattr(self, "focus_active", False))
        nomes = copias_antigas_para_limpar(
            APP_DIR, pasta_dados_usuario(), pasta_escolhida=DATA_DIR,
            foco_ativo=foco_ativo)
        if foco_ativo:
            if nomes:
                self._copias_antigas_pendentes = True
            if manual:
                messagebox.showinfo(
                    "Modo Foco",
                    "O foco está ativo, então não vou mexer nisso "
                    "agora. Desative o foco e tente de novo; seus "
                    "perfis já estão no lugar novo.")
            return
        if not nomes:
            if manual:
                messagebox.showinfo(
                    "Modo Foco",
                    "Nenhuma cópia antiga na pasta do aplicativo. "
                    "A pasta já está limpa e seus perfis moram na "
                    "pasta de dados do usuário do Windows.")
            return
        assinaturas = assinaturas_copias_antigas(APP_DIR, nomes)
        if not manual and not deve_perguntar_copias_antigas(
                config, assinaturas):
            return
        if not manual and (self.grab_current() is not None
                           or self._painel_interno_aberto()
                           or not self.winfo_viewable()):
            # Outro pop-up na frente ou janela escondida: espera
            # um pouco em vez de empilhar janela ou roubar foco.
            self.after(1000, self._oferecer_limpeza_copias_antigas)
            return
        escolha = self._perguntar_copias_antigas(nomes)
        if escolha != "excluir":
            # Manter por enquanto, fechar no X ou Esc: lembra
            # daquelas copias e nao pergunta de novo a cada
            # abertura. Copia nova ou alterada pergunta de novo.
            config["copias_antigas_mantidas"] = assinaturas
            self._salvar_config_direto()
            self.write_log(
                "Cópias antigas mantidas na pasta do aplicativo, "
                "como você escolheu. Dá para limpar depois em "
                "Configurações, em Cópias antigas na pasta.")
            return
        excluidos, _ficaram, erro = excluir_copias_antigas(
            APP_DIR, pasta_dados_usuario(), nomes,
            pasta_escolhida=DATA_DIR,
            foco_ativo=bool(getattr(self, "focus_active", False)))
        if erro:
            self.write_log(erro)
            messagebox.showwarning("Modo Foco", erro)
            return
        if excluidos:
            config.pop("copias_antigas_mantidas", None)
            self._salvar_config_direto()
            self.write_log(
                "Cópias antigas foram para a Lixeira: "
                + ", ".join(excluidos)
                + ". Perfis e configurações continuam na pasta "
                "de dados do usuário do Windows.")
            messagebox.showinfo(
                "Modo Foco",
                "Pronto: as cópias antigas foram para a Lixeira "
                "e a pasta do aplicativo ficou limpa.\n\n"
                "Seus perfis continuam como estavam, no lugar "
                "novo. Se mudar de ideia, dá para recuperar da "
                "Lixeira.")

    def _perguntar_copias_antigas(self, nomes):
        """Janelinha da migracao, curta e em linguagem de gente:
        explica a casa nova, lista o que ficou para tras e deixa
        a escolha com a pessoa. Nada e excluido sem o clique."""
        dialog = tk.Toplevel(self)
        dialog.title("Modo Foco")
        dialog.configure(bg="#0d1117")
        dialog.resizable(False, False)
        dialog.transient(self)
        dialog.grab_set()
        self._popup_copias_aberto = True
        try:
            ttk.Label(
                dialog, padding=(18, 16, 18, 4),
                text="Seus perfis mudaram de casa",
                font=("Segoe UI", 14, "bold"),
                foreground="#58a6ff").pack(anchor="w")
            amigaveis = ", ".join(
                NOMES_DADOS_AMIGAVEIS.get(nome, nome)
                for nome in nomes)
            ttk.Label(
                dialog, padding=(18, 2, 18, 4), wraplength=420,
                justify="left",
                text="Perfis e configurações agora moram na pasta "
                     "de dados do usuário do Windows. Atualizar o "
                     "Modo Foco não apaga mais perfil nenhum.\n\n"
                     "Na pasta do aplicativo ficaram cópias antigas "
                     f"que não são mais usadas: {amigaveis}. Quer "
                     "excluir essas cópias para deixar a pasta "
                     "limpa? Elas vão para a Lixeira, dá para "
                     "recuperar.").pack(anchor="w")
            ttk.Label(
                dialog, padding=(18, 2, 18, 10), wraplength=420,
                justify="left", foreground="#8b949e",
                text="Se manter, não pergunto de novo. Dá para "
                     "limpar depois em Configurações.").pack(
                         anchor="w")
            result = {"value": "manter"}
            def choose(value):
                result["value"] = value
                dialog.destroy()
            row = ttk.Frame(dialog, padding=(18, 0, 18, 16))
            row.pack(fill="x")
            ttk.Button(
                row, text="Excluir cópias antigas",
                style="Accent.TButton",
                command=lambda: choose("excluir")).pack(
                    side="left", padx=(0, 8))
            ttk.Button(
                row, text="Manter por enquanto",
                command=lambda: choose("manter")).pack(side="left")
            dialog.protocol("WM_DELETE_WINDOW",
                            lambda: choose("manter"))
            dialog.bind("<Escape>", lambda _e: choose("manter"))
            # Nasce no meio da janela principal, nao no canto da
            # tela nem em cima do jogo.
            dialog.update_idletasks()
            x = self.winfo_rootx() + max(
                0, (self.winfo_width() - dialog.winfo_reqwidth()) // 2)
            y = self.winfo_rooty() + max(
                0, (self.winfo_height()
                    - dialog.winfo_reqheight()) // 3)
            dialog.geometry(f"+{x}+{y}")
            dialog.lift()
            dialog.focus_force()
            self.wait_window(dialog)
            return result["value"]
        finally:
            self._popup_copias_aberto = False

    def load_profiles(self):
        try:
            with open(PROFILES_FILE, encoding="utf-8") as fh:
                data = json.load(fh)
            if isinstance(data, dict) and data:
                return data
        except Exception:
            pass
        return dict(DEFAULT_PROFILES)

    def save_profiles(self):
        with open(PROFILES_FILE, "w", encoding="utf-8") as fh:
            json.dump(self.profiles, fh, ensure_ascii=False, indent=2)

    def _registrar_texto_reativo(self, widget, margem=54):
        """Rotulo explicativo que acompanha a largura da janela.

        A margem e tudo que fica entre a borda da janela e o texto:
        respiro das abas, barra de rolagem quando houver e o
        respiro do proprio rotulo. Ao encolher a janela, a palavra
        que nao cabe desce para a linha de baixo, sem cortar."""
        textos = getattr(self, "_textos_reativos", None)
        if textos is None:
            textos = self._textos_reativos = []
        # Lista dinamica (filhos da aba Foco) recria rotulo a cada
        # atualizacao: morto sai do registro, sem crescer sem fim.
        vivos = []
        for antigo, margem_antiga in textos:
            try:
                if antigo.winfo_exists():
                    vivos.append((antigo, margem_antiga))
            except tk.TclError:
                pass
        if all(antigo is not widget for antigo, _m in vivos):
            vivos.append((widget, margem))
        self._textos_reativos = vivos
        largura = largura_texto_reativo(
            getattr(self, "_largura_janela", 640), margem)
        if largura:
            widget.configure(wraplength=largura, justify="left")
        return widget

    def _mostrar_explicacao(self, chave):
        """Reflete na tela o estado guardado da setinha."""
        controle = getattr(
            self, "_controles_explicacoes", {}).get(chave)
        if controle is None:
            return
        seta, corpo = controle
        aberta = chave in getattr(self, "_explicacoes_abertas", set())
        if aberta:
            if corpo.winfo_manager() != "pack":
                corpo.pack(anchor="w", fill="x")
        else:
            corpo.pack_forget()
        seta.configure(text=setinha_explicacao(aberta))

    def _rotulo_explicativo(self, parent, text, chave=None,
                            margem=54, padding=(12, 0),
                            foreground="#8b949e", pady=None):
        """Explicacao da aba com setinha, como os ajudantes.

        Fechada (o padrao) mostra so a setinha e o nome do
        assunto ao lado, sem a palavra "explicacao" e sem ocupar
        o espaco do texto. Clicou na setinha ou no titulo, a
        explicacao desce embaixo, um pouco para dentro, com
        quebra de linha conforme a janela. O estado aberto ou
        fechado fica guardado por chave, entao trocar de aba ou
        atualizar lista nao fecha o que a pessoa abriu. Devolve
        o rotulo do texto, para quem atualiza o conteudo depois
        (o "quanto isso e nesta maquina" do limitador)."""
        titulo = TITULOS_EXPLICACOES.get(chave)
        if titulo is None:
            # Sem chave nao ha setinha: texto direto, como antes.
            label = ttk.Label(parent, text=text, padding=padding,
                              foreground=foreground, justify="left")
            label.pack(anchor="w", fill="x", pady=pady)
            return self._registrar_texto_reativo(label, margem)
        abertas = getattr(self, "_explicacoes_abertas", None)
        if abertas is None:
            abertas = self._explicacoes_abertas = set()
        caixa = ttk.Frame(parent)
        # Respiro vertical que o texto tinha continua valendo
        # para o conjunto setinha + titulo + corpo.
        respiro = pady
        if respiro is None and len(padding) == 2:
            respiro = (padding[1], padding[1])
        elif respiro is None and len(padding) == 4:
            respiro = (padding[1], padding[3])
        caixa.pack(anchor="w", fill="x", pady=respiro)
        cabecalho = ttk.Frame(caixa)
        cabecalho.pack(anchor="w", fill="x", padx=(padding[0], 0))
        seta = ttk.Label(cabecalho, width=2, cursor="hand2",
                         text=setinha_explicacao(chave in abertas))
        seta.pack(side="left")
        # Aviso (amarelo) mantem a cor no titulo: fechado, o
        # titulo sozinho ja chama a atencao para o risco.
        cor_titulo = foreground if foreground != "#8b949e" \
            else "#c9d1d9"
        rotulo_titulo = ttk.Label(
            cabecalho, text=titulo, cursor="hand2",
            foreground=cor_titulo, font=("Segoe UI", 10, "bold"))
        rotulo_titulo.pack(side="left")
        corpo = ttk.Label(
            caixa, text=text, foreground=foreground,
            justify="left", padding=(padding[0] + 18, 2, 0, 4))
        if chave in abertas:
            corpo.pack(anchor="w", fill="x")
        controles = getattr(self, "_controles_explicacoes", None)
        if controles is None:
            controles = self._controles_explicacoes = {}
        controles[chave] = (seta, corpo)

        def alternar(_evento=None):
            alternar_explicacao(abertas, chave)
            self._mostrar_explicacao(chave)

        seta.bind("<Button-1>", alternar)
        rotulo_titulo.bind("<Button-1>", alternar)
        # Corpo indentado: a margem da quebra cresce junto, para
        # a palavra continuar descendo em vez de cortar.
        return self._registrar_texto_reativo(corpo, margem + 18)

    def _dropdown_assunto(self, parent, chave, titulo, texto=None,
                          margem=54, padding=(12, 0),
                          fonte=("Segoe UI", 10, "bold")):
        """Setinha com titulo ao lado, igual as explicacoes.

        Fechado (o padrao) mostra so a setinha e o titulo. Com
        texto, o corpo e o texto curto, um pouco para dentro e
        quebrando linha conforme a janela. Sem texto, o corpo e
        uma caixa vazia para receber outros assuntos dentro
        (a versao da aba Novidades, com os assuntos dela em
        baixo). Devolve o corpo."""
        abertas = getattr(self, "_explicacoes_abertas", None)
        if abertas is None:
            abertas = self._explicacoes_abertas = set()
        caixa = ttk.Frame(parent)
        caixa.pack(anchor="w", fill="x", pady=(2, 2))
        cabecalho = ttk.Frame(caixa)
        cabecalho.pack(anchor="w", fill="x", padx=(padding[0], 0))
        seta = ttk.Label(cabecalho, width=2, cursor="hand2",
                         text=setinha_explicacao(chave in abertas))
        seta.pack(side="left")
        rotulo_titulo = ttk.Label(
            cabecalho, text=titulo, cursor="hand2",
            foreground="#c9d1d9", font=fonte)
        rotulo_titulo.pack(side="left")
        if texto is None:
            corpo = ttk.Frame(caixa, padding=(padding[0] + 18, 2, 0, 4))
        else:
            corpo = ttk.Label(
                caixa, text=texto, foreground="#8b949e",
                justify="left", padding=(padding[0] + 18, 2, 0, 4))
            self._registrar_texto_reativo(corpo, margem + 18)
        if chave in abertas:
            corpo.pack(anchor="w", fill="x")
        controles = getattr(self, "_controles_explicacoes", None)
        if controles is None:
            controles = self._controles_explicacoes = {}
        controles[chave] = (seta, corpo)

        def alternar(_evento=None):
            alternar_explicacao(abertas, chave)
            self._mostrar_explicacao(chave)

        seta.bind("<Button-1>", alternar)
        rotulo_titulo.bind("<Button-1>", alternar)
        return corpo

    def build_novidades_tab(self, tab):
        """Ultimas tres versoes, curtas, com setinha por assunto.

        Conteudo embutido (NOVIDADES), sem consultar a internet.
        Cada versao e um titulo com setinha; abrindo, aparecem
        os assuntos daquela versao, cada um tambem com setinha
        e o texto curto embaixo ao clicar. Tudo nasce fechado."""
        ttk.Label(tab, text="Novidades",
                  font=("Segoe UI", 14, "bold"),
                  padding=(12, 12)).pack(anchor="w")
        intro = ttk.Label(
            tab, foreground="#8b949e", justify="left",
            padding=(12, 0),
            text="O que mudou nas últimas versões. Clique na "
                 "setinha da versão para ver os assuntos, e na "
                 "setinha do assunto para ler o que mudou.")
        intro.pack(anchor="w", fill="x", pady=(0, 6))
        self._registrar_texto_reativo(intro, margem=54)
        for versao, assuntos in novidades_recentes():
            corpo_versao = self._dropdown_assunto(
                tab, chave=f"novidades_{versao}", titulo=versao,
                margem=50, padding=(12, 0),
                fonte=("Segoe UI", 11, "bold"))
            for indice, (titulo, texto) in enumerate(assuntos):
                self._dropdown_assunto(
                    corpo_versao,
                    chave=f"novidades_{versao}_{indice}",
                    titulo=titulo, texto=texto,
                    margem=86, padding=(0, 0))
        rodape = ttk.Label(
            tab, foreground="#8b949e", justify="left",
            padding=(12, 10, 12, 0),
            text="Quer ver as versões mais antigas a fundo? "
                 "O histórico completo de cada versão fica no site:")
        rodape.pack(anchor="w", fill="x")
        self._registrar_texto_reativo(rodape, margem=54)
        link = ttk.Label(
            tab, text=SITE_MODO_FOCO, cursor="hand2",
            foreground="#58a6ff", justify="left",
            padding=(12, 2, 12, 12),
            font=("Segoe UI", 10, "underline"))
        link.pack(anchor="w", fill="x")
        self._registrar_texto_reativo(link, margem=54)
        link.bind("<Button-1>",
                  lambda _evento: abrir_site_modo_foco())
        self.link_site_novidades = link

    def _ajustar_textos_reativos(self, event):
        # So largura importa. Mudar a quebra muda a altura do
        # rotulo e dispara Configure de novo: ignorar altura e o
        # que impede loop de redimensionamento.
        if event.widget is not self:
            return
        if event.width == getattr(self, "_largura_janela", None):
            return
        if largura_texto_reativo(event.width) is None:
            return
        self._largura_janela = event.width
        vivos = []
        for widget, margem in getattr(self, "_textos_reativos", []):
            try:
                if not widget.winfo_exists():
                    continue
                largura = largura_texto_reativo(event.width, margem)
                if largura and int(widget.cget("wraplength")) != largura:
                    widget.configure(wraplength=largura)
            except tk.TclError:
                continue
            vivos.append((widget, margem))
        self._textos_reativos = vivos

    def build_ui(self):
        self.configure(bg="#0d1117")
        style = ttk.Style(self)
        style.theme_use("clam")
        style.configure(".", background="#0d1117", foreground="#e6edf3",
                        font=("Segoe UI", 10), fieldbackground="#161b22")
        style.configure("TFrame", background="#0d1117")
        style.configure("TLabel", background="#0d1117", foreground="#e6edf3")
        style.configure("TButton", background="#21262d", foreground="#e6edf3",
                        borderwidth=0, padding=6)
        style.map("TButton", background=[("active", "#30363d")])
        style.configure("Accent.TButton", background="#1f6feb", foreground="white",
                        font=("Segoe UI", 11, "bold"))
        style.map("Accent.TButton", background=[("active", "#388bfd")])
        style.configure("Danger.TButton", background="#da3633", foreground="white",
                        font=("Segoe UI", 11, "bold"))
        style.map("Danger.TButton", background=[("active", "#f85149")])
        style.configure("TCheckbutton", background="#0d1117", foreground="#e6edf3")
        style.map("TCheckbutton", background=[("active", "#161b22")])
        style.configure("TNotebook", background="#0d1117", borderwidth=0)
        # Respiro e fonte menores na aba: com seis abas, o
        # tamanho antigo empurrava a ultima para fora na
        # largura minima da janela.
        style.configure("TNotebook.Tab", background="#161b22", foreground="#8b949e",
                        padding=(5, 7), font=("Segoe UI", 9, "bold"))
        style.map("TNotebook.Tab", background=[("selected", "#1f6feb")],
                  foreground=[("selected", "white")])
        style.configure("TCombobox", fieldbackground="#161b22", foreground="#e6edf3")

        header = ttk.Frame(self, padding=(14, 12, 14, 2))
        header.pack(fill="x")
        ttk.Label(header, text="MODO FOCO", font=("Segoe UI", 20, "bold"),
                  foreground="#58a6ff").pack(side="left")
        ttk.Label(header, text="  só roda o que você deixar",
                  foreground="#8b949e").pack(side="left", pady=(8, 0))
        self.ram_var = tk.StringVar(value="RAM: ...")
        ttk.Label(header, textvariable=self.ram_var,
                  font=("Segoe UI", 11, "bold"), foreground="#3fb950").pack(side="right", pady=(8, 0))

        notebook = ttk.Notebook(self)
        self.notebook = notebook
        notebook.pack(fill="both", expand=True, padx=10, pady=8)
        tab = ttk.Frame(notebook)
        notebook.add(tab, text="Foco")
        prio_tab = ttk.Frame(notebook)
        notebook.add(prio_tab, text="Prioridade")
        cpu_tab = ttk.Frame(notebook)
        self.cpu_tab = cpu_tab
        notebook.add(cpu_tab, text="Limitador de CPU")
        valvula_tab = ttk.Frame(notebook)
        self.valvula_tab = valvula_tab
        notebook.add(valvula_tab, text="Válvula de escape")
        config_tab = ttk.Frame(notebook)
        self.config_tab = config_tab
        notebook.add(config_tab, text="Configurações")
        novidades_tab = ttk.Frame(notebook)
        self.novidades_tab = novidades_tab
        notebook.add(novidades_tab, text="Novidades")
        help_tab = ttk.Frame(notebook)
        notebook.add(help_tab, text="Ajuda")
        self.build_novidades_tab(self.scrollable(novidades_tab))
        self.build_config_tab(self.scrollable(config_tab))
        self.build_priority_tab(prio_tab)
        self.build_cpu_tab(self.scrollable(cpu_tab))
        self.build_valvula_tab(self.scrollable(valvula_tab))
        self._abas = {"Foco": tab, "Prioridade": prio_tab,
                      "Limitador de CPU": cpu_tab,
                      "Válvula de escape": valvula_tab,
                      "Configurações": config_tab,
                      "Novidades": novidades_tab, "Ajuda": help_tab}
        help_text = tk.Text(help_tab, wrap="word", bg="#0d1117", fg="#e6edf3",
                            font=("Segoe UI", 11), borderwidth=0, padx=14, pady=12)
        help_scroll = ttk.Scrollbar(help_tab, orient="vertical",
                                    command=help_text.yview)
        help_text.configure(yscrollcommand=help_scroll.set)
        help_text.pack(side="left", fill="both", expand=True)
        help_scroll.pack(side="right", fill="y")
        help_text.insert("1.0", HELP_TEXT)
        help_text.configure(state="disabled")

        top = ttk.Frame(tab, padding=10)
        top.pack(fill="x")
        ttk.Label(top, text="Perfil:").pack(side="left")
        self.profile_var = tk.StringVar(value="")
        self._perfil_exibicao = {}
        self.profile_box = ttk.Combobox(
            top, textvariable=self.profile_var, values=[],
            state="readonly", width=NOME_PERFIL_LIMITE_FOCO)
        salvo = self.config.get("perfil_foco_selecionado")
        self._definir_opcoes_perfil(
            salvo if salvo in self.profiles
            else next(iter(self.profiles)))
        self.profile_box.pack(side="left", padx=6)
        self.profile_box.bind("<<ComboboxSelected>>", lambda _e: self.apply_profile_checks())
        ttk.Button(top, text="Salvar perfil", command=self.save_current_profile).pack(side="left", padx=3)
        ttk.Button(top, text="Novo perfil", command=self.new_profile).pack(side="left", padx=3)
        ttk.Button(top, text="Excluir perfil", command=self.delete_profile).pack(side="left", padx=3)

        compartilhar = ttk.Frame(tab, padding=(10, 0))
        compartilhar.pack(fill="x")
        ttk.Button(compartilhar, text="Exportar perfil",
                   command=lambda: self.exportar_perfil("foco")
                   ).pack(side="left", padx=3)
        ttk.Button(compartilhar, text="Importar perfil",
                   command=self.importar_perfil).pack(side="left", padx=3)
        self._rotulo_explicativo(
            tab, chave="foco_compartilhar", margem=50, padding=(10, 2),
            text="Exportar abre a lista de todos os perfis, de foco "
                 "e de prioridade, para você marcar os que quer, do "
                 "jeito que estão salvos. Dá para juntar os marcados "
                 "num arquivo só ou gerar um arquivo para cada "
                 "perfil. Importar lê arquivo de um perfil ou de "
                 "vários juntos. Só entra aplicativo que o Modo Foco "
                 "já conhece; se um perfil do arquivo estiver errado, "
                 "o arquivo inteiro é recusado com o motivo, sem "
                 "mexer nos seus perfis. Perfil de foco leva junto "
                 "os aplicativos vinculados a ele. Se o nome já "
                 "existir, você escolhe substituir ou guardar os "
                 "dois.")

        vinculo = ttk.Frame(tab, padding=(10, 6, 10, 0))
        vinculo.pack(fill="x")
        ttk.Label(vinculo, text="Quando abrir:").pack(side="left")
        self.vinculo_processo_var = tk.StringVar(value="")
        vinculo_entry = ttk.Entry(
            vinculo, textvariable=self.vinculo_processo_var, width=22)
        aplicar_validacao_entrada(vinculo_entry, "texto")
        vinculo_entry.pack(side="left", padx=6)
        ttk.Label(vinculo, text="oferecer o perfil:").pack(side="left")
        self.vinculo_perfil_var = tk.StringVar(value="")
        self._vinculo_exibicao = {}
        self.vinculo_perfil_box = ttk.Combobox(
            vinculo, textvariable=self.vinculo_perfil_var,
            state="readonly", width=24, values=[])
        self.vinculo_perfil_box.pack(side="left", padx=6)
        ttk.Button(vinculo, text="Vincular",
                   command=self._vincular_processo).pack(
                       side="left", padx=3)
        ttk.Button(vinculo, text="Remover vínculo",
                   command=self._remover_vinculo_processo).pack(
                       side="left", padx=3)
        self.vinculos_var = tk.StringVar(value="")
        rotulo_vinculos = ttk.Label(
            tab, textvariable=self.vinculos_var, foreground="#8b949e",
            justify="left", padding=(10, 2))
        rotulo_vinculos.pack(anchor="w", fill="x")
        self._registrar_texto_reativo(rotulo_vinculos, margem=50)
        self._rotulo_explicativo(
            tab, chave="foco_vinculo_processo", margem=50,
            padding=(10, 0),
            text="Escreva o nome do aplicativo (ex.: bf4.exe) e "
                 "vincule a um perfil. Quando ele abrir com o Modo "
                 "Foco aberto, ele pergunta qual perfil usar, toda "
                 "vez, e dá para escolher também o perfil de "
                 "prioridade. Nada ativa sozinho sem você aceitar. "
                 "Exportar o perfil leva o vínculo junto, e com a "
                 "opção ligada nas Configurações, fechar o "
                 "aplicativo vinculado desativa o foco sozinho.")
        self._atualizar_vinculo_opcoes()
        self._rotulo_explicativo(
            tab, chave="foco_pode_rodar", margem=50, padding=(10, 0),
            text="Marque o que PODE rodar. Só aplicativo conhecido "
                 "desta lista fecha. Ajudante de aplicativo "
                 "marcado vem junto e a caixinha dele fica "
                 "travada: para soltar, desmarque o aplicativo "
                 "principal. Parte interna do Windows, licença e "
                 "aplicativo desconhecido nunca fecham, nem "
                 "aparecem aqui.")

        container = ttk.Frame(tab, padding=10)
        container.pack(fill="both", expand=True)
        self.canvas = tk.Canvas(container, highlightthickness=0, bg="#0d1117",
                                height=120)
        scrollbar = ttk.Scrollbar(container, orient="vertical", command=self.canvas.yview)
        self.list_frame = ttk.Frame(self.canvas)
        self.list_frame.bind("<Configure>",
                             lambda _e: self.canvas.configure(scrollregion=self.canvas.bbox("all")))
        janela_lista = self.canvas.create_window(
            (0, 0), window=self.list_frame, anchor="nw")
        # A lista acompanha a largura: nada fica escondido na
        # lateral esperando alargar a janela.
        self.canvas.bind(
            "<Configure>",
            lambda e: self.canvas.itemconfigure(janela_lista,
                                                width=e.width))
        self.canvas.configure(yscrollcommand=scrollbar.set)
        self.canvas.pack(side="left", fill="both", expand=True)
        scrollbar.pack(side="right", fill="y")
        self.canvas.bind("<Enter>", lambda _e: self.canvas.bind_all(
            "<MouseWheel>",
            lambda e: self.canvas.yview_scroll(-int(e.delta / 120), "units")))

        actions = ttk.Frame(tab, padding=10)
        actions.pack(fill="x")
        # Um botao so: azul ativa o foco, vermelho desativa e reabre o que fechou.
        self.focus_active = os.path.exists(STATE_FILE)
        self.toggle_btn = ttk.Button(actions, command=self.toggle_focus)
        self.toggle_btn.pack(side="left", expand=True, fill="x", padx=4, ipady=10)
        self._update_toggle_btn()

        self.status_var = tk.StringVar(value="")
        status_label = tk.Label(
            tab, textvariable=self.status_var, bg="#0d1117",
            fg="#e6edf3", font=("Segoe UI", 12, "bold"),
            anchor="w", justify="left")
        status_label.pack(fill="x", padx=12, pady=(2, 4))
        self._registrar_texto_reativo(status_label, margem=54)

        self.log = tk.Text(tab, height=5, state="disabled", wrap="word",
                           bg="#161b22", fg="#8b949e", font=("Consolas", 9),
                           borderwidth=0, padx=8, pady=6)
        self.log.pack(fill="x", padx=10, pady=(0, 10))

    def load_config(self):
        try:
            with open(CONFIG_FILE, encoding="utf-8") as fh:
                data = json.load(fh)
            if isinstance(data, dict):
                return migrar_config(data)
        except Exception:
            pass
        return {}


    def scrollable(self, tab):
        """Conteudo rolavel: se nao couber na janela, da para rolar para baixo."""
        canvas = tk.Canvas(tab, highlightthickness=0, bg="#0d1117")
        scrollbar = ttk.Scrollbar(tab, orient="vertical", command=canvas.yview)
        inner = ttk.Frame(canvas)
        inner.bind("<Configure>",
                   lambda _e: canvas.configure(scrollregion=canvas.bbox("all")))
        janela = canvas.create_window((0, 0), window=inner, anchor="nw")
        canvas.bind("<Configure>",
                    lambda e: canvas.itemconfigure(janela, width=e.width))
        canvas.configure(yscrollcommand=scrollbar.set)
        canvas.pack(side="left", fill="both", expand=True)
        scrollbar.pack(side="right", fill="y")
        def rolar(event):
            if canvas.winfo_ismapped():
                canvas.yview_scroll(-int(event.delta / 120), "units")
        canvas.bind("<Enter>", lambda _e: canvas.bind_all("<MouseWheel>", rolar))
        return inner

    def build_config_tab(self, tab):
        self.config = self.load_config()
        ttk.Label(tab, text="Configurações", font=("Segoe UI", 14, "bold"),
                  padding=(12, 12)).pack(anchor="w")
        self.reopen_var = tk.BooleanVar(
            value=bool(self.config.get("reabrir_fechadas", True)))
        ttk.Checkbutton(
            tab, variable=self.reopen_var,
            text="Reabrir aplicações fechadas ao desativar o modo foco",
            command=self.save_config).pack(anchor="w", padx=12, pady=(6, 2))
        self._rotulo_explicativo(
            tab, chave="config_reabrir", margem=74,
            text="Reabre o aplicativo, não a sessão: aba, "
                 "documento ou conversa do jeito que estava não "
                 "volta, o programa abre de novo do começo. Esta "
                 "opção só vale se for ligada ou desligada antes "
                 "de ativar o foco. Desligada, o Modo Foco nem "
                 "anota o que estava aberto, então não há o que "
                 "reabrir depois.")
        self.restore_game_var = tk.BooleanVar(
            value=bool(self.config.get("restaurar_ao_fechar_jogo", False)))
        ttk.Checkbutton(
            tab, variable=self.restore_game_var,
            text="Desativar o foco sozinho quando o aplicativo "
                 "vinculado fechar",
            command=self.save_config).pack(anchor="w", padx=12, pady=(10, 2))
        self._rotulo_explicativo(
            tab, chave="config_aplicativo_fechar", margem=74,
            text="Vale para qualquer aplicativo vinculado ao "
                 "perfil em uso (aba Foco, em Quando abrir), não "
                 "só jogo conhecido. Ele fechou e ficou fechado "
                 "por alguns segundos, o foco desliga sozinho e "
                 "o que foi fechado reabre, se a opção de reabrir "
                 "estiver ligada. Sem aplicativo vinculado a este "
                 "perfil, nada desliga sozinho: o foco continua "
                 "até você desativar.")
        self.update_open_var = tk.BooleanVar(
            value=bool(self.config.get("perguntar_atualizacao_aberto", True)))
        ttk.Checkbutton(
            tab, variable=self.update_open_var,
            text="Perguntar atualização com o "
                 "aplicativo aberto",
            command=self._update_open_changed).pack(anchor="w", padx=12, pady=(14, 2))
        self.update_interval_anchor = self._rotulo_explicativo(
            tab, chave="config_atualizacao", margem=74,
            text="Desligada, ele só pergunta ao abrir. O tempo entre "
                 "perguntas é escolhido abaixo. Na caixinha, "
                 "\"Não perguntar mais desta versão\" fica salvo "
                 "para as perguntas com o aplicativo aberto; ao "
                 "abrir, ele pergunta de novo uma vez.")
        row = ttk.Frame(tab)
        self.update_interval_row = row
        row.pack(anchor="w", padx=12, pady=(10, 2))
        ttk.Label(row, text="Perguntar a cada").pack(side="left")
        current = update_interval_minutes(self.config)
        self.update_interval_var = tk.StringVar(
            value=str(current) if current in UPDATE_INTERVALS
            else "Personalizado")
        box = ttk.Combobox(
            row, width=13, state="readonly",
            textvariable=self.update_interval_var,
            values=[str(m) for m in UPDATE_INTERVALS] + ["Personalizado"])
        box.pack(side="left", padx=6)
        self.update_custom_var = tk.StringVar(value=str(current))
        self.update_custom_entry = ttk.Entry(
            row, width=6, textvariable=self.update_custom_var)
        aplicar_validacao_entrada(self.update_custom_entry, "inteiro",
                                  UPDATE_CUSTOM_MAX_MINUTES)
        self.update_custom_entry.pack(side="left", padx=(0, 6))
        if current in UPDATE_INTERVALS:
            self.update_custom_entry.pack_forget()
        ttk.Label(row, text="minutos").pack(side="left")
        box.bind("<<ComboboxSelected>>", self._on_interval_choice)
        self.update_custom_entry.bind(
            "<FocusOut>", lambda _e: self.save_config())
        self.update_custom_entry.bind(
            "<Return>", lambda _e: self.save_config())
        if not self.update_open_var.get():
            row.pack_forget()

        ram_limit = int(self.config.get("limitador_ram_mb", 0))
        ram_options = {"Desligado": 0, "250 MB": 250, "500 MB": 500,
                       "1 GB": 1024, "2 GB": 2048}
        ram_label = next((k for k, v in ram_options.items()
                          if v == ram_limit), "Personalizado")
        self.update_interval_next = ttk.Label(
            tab, padding=(12, 14), text="Fechar de novo quem reabrir durante o foco")
        self.update_interval_next.pack(anchor="w")
        ram_row = ttk.Frame(tab)
        ram_row.pack(anchor="w", padx=12)
        ttk.Label(ram_row, text="Fechar quem voltar com mais de").pack(
            side="left")
        self.ram_limit_var = tk.StringVar(value=ram_label)
        self.ram_options = ram_options
        ram_box = ttk.Combobox(
            ram_row, textvariable=self.ram_limit_var, width=14,
            state="readonly",
            values=list(ram_options) + ["Personalizado"])
        ram_box.pack(side="left", padx=6)
        ram_box.bind("<<ComboboxSelected>>", self._ram_limit_changed)
        self.ram_custom_var = tk.StringVar(
            value=str(ram_limit) if ram_label == "Personalizado" else "")
        self.ram_custom_entry = ttk.Entry(
            ram_row, textvariable=self.ram_custom_var, width=8)
        aplicar_validacao_entrada(self.ram_custom_entry, "inteiro",
                                  RAM_LIMIT_MAX_MB)
        self.ram_custom_entry.pack(side="left")
        ttk.Label(ram_row, text="MB").pack(side="left", padx=4)
        self.ram_custom_entry.bind("<FocusOut>", self._ram_custom_saved)
        self.ram_custom_entry.bind("<Return>", self._ram_custom_saved)
        if ram_label != "Personalizado":
            self.ram_custom_entry.configure(state="disabled")
        self._rotulo_explicativo(
            tab, chave="config_memoria_voltar", margem=74,
            text="Desligado é o padrão: ninguém é fechado de "
                 "novo. Escolhendo um valor, aplicativo conhecido "
                 "fora do perfil que reabrir durante o foco "
                 "usando mais memória que ele é fechado de novo, "
                 "quantas vezes ele voltar. Cuidado: aplicativo "
                 "que o Windows reabre sozinho pode entrar num "
                 "ciclo de fechar e voltar a cada 15 segundos, "
                 "gastando processador e perdendo trabalho não "
                 "salvo; se acontecer, desligue esta opção ou "
                 "ponha o aplicativo no perfil. Aplicativo "
                 "desconhecido e parte interna do Windows nunca "
                 "são tocados.")
        self.game_var = tk.BooleanVar(
            value=bool(self.config.get("ativar_ao_abrir_jogo", False)))
        ttk.Checkbutton(
            tab, variable=self.game_var,
            text="Oferecer ativar o foco quando um jogo abrir",
            command=self.save_config).pack(anchor="w", padx=12, pady=(14, 2))
        self._rotulo_explicativo(
            tab, chave="config_jogo_abrir", margem=74,
            text="Battlefield, Genshin, Roblox ou League abriu, a "
                 "confirmação de ativar aparece na hora. "
                 "Atalho no teclado: Ctrl+Alt+F liga e desliga o "
                 "foco de qualquer lugar.")
        comportamento = comportamento_janela(self.config)
        self.close_tray_var = tk.BooleanVar(
            value=comportamento["fechar_ocultos"])
        ttk.Checkbutton(
            tab, variable=self.close_tray_var,
            text="Fechar vai para os ícones ocultos",
            command=self.save_config).pack(
                anchor="w", padx=12, pady=(14, 2))
        self.tray_var = tk.BooleanVar(
            value=comportamento["minimizar_ocultos"])
        ttk.Checkbutton(
            tab, variable=self.tray_var,
            text="Minimizar para os ícones ocultos",
            command=self.save_config).pack(
                anchor="w", padx=12, pady=(6, 2))
        self._rotulo_explicativo(
            tab, chave="config_icones_ocultos", margem=74,
            text="Do jeito que você já conhece: minimizar fica na "
                 "barra de tarefas; fechar no X vai para os ícones "
                 "ocultos, perto do relógio, e o Modo Foco continua "
                 "rodando. Duplo clique no ícone abre de volta; o "
                 "botão direito tem Abrir, Configurações, Ativar ou "
                 "Desativar foco e Fechar, que é sair de verdade. "
                 "Se preferir o outro jeito, desligue o fechar "
                 "para os ícones ocultos ou ligue o minimizar "
                 "para eles.")
        ttk.Button(
            tab, text="Reabrir o assistente inicial",
            command=lambda: self._abrir_assistente(
                list(ETAPAS_ASSISTENTE))).pack(
                anchor="w", padx=12, pady=(14, 2))
        self._rotulo_explicativo(
            tab, chave="config_assistente", margem=74,
            text="Reapresenta o assistente inicial inteiro, item "
                 "por item em cada aba: Continuar explica a "
                 "próxima coisa da aba, Pular etapa pula a aba "
                 "inteira e Pular assistente encerra tudo. "
                 "Na instalação nova ele apresenta tudo; numa "
                 "atualização, só o que mudou naquela versão.")
        ttk.Button(
            tab, text="Limpar cópias antigas da pasta",
            command=lambda: self._oferecer_limpeza_copias_antigas(
                manual=True)).pack(anchor="w", padx=12, pady=(14, 2))
        self._rotulo_explicativo(
            tab, chave="config_copias_antigas", margem=74,
            text="Perfis e configurações moram na pasta de dados "
                 "do usuário do Windows, fora da pasta do "
                 "aplicativo, e atualizar não apaga perfil nenhum. "
                 "Se ainda houver cópia antiga na pasta do "
                 "aplicativo, este botão pergunta se quer mandar "
                 "para a Lixeira. Sem cópia antiga, ele só avisa "
                 "que a pasta já está limpa.")
        ttk.Button(
            tab, text="Limpar perfis e configurações",
            style="Danger.TButton",
            command=self._limpar_dados).pack(
                anchor="w", padx=12, pady=(18, 2))
        self._rotulo_explicativo(
            tab, chave="config_limpar_dados", margem=74,
            text="Apaga só perfis e configurações, mandando "
                 "para a Lixeira, e deixa o Modo Foco como novo, "
                 "igual à primeira abertura. O aplicativo "
                 "continua instalado, com peças e atalhos no "
                 "lugar. Nada é apagado sem você confirmar.")
        ttk.Button(
            tab, text="Desinstalar o Modo Foco",
            style="Danger.TButton",
            command=self._desinstalar).pack(
                anchor="w", padx=12, pady=(14, 2))
        self._rotulo_explicativo(
            tab, chave="config_desinstalar", margem=74,
            text="Desinstala de verdade: remove peças internas, "
                 "atalhos, perfis e configurações, mandando "
                 "para a Lixeira, e o executável visível sai "
                 "junto depois que o aplicativo fechar. Nada é "
                 "apagado sem você confirmar, e perfil nunca "
                 "sai em silêncio.")
    def _atalhos_conhecidos(self):
        desktop = os.path.join(os.path.expanduser("~"), "Desktop")
        try:
            import winreg
            with winreg.OpenKey(
                    winreg.HKEY_CURRENT_USER,
                    r"Software\Microsoft\Windows\CurrentVersion"
                    r"\Explorer\Shell Folders") as key:
                desktop = winreg.QueryValueEx(key, "Desktop")[0]
        except Exception:
            pass
        return [
            os.path.join(desktop, "Modo Foco.lnk"),
            os.path.join(
                os.environ.get("APPDATA", ""), "Microsoft",
                "Internet Explorer", "Quick Launch", "User Pinned",
                "TaskBar", "Modo Foco.lnk"),
        ]

    def _desinstalar(self):
        """Botao vermelho: desinstalar de verdade.

        Confirmacao antes de qualquer exclusao, tudo para a
        Lixeira, recuperavel. Dados e atalhos saem na hora e
        conferidos; pecas internas e o executavel visivel
        estao em uso com o aplicativo aberto, entao um
        ajudante espera ele fechar e so entao manda para a
        Lixeira."""
        if getattr(self, "focus_active", False):
            messagebox.showinfo(
                "Modo Foco",
                "O foco está ativo, então não vou desinstalar "
                "nada agora. Desative o foco e tente de novo.")
            return
        if not self._perguntar_confirmacao_destrutiva(
                titulo="Desinstalar o Modo Foco",
                texto="Isto desinstala o Modo Foco de verdade: "
                      "remove as peças internas, os atalhos, "
                      "os perfis e as configurações. Tudo vai "
                      "para a Lixeira, dá para recuperar.\n\n"
                      "O executável visível sai junto depois "
                      "que o aplicativo fechar. Se quiser só "
                      "começar do zero sem desinstalar, cancele "
                      "e use Limpar perfis e configurações.",
                botao="Desinstalar"):
            return
        plano = plano_desinstalacao(
            DATA_DIR, atalhos=self._atalhos_conhecidos(),
            pasta_app=APP_DIR)
        pecas = pasta_pecas_internas(DATA_DIR)
        depois = [c for c in plano if c == pecas]
        executavel = executavel_para_desinstalar(
            EXECUTAVEL_VISIVEL)
        if executavel and executavel not in depois:
            depois.append(executavel)
        agora = [c for c in plano if c != pecas]
        if agora:
            try:
                _enviar_para_lixeira(agora)
            except Exception:
                messagebox.showwarning(
                    "Modo Foco",
                    "Não consegui mandar para a Lixeira agora, "
                    "então não desinstalei nada. Tente de novo "
                    "depois.")
                return
            if [c for c in agora if os.path.exists(c)]:
                messagebox.showwarning(
                    "Modo Foco",
                    "Alguma coisa não saiu do lugar, então "
                    "parei por aqui sem fechar o Modo Foco. O "
                    "que já foi para a Lixeira dá para "
                    "recuperar de lá.")
                return
        if depois:
            try:
                import tempfile
                fd, ajudante = tempfile.mkstemp(
                    suffix=".ps1", prefix="modofoco-remover-")
                with os.fdopen(fd, "w", encoding="utf-8") as fh:
                    fh.write(script_remocao_apos_fechar(
                        os.getpid(), depois))
                subprocess.Popen(
                    ["powershell", "-NoProfile",
                     "-ExecutionPolicy", "Bypass",
                     "-WindowStyle", "Hidden", "-File", ajudante],
                    creationflags=0x08000000)
            except Exception:
                messagebox.showwarning(
                    "Modo Foco",
                    "Não consegui preparar a remoção das peças "
                    "internas, então o Modo Foco continua "
                    "aberto e nada mais foi removido.")
                return
        messagebox.showinfo(
            "Modo Foco",
            "Pronto. Vou fechar o Modo Foco e as peças "
            "internas e o executável vão para a Lixeira logo "
            "em seguida. Perfis e configurações já foram "
            "para lá e dá para recuperar se mudar de ideia.")
        if self.tray is not None:
            self.tray.remove()
            self.tray = None
        self.destroy()

    def _limpar_dados(self):
        """Botao vermelho: limpar perfis e configuracoes.

        Formata o aplicativo sem desinstalar: so os arquivos
        de dado conhecidos vao para a Lixeira, com
        confirmacao antes. Pecas, atalhos e executavel
        ficam. Fecha no fim para a memoria nao regravar dado
        velho por cima; abrir de novo e como a primeira vez."""
        if getattr(self, "focus_active", False):
            messagebox.showinfo(
                "Modo Foco",
                "O foco está ativo, então não vou limpar nada "
                "agora. Desative o foco e tente de novo.")
            return
        if not self._perguntar_confirmacao_destrutiva(
                titulo="Limpar perfis e configurações",
                texto="Isto apaga só os perfis e as "
                      "configurações, mandando para a Lixeira, "
                      "e deixa o Modo Foco como novo, igual à "
                      "primeira abertura.\n\n"
                      "O aplicativo continua instalado: peças, "
                      "atalhos e executável ficam no lugar. "
                      "Para tirar o Modo Foco de vez, cancele "
                      "e use Desinstalar o Modo Foco.",
                botao="Limpar"):
            return
        plano = plano_limpeza_dados(DATA_DIR, APP_DIR)
        if plano:
            try:
                _enviar_para_lixeira(plano)
            except Exception:
                messagebox.showwarning(
                    "Modo Foco",
                    "Não consegui mandar para a Lixeira agora, "
                    "então não limpei nada. Tente de novo "
                    "depois.")
                return
            if [c for c in plano if os.path.exists(c)]:
                messagebox.showwarning(
                    "Modo Foco",
                    "Alguma coisa não saiu do lugar, então "
                    "parei por aqui sem fechar o Modo Foco. O "
                    "que já foi para a Lixeira dá para "
                    "recuperar de lá.")
                return
        messagebox.showinfo(
            "Modo Foco",
            "Pronto, perfis e configurações foram para a "
            "Lixeira e o aplicativo continua instalado. Vou "
            "fechar agora; abrir de novo é como a primeira "
            "vez.")
        if self.tray is not None:
            self.tray.remove()
            self.tray = None
        self.destroy()

    def _perguntar_confirmacao_destrutiva(self, titulo, texto,
                                          botao):
        """Explica o que sai e deixa a escolha com a pessoa:
        confirmar no botao vermelho ou cancelar. Fechar no X
        ou Esc cancela, sem apagar nada."""
        dialog = tk.Toplevel(self)
        dialog.title("Modo Foco")
        dialog.configure(bg="#0d1117")
        dialog.resizable(False, False)
        dialog.transient(self)
        dialog.grab_set()
        ttk.Label(
            dialog, padding=(18, 16, 18, 4),
            text=titulo,
            font=("Segoe UI", 14, "bold"),
            foreground="#f85149").pack(anchor="w")
        ttk.Label(
            dialog, padding=(18, 2, 18, 10), wraplength=440,
            justify="left", text=texto).pack(anchor="w")
        result = {"value": False}
        def choose(value):
            result["value"] = value
            dialog.destroy()
        row = ttk.Frame(dialog, padding=(18, 0, 18, 16))
        row.pack(fill="x")
        ttk.Button(
            row, text=botao,
            style="Danger.TButton",
            command=lambda: choose(True)).pack(
                side="left", padx=(0, 8))
        ttk.Button(
            row, text="Cancelar",
            command=lambda: choose(False)).pack(side="left")
        dialog.protocol("WM_DELETE_WINDOW",
                        lambda: choose(False))
        dialog.bind("<Escape>", lambda _e: choose(False))
        dialog.update_idletasks()
        x = self.winfo_rootx() + max(
            0, (self.winfo_width() - dialog.winfo_reqwidth()) // 2)
        y = self.winfo_rooty() + max(
            0, (self.winfo_height()
                - dialog.winfo_reqheight()) // 3)
        dialog.geometry(f"+{x}+{y}")
        dialog.lift()
        dialog.focus_force()
        self.wait_window(dialog)
        return result["value"]

    def _update_open_changed(self):
        if self.update_open_var.get():
            self.update_interval_row.pack(anchor="w", padx=12, pady=(6, 2),
                                          before=self.update_interval_next)
        else:
            self.update_interval_row.pack_forget()
        self.save_config()

    def _on_interval_choice(self, _event=None):
        if self.update_interval_var.get() == "Personalizado":
            self.update_custom_entry.pack(side="left", padx=(0, 6),
                                          before=self.update_custom_entry.master.winfo_children()[-1])
            self.update_custom_entry.focus_set()
            self.update_custom_entry.select_range(0, "end")
        else:
            self.update_custom_entry.pack_forget()
            self.save_config()

    def _ram_limit_changed(self, _event=None):
        label = self.ram_limit_var.get()
        if label == "Personalizado":
            self.ram_custom_entry.configure(state="normal")
            self.ram_custom_entry.focus_set()
            return
        self.ram_custom_entry.configure(state="disabled")
        self.config["limitador_ram_mb"] = self.ram_options[label]
        self.save_config()

    def _ram_custom_saved(self, _event=None):
        if self.ram_limit_var.get() != "Personalizado":
            return
        try:
            value = int(self.ram_custom_var.get())
        except ValueError:
            # Vazio ao sair: volta ao ultimo valor salvo, sem erro.
            salvo = int(self.config.get("limitador_ram_mb", 0))
            self.ram_custom_var.set(str(salvo) if salvo else "")
            return
        value = max(1, min(value, RAM_LIMIT_MAX_MB))
        self.config["limitador_ram_mb"] = value
        self.ram_custom_var.set(str(value))
        self.save_config()

    def save_config(self):
        self.config["reabrir_fechadas"] = bool(self.reopen_var.get())
        if hasattr(self, "restore_game_var"):
            self.config["restaurar_ao_fechar_jogo"] = bool(
                self.restore_game_var.get())
        if hasattr(self, "game_var"):
            self.config["ativar_ao_abrir_jogo"] = bool(self.game_var.get())
        if hasattr(self, "tray_var"):
            self.config["minimizar_ocultos"] = bool(self.tray_var.get())
        if hasattr(self, "close_tray_var"):
            self.config["fechar_ocultos"] = bool(
                self.close_tray_var.get())
        if hasattr(self, "valvula_var"):
            self.config["valvula_escape_ligada"] = bool(
                self.valvula_var.get())
            if hasattr(self, "valvula"):
                self.valvula.ligada = bool(self.valvula_var.get())
        if hasattr(self, "valvula_cpu_var"):
            limite_cpu = clamp_valvula_cpu_percent(
                self.valvula_cpu_var.get())
            self.config["valvula_cpu_propria_percent"] = limite_cpu
            # Campo mostra o valor corrigido, dentro da faixa.
            self.valvula_cpu_var.set(
                formatar_percent(limite_cpu))
            if hasattr(self, "valvula"):
                self.valvula.limite_cpu_percent = limite_cpu
        if hasattr(self, "afinidade_var"):
            self.config["afinidade_ligada"] = bool(
                self.afinidade_var.get())
            base, fisicos, _log = base_teto_cpu()
            self.config["afinidade_nucleos_fundo"] = \
                clamp_nucleos_fundo(
                    self.afinidade_nucleos_var.get(),
                    fisicos or base)
        if hasattr(self, "disco_var"):
            self.config["prioridade_disco_ligada"] = bool(
                self.disco_var.get())
        if hasattr(self, "update_open_var"):
            self.config["perguntar_atualizacao_aberto"] = bool(
                self.update_open_var.get())
        if hasattr(self, "cpu_on_var"):
            self.config["limitador_cpu_ligado"] = bool(
                self.cpu_on_var.get())
            base, _fisicos, _logicos = base_teto_cpu()
            opcao = self.cpu_cap_var.get()
            # Personalizado agora e porcentagem direta (6,2), com o
            # equivalente em nucleos guardado ao lado para config
            # antiga e para quem le o arquivo.
            personalizado = parse_percent(
                self.cpu_custom_var.get()
                if hasattr(self, "cpu_custom_var") else "",
                getattr(self, "_cpu_custom_last",
                        cpu_cap_percent(base, 1.0)))
            self._cpu_custom_last = personalizado
            if opcao == CPU_CUSTOM_LABEL:
                percent = personalizado
                # Mostra o valor corrigido (0,1 a 100 ou ultimo
                # valido), sem erro feio.
                if hasattr(self, "cpu_custom_var"):
                    self.cpu_custom_var.set(
                        formatar_percent(personalizado))
            elif opcao in CPU_CORE_OPTIONS:
                percent = cpu_cap_percent(
                    base, clamp_nucleos(CPU_CORE_OPTIONS[opcao], base))
            else:
                opcao = "Um núcleo"
                percent = cpu_cap_percent(base, clamp_nucleos(1.0, base))
            self.config["limitador_cpu_opcao"] = opcao
            self.config["limitador_cpu_percent"] = percent
            self.config["limitador_cpu_personalizado_percent"] = \
                personalizado
            self.config["limitador_cpu_nucleos"] = \
                percent_para_nucleos(percent, base)
            self.config["limitador_cpu_personalizado"] = \
                percent_para_nucleos(personalizado, base)
            # Zero vale: limita na primeira amostra acima do teto.
            # Vazio/invalido volta ao padrao de 3 segundos.
            texto_gatilho = str(self.cpu_trigger_var.get()).strip()
            gatilho = clamp_gatilho_segundos(
                texto_gatilho if texto_gatilho else 3)
            self.config["limitador_cpu_gatilho_seg"] = gatilho
            # Campo mostra o valor corrigido (vazio vira o padrao).
            self.cpu_trigger_var.set(str(gatilho))
            self._cpu_cap_info_update()
        if hasattr(self, "update_interval_var"):
            chosen = self.update_interval_var.get()
            personalizado = chosen == "Personalizado"
            if personalizado:
                chosen = getattr(self, "update_custom_var", None)
                chosen = chosen.get() if chosen else 30
            minutos = update_interval_minutes(
                {"intervalo_atualizacao_minutos": chosen})
            self.config["intervalo_atualizacao_minutos"] = minutos
            if personalizado and hasattr(self, "update_custom_var"):
                # Campo mostra o valor corrigido (vazio vira 30).
                self.update_custom_var.set(str(minutos))
        try:
            with open(CONFIG_FILE, "w", encoding="utf-8") as fh:
                json.dump(self.config, fh, ensure_ascii=False, indent=2)
        except OSError:
            pass
        self.write_log("Configurações salvas.")


    def build_cpu_tab(self, tab):
        # Limitador de CPU: teto duro por familia durante o foco,
        # em silencio total. Sem notificacao: quem quiser saber o
        # que foi limitado nesta ativacao abre esta aba.
        self.cpu_status = {}
        self.cpu_desistidos = []
        self.cpu_historico = []
        ttk.Label(tab, text="Limitador de CPU", font=("Segoe UI", 14, "bold"),
                  padding=(12, 12)).pack(anchor="w")
        self._rotulo_explicativo(
            tab, chave="cpu_como_trabalha", margem=74,
            text="Durante o foco, aplicativo fora do perfil que "
                 "passar do limite pelo tempo escolhido fica segurado "
                 "nesse limite. Quem está no perfil nunca é limitado. "
                 "Parte interna do Windows e serviço nunca são "
                 "tocados. Sem aviso na tela: o foco trabalha em "
                 "silêncio. A lista abaixo mantém quem já foi "
                 "limitado desta vez até desativar o foco.")
        self.cpu_on_var = tk.BooleanVar(
            value=bool(self.config.get("limitador_cpu_ligado", False)))
        ttk.Checkbutton(
            tab, variable=self.cpu_on_var,
            text="Ligar o limitador de CPU durante o foco",
            command=self.save_config).pack(anchor="w", padx=12, pady=(14, 2))
        self._rotulo_explicativo(
            tab, chave="cpu_desligado_padrao", margem=74,
            text="Desligado é o padrão: quem decide é você.")
        base, _fisicos, _logicos = base_teto_cpu()
        # Teto salvo em porcentagem; config antiga em nucleos migra
        # convertendo na base desta maquina (0,5 nucleo em 8 = 6,25%).
        label, percent, personalizado = teto_do_config(
            self.config, base)
        self.config["limitador_cpu_opcao"] = label
        self.config["limitador_cpu_percent"] = percent
        self.config["limitador_cpu_personalizado_percent"] = \
            personalizado
        self.config["limitador_cpu_nucleos"] = \
            percent_para_nucleos(percent, base)
        self.config["limitador_cpu_personalizado"] = \
            percent_para_nucleos(personalizado, base)
        self._cpu_custom_last = personalizado
        row = ttk.Frame(tab)
        row.pack(anchor="w", padx=12, pady=(14, 2))
        ttk.Label(row, text="Limite por aplicativo:").pack(side="left")
        self.cpu_cap_var = tk.StringVar(value=label)
        cap_box = ttk.Combobox(
            row, textvariable=self.cpu_cap_var, width=16,
            state="readonly",
            values=list(CPU_CORE_OPTIONS) + [CPU_CUSTOM_LABEL])
        cap_box.pack(side="left", padx=6)
        cap_box.bind("<<ComboboxSelected>>", lambda _e: self.save_config())
        self.cpu_custom_var = tk.StringVar(
            value=formatar_percent(personalizado))
        self.cpu_custom_entry = ttk.Entry(
            row, textvariable=self.cpu_custom_var, width=7)
        # Decimal: a faixa (0,1 a 100) continua corrigida ao
        # sair/Enter, para o equivalente em nucleos ao vivo mostrar
        # o que foi digitado antes da correcao.
        aplicar_validacao_entrada(self.cpu_custom_entry, "decimal")
        self.cpu_custom_entry.bind(
            "<FocusOut>", lambda _e: self.save_config())
        self.cpu_custom_entry.bind(
            "<Return>", lambda _e: self.save_config())
        # Percentual acompanha ao vivo enquanto digita, sem corrigir
        # o campo no meio da digitacao (correcao no FocusOut/Enter).
        self.cpu_custom_var.trace_add(
            "write", lambda *_a: self._cpu_cap_info_update())
        self.cpu_custom_label = ttk.Label(
            row, foreground="#8b949e", text="% do processador")
        # O que o limite significa fica embaixo dos controles, em
        # texto que quebra com a janela: na mesma linha ele cortava
        # na lateral, como no print de 2026-12-28.
        self._rotulo_explicativo(
            tab, chave="cpu_limite_aplicativo", margem=74, pady=(2, 0),
            text="O limite vale para o aplicativo somado com os "
                 "ajudantes dele. Se o mesmo programa desconhecido "
                 "estiver aberto em várias cópias, cada cópia tem o "
                 "próprio limite.")
        self.cpu_cap_info = self._rotulo_explicativo(
            tab, chave="cpu_quanto_nesta_maquina", margem=74, text="")
        # Ajuste enviado ao Windows + aviso de limite muito baixo,
        # sempre visiveis embaixo do limite (nada escondido).
        self.cpu_cap_note = self._rotulo_explicativo(
            tab, chave="cpu_ajuste_media", margem=74, text="")
        self._cpu_cap_info_update()
        row2 = ttk.Frame(tab)
        row2.pack(anchor="w", padx=12, pady=(10, 2))
        ttk.Label(row2, text="Esperar antes de limitar:").pack(side="left")
        self.cpu_trigger_var = tk.StringVar(value=str(
            clamp_gatilho_segundos(
                self.config.get("limitador_cpu_gatilho_seg", 3))))
        trigger = ttk.Spinbox(row2, textvariable=self.cpu_trigger_var,
                              width=6, from_=0, to=CPU_TRIGGER_MAX_SECONDS,
                              command=self.save_config)
        aplicar_validacao_entrada(trigger, "inteiro",
                                  CPU_TRIGGER_MAX_SECONDS)
        trigger.pack(side="left", padx=6)
        trigger.bind("<FocusOut>", lambda _e: self.save_config())
        trigger.bind("<Return>", lambda _e: self.save_config())
        ttk.Label(row2, foreground="#8b949e",
                  text="segundos").pack(side="left")
        self._rotulo_explicativo(
            tab, chave="cpu_esperar", margem=74,
            text="É o tempo que o aplicativo precisa ficar acima do "
                 "limite antes de ser segurado. Zero limita assim "
                 "que passar do limite. Para liberar, o uso precisa "
                 "acalmar abaixo do limite por alguns segundos.")
        ttk.Label(tab, text="Núcleos e disco do fundo",
                  font=("Segoe UI", 11, "bold"),
                  padding=(12, 16, 12, 4)).pack(anchor="w")
        self.afinidade_var = tk.BooleanVar(value=bool(
            self.config.get("afinidade_ligada", False)))
        ttk.Checkbutton(
            tab, variable=self.afinidade_var,
            text="Mandar o fundo para poucos núcleos durante o foco",
            command=self.save_config).pack(
                anchor="w", padx=12, pady=(6, 2))
        _base, _fisicos, _logicos = base_teto_cpu()
        _opcoes = opcoes_nucleos_fundo(_fisicos or _base)
        _escolhido = clamp_nucleos_fundo(
            self.config.get("afinidade_nucleos_fundo", 2),
            _fisicos or _base)
        afinidade_row = ttk.Frame(tab)
        afinidade_row.pack(anchor="w", padx=12, pady=(4, 2))
        ttk.Label(afinidade_row,
                  text="Núcleos para o fundo:").pack(side="left")
        self.afinidade_nucleos_var = tk.StringVar(
            value=str(_escolhido))
        afinidade_box = ttk.Combobox(
            afinidade_row, textvariable=self.afinidade_nucleos_var,
            state="readonly", width=6,
            values=[str(n) for n in _opcoes])
        afinidade_box.pack(side="left", padx=6)
        afinidade_box.bind("<<ComboboxSelected>>",
                           lambda _e: self.save_config())
        ttk.Label(
            afinidade_row, foreground="#8b949e",
            text=(f"esta máquina tem {_fisicos or _base} núcleos; "
                  "o resto fica para o jogo")).pack(side="left")
        self._rotulo_explicativo(
            tab, chave="cpu_afinidade", margem=74,
            text="Aplicativo de fundo fora do perfil mora só nos "
                 "núcleos escolhidos durante o foco, e os outros "
                 "ficam livres para o jogo. Não fecha nada e não "
                 "limita velocidade, só separa a casa. Desligado "
                 "é o padrão e tudo volta ao desativar. Funciona "
                 "mesmo com o limitador de CPU desligado: são "
                 "opções separadas. Quem está no perfil e parte "
                 "do Windows nunca são tocados.")
        self.disco_var = tk.BooleanVar(value=bool(
            self.config.get("prioridade_disco_ligada", False)))
        ttk.Checkbutton(
            tab, variable=self.disco_var,
            text="Baixar a prioridade de disco do fundo",
            command=self.save_config).pack(
                anchor="w", padx=12, pady=(10, 2))
        self._rotulo_explicativo(
            tab, chave="cpu_prioridade_disco", margem=74,
            text="Quando o jogo carrega e outro aplicativo usa o "
                 "disco ao mesmo tempo, os dois esperam na fila. "
                 "Com isto ligado, o fundo espera um pouco mais e "
                 "o jogo passa na frente. Desligado é o padrão, "
                 "tudo volta ao desativar e funciona mesmo com o "
                 "limitador de CPU desligado.")
        ttk.Label(tab, text="Limitados nesta ativação do foco",
                  font=("Segoe UI", 11, "bold"),
                  padding=(12, 16, 12, 4)).pack(anchor="w")
        self.cpu_list = tk.Text(tab, height=12, state="disabled", wrap="word",
                                bg="#161b22", fg="#e6edf3",
                                font=("Consolas", 10), borderwidth=0,
                                padx=10, pady=8)
        self.cpu_list.pack(fill="both", expand=True, padx=12, pady=(0, 12))
        self.after(1000, self._cpu_list_refresh)

    def _cpu_cap_info_update(self):
        base, fisicos, logicos = base_teto_cpu()
        opcao = self.cpu_cap_var.get() \
            if hasattr(self, "cpu_cap_var") else "Um núcleo"
        personalizado = opcao == CPU_CUSTOM_LABEL
        # Campo personalizado so aparece nessa opcao, antes do texto
        # do percentual.
        if hasattr(self, "cpu_custom_entry"):
            if personalizado:
                if not self.cpu_custom_entry.winfo_ismapped():
                    self.cpu_custom_entry.pack(side="left", padx=(0, 4))
                    self.cpu_custom_label.pack(side="left", padx=(0, 6))
            else:
                self.cpu_custom_entry.pack_forget()
                self.cpu_custom_label.pack_forget()
        if personalizado:
            # Ao vivo, sem corrigir o campo: porcentagem digitada e
            # equivalente em nucleos acompanham a digitacao.
            percent = parse_percent(
                self.cpu_custom_var.get(),
                getattr(self, "_cpu_custom_last",
                        cpu_cap_percent(base, 1.0)))
        else:
            percent = cpu_cap_percent(
                base, clamp_nucleos(
                    CPU_CORE_OPTIONS.get(opcao, 1.0), base))
        if hasattr(self, "cpu_cap_info"):
            texto_info = texto_teto_percent(percent, fisicos, logicos)
            if personalizado:
                texto_info += (" Você pode escrever de 0,1 a 100, "
                               "com vírgula ou ponto.")
            self.cpu_cap_info.configure(text=texto_info)
        if hasattr(self, "cpu_cap_note"):
            self.cpu_cap_note.configure(
                text=texto_compensacao_teto(percent))

    def _cpu_list_refresh(self):
        try:
            config = getattr(self, "config", None) or {}
            beat = getattr(self, "_cpu_worker_beat", None)
            idade = (time.time() - beat) if beat else None
            lines = linhas_status_cpu(
                getattr(self, "cpu_status", {}),
                getattr(self, "cpu_desistidos", []),
                foco_ativo=bool(getattr(self, "focus_active", False)),
                limitador_ligado=bool(
                    config.get("limitador_cpu_ligado", False)),
                idade_heartbeat=idade,
                erro=getattr(self, "_cpu_worker_erro", ""),
                historico=getattr(self, "cpu_historico", []))
            text = "\n".join(lines)
            if text != getattr(self, "_cpu_list_text", None):
                self._cpu_list_text = text
                self.cpu_list.configure(state="normal")
                self.cpu_list.delete("1.0", "end")
                self.cpu_list.insert("1.0", text)
                self.cpu_list.configure(state="disabled")
        except Exception:
            pass
        self.after(1000, self._cpu_list_refresh)


    # ----------------------------------------------------------
    # Valvula de escape: aba, registro e acao
    # ----------------------------------------------------------
    def build_valvula_tab(self, tab):
        ttk.Label(tab, text="Válvula de escape",
                  font=("Segoe UI", 14, "bold"),
                  padding=(12, 12)).pack(anchor="w")
        self.valvula_var = tk.BooleanVar(
            value=valvula_ligada(self.config))
        ttk.Checkbutton(
            tab, variable=self.valvula_var,
            text="Ligar a válvula de escape",
            command=self.save_config).pack(
                anchor="w", padx=12, pady=(6, 2))
        self.valvula_status_var = tk.StringVar(value="")
        status = ttk.Label(
            tab, textvariable=self.valvula_status_var,
            foreground="#d29922", justify="left", padding=(12, 2))
        status.pack(anchor="w", fill="x")
        self._registrar_texto_reativo(status, margem=54)
        self._rotulo_explicativo(
            tab, chave="valvula_como_trabalha", margem=74,
            text="Ligada é o padrão. Se der problema, ela ignora "
                 "o que ia dar errado, continua rodando e deixa o "
                 "aviso esperando na telinha de registro da aba "
                 "Foco, para você ver depois: tentou tal coisa, "
                 "não conseguiu, foi ignorado. Nada desliga e "
                 "nenhum aviso rouba sua tela no meio da partida. "
                 "Só se o mesmo problema se repetir 10 vezes ela "
                 "desliga a parte com problema e avisa, porque "
                 "ignorar para sempre esconderia o defeito. "
                 "Exceção: o peso do próprio Modo Foco, verificado "
                 "em janela mais abaixo, desliga na hora quando "
                 "bate o limite, porque peso atrapalha na hora. "
                 "Desligada por você, nenhuma proteção da válvula "
                 "age; a lista de aplicativos conhecidos continua "
                 "valendo sempre.")
        self._rotulo_explicativo(
            tab, chave="valvula_erro_interno", margem=74,
            text="O mesmo erro interno 5 vezes em 120 segundos, "
                 "impedindo o trabalho, é ignorado e registrado, "
                 "sem desligar nada. Se o mesmo problema chegar a "
                 "10 vezes, aí sim desliga a parte com problema: "
                 "o limitador, se o erro for dele; o foco inteiro, "
                 "se for da vigilância. Erro isolado só fica "
                 "escrito na aba dele.")
        self._rotulo_explicativo(
            tab, chave="valvula_renascendo", margem=74,
            text="Aplicativo limitado que fecha e volta com o "
                 "mesmo nome 5 vezes em 120 segundos é ignorado e "
                 "registrado. Repetindo até 10 vezes, o limitador "
                 "desiste dele desta vez, sem brigar sem parar.")
        self._rotulo_explicativo(
            tab, chave="valvula_windows_recusando", margem=74,
            text="Uma recusa isolada do Windows é normal e o "
                 "motivo aparece na lista do limitador. Recusa em "
                 "mais da metade dos aplicativos de uma vez é "
                 "ignorada e registrada; repetindo até 10 vezes, "
                 "desliga só o limitador e avisa depois.")
        linha_cpu = ttk.Frame(tab)
        linha_cpu.pack(anchor="w", padx=12, pady=(12, 2))
        ttk.Label(linha_cpu,
                  text="Limite do peso do próprio Modo Foco:").pack(
                      side="left")
        self.valvula_cpu_var = tk.StringVar(
            value=formatar_percent(
                valvula_cpu_percent(self.config)))
        entrada_cpu = ttk.Entry(
            linha_cpu, width=7, textvariable=self.valvula_cpu_var)
        aplicar_validacao_entrada(entrada_cpu, "decimal")
        entrada_cpu.pack(side="left", padx=6)
        ttk.Label(linha_cpu, text="% do processador").pack(
            side="left")
        entrada_cpu.bind("<FocusOut>",
                         lambda _e: self.save_config())
        entrada_cpu.bind("<Return>",
                         lambda _e: self.save_config())
        self._rotulo_explicativo(
            tab, chave="valvula_cpu_propria", margem=74,
            text="Verificação em janela: ligou o foco, espera "
                 "1 minuto, aí durante 30 segundos verifica a "
                 "cada segundo se o próprio Modo Foco passa do "
                 "limite acima. Se passar em 10 das 30 "
                 "verificações, desliga o foco na hora e avisa, "
                 "sem esperar repetir: peso atrapalha na hora. "
                 "Janela que termina sem bater espera 1 minuto "
                 "de novo e refaz. O limite nasce em 10% e você "
                 "pode mudar de 1% a 50%. Quem deveria liberar "
                 "o PC não pode virar o peso.")
        self._rotulo_explicativo(
            tab, chave="valvula_fechamento_fora", margem=74,
            text="Antes de fechar qualquer coisa, a lista de "
                 "aplicativos conhecidos é conferida. Fora dela, "
                 "não fecha: ignora aquela tentativa, continua o "
                 "resto e o aviso fica esperando na telinha, "
                 "mostrando qual aplicativo era. Só na décima "
                 "tentativa do mesmo nome desliga tudo e avisa. "
                 "Jogo desconhecido nunca é fechado; isto é trava "
                 "contra defeito nosso.")
        self._rotulo_explicativo(
            tab, chave="valvula_registro", margem=74,
            text="Tudo que ela ignorou e o que ela desligou fica "
                 "registrado aqui, com o motivo e a contagem. O "
                 "aviso também espera na telinha da aba Foco e "
                 "aparece ao desativar o foco ou reabrir o "
                 "aplicativo.")
        self.valvula_registro_texto = tk.Text(
            tab, height=10, state="disabled", wrap="word",
            bg="#161b22", fg="#e6edf3", font=("Consolas", 10),
            borderwidth=0, padx=10, pady=8)
        self.valvula_registro_texto.pack(
            fill="both", expand=True, padx=12, pady=(6, 12))
        self._atualizar_aba_valvula()
        self.after(2000, self._valvula_refresh)

    def _atualizar_aba_valvula(self):
        if not hasattr(self, "valvula_registro_texto"):
            return
        ligada = valvula_ligada(getattr(self, "config", {}))
        self.valvula_status_var.set(
            "" if ligada else
            "A válvula está desligada por você: nenhuma "
            "proteção dela vai agir.")
        texto = "\n".join(linhas_registro_valvula(
            getattr(self, "config", {}).get("valvula_registro")))
        if texto != getattr(self, "_valvula_registro_mostrado", None):
            self._valvula_registro_mostrado = texto
            self.valvula_registro_texto.configure(state="normal")
            self.valvula_registro_texto.delete("1.0", "end")
            self.valvula_registro_texto.insert("1.0", texto)
            self.valvula_registro_texto.configure(state="disabled")

    def _valvula_refresh(self):
        try:
            self._atualizar_aba_valvula()
        except Exception:
            pass
        self.after(2000, self._valvula_refresh)

    def _salvar_config_arquivo(self):
        try:
            with open(CONFIG_FILE, "w", encoding="utf-8") as fh:
                json.dump(self.config, fh, ensure_ascii=False,
                          indent=2)
        except OSError:
            pass

    def _acionar_valvula(self, evento):
        """Evento da valvula, sempre na tela principal. Desenho
        novo: ignorado nao desliga nada; o aviso fica esperando
        na telinha de registro da aba Foco (a mesma onde aparece
        "Baixando atualizacao...") e nos pendentes, para o
        usuario ver depois. So o evento final (decima vez do
        mesmo problema) desliga a parte com problema. Nenhum
        pop-up rouba a tela no meio da partida."""
        if not evento:
            return
        registro = list(self.config.get("valvula_registro") or [])
        registro.append({"quando": time.time(),
                         "tipo": evento.get("tipo", ""),
                         "motivo": evento.get("motivo", ""),
                         "grave": bool(evento.get("grave")),
                         "ignorado": bool(evento.get("ignorado")),
                         "vezes": evento.get("vezes", 0)})
        self.config["valvula_registro"] = registro[-50:]
        pendentes = list(
            self.config.get("valvula_pendentes") or [])
        pendentes.append(evento.get("motivo", ""))
        self.config["valvula_pendentes"] = pendentes[-10:]
        acao = evento.get("acao")
        if acao == "limitador":
            self.config["limitador_cpu_ligado"] = False
            if hasattr(self, "cpu_on_var"):
                self.cpu_on_var.set(False)
        elif acao == "fundo":
            self.config["afinidade_ligada"] = False
            self.config["prioridade_disco_ligada"] = False
            if hasattr(self, "afinidade_var"):
                self.afinidade_var.set(False)
            if hasattr(self, "disco_var"):
                self.disco_var.set(False)
        self._salvar_config_arquivo()
        self.write_log("Válvula de escape: " + evento.get("motivo", ""))
        self._atualizar_aba_valvula()
        if acao in ("foco", "tudo") and \
                getattr(self, "focus_active", False):
            # restore() agenda _mostrar_pendentes_valvula: o aviso
            # aparece com o foco ja desligado, sem pop-up no meio
            # da partida.
            self.restore()

    def _mostrar_pendentes_valvula(self):
        if getattr(self, "_abertura_adiada_teste", False) or \
                getattr(self, "_teste_um_clique_ativo", False):
            # Teste de um clique rodando: aviso nenhum rouba a
            # tela; no fim o registro de antes e restaurado.
            self._pendentes_adiados_teste = True
            return
        if getattr(self, "focus_active", False):
            return
        if self._painel_interno_aberto() or \
                self.grab_current() is not None:
            self.after(1000, self._mostrar_pendentes_valvula)
            return
        pendentes = list(
            getattr(self, "config", {}).get("valvula_pendentes")
            or [])
        if not pendentes:
            return
        self.config["valvula_pendentes"] = []
        self._salvar_config_arquivo()
        messagebox.showinfo(
            "Válvula de escape",
            "A válvula de escape deixou este aviso para "
            "você:\n\n"
            + "\n\n".join(pendentes))

    # ----------------------------------------------------------
    # Vinculo de processo a perfil
    # ----------------------------------------------------------
    def _vinculos(self):
        return normalizar_vinculos_processo(
            getattr(self, "config", {}).get("vinculos_processo"),
            self.profiles)

    def _atualizar_vinculo_opcoes(self):
        if not hasattr(self, "vinculo_perfil_box"):
            return
        atual = self._vinculo_exibicao.get(
            self.vinculo_perfil_var.get())
        self._vinculo_exibicao = mapa_exibicao(
            list(self.profiles), 24)
        self.vinculo_perfil_box.configure(
            values=list(self._vinculo_exibicao))
        escolhido = atual if atual in self.profiles else \
            self._nome_perfil_atual()
        self.vinculo_perfil_var.set(next(
            exibido for exibido, completo
            in self._vinculo_exibicao.items()
            if completo == escolhido))
        vinculos = self._vinculos()
        self.vinculos_var.set(
            "Vinculados: " + "; ".join(
                f"{nome} -> {nome_exibicao(perfil, 30)}"
                for nome, perfil in sorted(vinculos.items()))
            if vinculos else "Nenhum aplicativo vinculado ainda.")

    def _nome_vinculo_digitado(self):
        nome = self.vinculo_processo_var.get().strip().lower()
        nome = os.path.basename(nome.replace("\\", "/"))
        if nome and not nome.endswith(".exe"):
            nome += ".exe"
        return nome

    def _vincular_processo(self):
        nome = self._nome_vinculo_digitado()
        perfil = self._vinculo_exibicao.get(
            self.vinculo_perfil_var.get())
        if len(nome) <= 4 or perfil not in self.profiles:
            messagebox.showinfo(
                "Modo Foco",
                "Escreva o nome do aplicativo (ex.: bf4.exe) e "
                "escolha o perfil para vincular.")
            return
        vinculos = self._vinculos()
        vinculos[nome] = perfil
        self.config["vinculos_processo"] = vinculos
        self._salvar_config_arquivo()
        self._atualizar_vinculo_opcoes()
        self.write_log(
            f"{nome} vinculado ao perfil "
            f"'{nome_exibicao(perfil, NOME_PERFIL_LIMITE_MENSAGEM)}'. "
            "Quando abrir, pergunto qual perfil usar.")

    def _remover_vinculo_processo(self):
        nome = self._nome_vinculo_digitado()
        vinculos = self._vinculos()
        if nome not in vinculos:
            messagebox.showinfo(
                "Modo Foco",
                "Escreva o nome de um aplicativo vinculado para "
                "remover o vínculo dele.")
            return
        del vinculos[nome]
        self.config["vinculos_processo"] = vinculos
        self._salvar_config_arquivo()
        self._atualizar_vinculo_opcoes()
        self.write_log(f"Vínculo de {nome} removido.")

    def _proxima_oferta_vinculo(self):
        fila = getattr(self, "_fila_ofertas_vinculo", [])
        if getattr(self, "_abertura_adiada_teste", False) or \
                getattr(self, "_teste_um_clique_ativo", False):
            return
        if fila and not self.focus_active and \
                not getattr(self, "_oferta_vinculo_aberta", False):
            nome, perfil = fila.pop(0)
            self._oferecer_vinculo(nome, perfil)

    def _oferecer_vinculo(self, nome, perfil_sugerido):
        """Processo vinculado abriu: pergunta TODA VEZ qual perfil
        usar, com o de prioridade junto. Nada ativa sem aceitar."""
        if getattr(self, "_abertura_adiada_teste", False) or \
                getattr(self, "_teste_um_clique_ativo", False):
            fila = getattr(self, "_fila_ofertas_vinculo", None)
            if fila is None:
                fila = self._fila_ofertas_vinculo = []
            if (nome, perfil_sugerido) not in fila:
                fila.append((nome, perfil_sugerido))
            return
        if self.focus_active or self._oferta_vinculo_aberta:
            return
        self._oferta_vinculo_aberta = True
        self.deiconify()
        self.lift()
        dialog = tk.Toplevel(self)
        dialog.title("Aplicativo vinculado abriu")
        dialog.geometry("440x250")
        dialog.transient(self)
        rotulo = ttk.Label(
            dialog, justify="left", padding=(14, 12),
            text=f"{nome} abriu. Quer ativar o foco com qual "
                 "perfil? O perfil de prioridade ligado a ele "
                 "vem marcado junto, e dá para trocar.")
        rotulo.pack(anchor="w", fill="x")
        self._registrar_texto_reativo(rotulo, margem=120)
        mapa_foco = mapa_exibicao(list(self.profiles), 30)
        var_foco = tk.StringVar(value=next(
            exibido for exibido, completo in mapa_foco.items()
            if completo == perfil_sugerido))
        linha = ttk.Frame(dialog, padding=(14, 4))
        linha.pack(fill="x")
        ttk.Label(linha, text="Perfil de foco:").pack(side="left")
        box_foco = ttk.Combobox(
            linha, textvariable=var_foco, state="readonly",
            width=28, values=list(mapa_foco))
        box_foco.pack(side="left", padx=6)
        opcoes_prio = ["Nenhum"] + list(
            self.priority_data["profiles"])
        var_prio = tk.StringVar(value="Nenhum")
        linha2 = ttk.Frame(dialog, padding=(14, 4))
        linha2.pack(fill="x")
        ttk.Label(linha2, text="Perfil de prioridade:").pack(
            side="left")
        box_prio = ttk.Combobox(
            linha2, textvariable=var_prio, state="readonly",
            width=28, values=opcoes_prio)
        box_prio.pack(side="left", padx=6)

        def sincronizar_prio(_evento=None):
            # Pai marcado, filho junto: prioridade ligada ao
            # perfil de foco escolhido ja vem selecionada.
            perfil = mapa_foco.get(var_foco.get())
            ligadas = prioridades_ligadas_ao_perfil(
                self.priority_data, perfil)
            var_prio.set(ligadas[0] if ligadas else "Nenhum")

        sincronizar_prio()
        box_foco.bind("<<ComboboxSelected>>", sincronizar_prio)

        def fechar():
            self._oferta_vinculo_aberta = False
            dialog.destroy()
            if not getattr(self, "_oferta_aceitando", False):
                self.after(60, self._proxima_oferta_vinculo)

        def aceitar():
            perfil = mapa_foco.get(var_foco.get())
            prioridade = var_prio.get()
            # A escolha da oferta manda nesta sessao, inclusive
            # "Nenhum": sem isso o auto-aplicador de 30s anulava
            # a escolha e aplicava o ligado de qualquer jeito.
            self._prioridade_sessao = (
                prioridade
                if prioridade in self.priority_data["profiles"]
                else "")
            self._aplicativo_vinculo_sessao = nome
            self._oferta_aceitando = True
            fechar()
            if perfil in self.profiles:
                self._definir_opcoes_perfil(perfil)
                self.apply_profile_checks()
            if prioridade in self.priority_data["profiles"]:
                self._definir_opcoes_prio(prioridade)
                self._prio_profile_selected()
                self._prioridade_sessao = prioridade
            self.activate()
            self._oferta_aceitando = False
            self.after(60, self._proxima_oferta_vinculo)

        botoes = ttk.Frame(dialog, padding=14)
        botoes.pack(fill="x")
        ttk.Button(botoes, text="Ativar com este perfil",
                   style="Accent.TButton",
                   command=aceitar).pack(side="left", padx=4)
        ttk.Button(botoes, text="Agora não",
                   command=fechar).pack(side="left", padx=4)
        dialog.protocol("WM_DELETE_WINDOW", fechar)
        dialog.bind("<Escape>", lambda _e: fechar())

    # ----------------------------------------------------------
    # Assistente inicial
    # ----------------------------------------------------------
    def _assistente_inicial_se_preciso(self):
        if getattr(self, "_abertura_adiada_teste", False):
            # Nao grava versao apresentada: a apresentacao real
            # continua pendente para depois do teste.
            self._assistente_adiado_teste = True
            return
        if getattr(self, "focus_active", False):
            return
        apresentada = self.config.get(
            "assistente_versao_apresentada")
        if not apresentada and not self._instalacao_pura:
            # Ja usava o aplicativo antes do assistente existir:
            # e atualizacao, apresenta so o que mudou.
            apresentada = "1.13.0.0"
        etapas = etapas_assistente(
            apresentada, instalacao_pura=self._instalacao_pura)
        if etapas:
            self._abrir_assistente(etapas)

    def _abrir_assistente(self, etapas):
        """Assistente dentro da propria janela, nao janela a parte.

        Cartao acolhedor sobre as abas, na parte de baixo da
        janela principal, com o aplicativo visivel ao redor: o
        cabecalho, as abas e o topo da aba do item continuam a
        vista atras do cartao. O assistente explica cada coisa
        da aba, um item por vez: Continuar avanca para o
        proximo item da mesma aba, Pular etapa pula a aba
        inteira para a proxima, Pular assistente encerra tudo.
        A aba certa fica atras do cartao em cada item."""
        etapas = list(etapas or ())
        if not etapas:
            return
        if getattr(self, "_assistente_aberto", False):
            return
        if getattr(self, "_painel_atalho", None) is not None:
            self._fila_paineis_internos.append(
                lambda: self._abrir_assistente(etapas))
            return
        self._assistente_aberto = True
        fundo = "#161b22"
        painel = tk.Frame(
            self, bg=fundo, bd=0, highlightthickness=2,
            highlightbackground="#58a6ff",
            highlightcolor="#58a6ff")
        self._painel_assistente = painel
        # Sobre as abas, encostado embaixo, com respiro dos lados:
        # o aplicativo continua visivel ao redor do cartao.
        painel.place(relx=0.5, rely=0.985, anchor="s",
                     relwidth=0.9)
        painel.lift()
        estado = {"indice": 0, "encerrado": False}
        passo_var = tk.StringVar(value="")
        titulo_var = tk.StringVar(value="")
        texto_var = tk.StringVar(value="")
        pontos_var = tk.StringVar(value="")
        saudacao = (
            "Que bom te ver por aqui!"
            if etapas[0].get("chave") == "bem_vindo"
            else "Olha o que chegou de novo!")
        topo = tk.Frame(painel, bg=fundo)
        topo.pack(fill="x", padx=18, pady=(12, 0))
        tk.Label(topo, text=saudacao, bg=fundo,
                 fg="#58a6ff",
                 font=("Segoe UI", 10, "bold")).pack(side="left")
        tk.Label(topo, textvariable=pontos_var, bg=fundo,
                 fg="#58a6ff",
                 font=("Segoe UI", 9)).pack(side="left", padx=(12, 0))
        tk.Label(topo, textvariable=passo_var, bg=fundo,
                 fg="#8b949e",
                 font=("Segoe UI", 9)).pack(side="right")
        tk.Label(painel, textvariable=titulo_var, bg=fundo,
                 fg="#e6edf3", justify="left",
                 font=("Segoe UI", 14, "bold")).pack(
                     anchor="w", padx=18, pady=(4, 0))
        corpo = tk.Label(painel, textvariable=texto_var,
                         bg=fundo, fg="#c9d1d9", justify="left",
                         wraplength=420,
                         font=("Segoe UI", 10))
        corpo.pack(anchor="w", fill="x", padx=18, pady=(3, 0))

        def ajustar_texto(event=None):
            # O texto acompanha a largura do cartao: encolheu a
            # janela, a palavra desce em vez de cortar.
            largura = painel.winfo_width()
            if largura > 80:
                corpo.configure(wraplength=largura - 36)

        painel.bind("<Configure>", ajustar_texto)
        def mostrar():
            etapa = etapas[estado["indice"]]
            posicao, total_aba = posicao_na_aba_assistente(
                etapas, estado["indice"])
            passo_var.set(
                f"Aba {etapa['aba']} · item {posicao} de "
                f"{total_aba} nesta aba")
            titulo_var.set(etapa["titulo"])
            texto_var.set(etapa["texto"])
            abas_da_volta = []
            for item in etapas:
                if item["aba"] not in abas_da_volta:
                    abas_da_volta.append(item["aba"])
            atual = abas_da_volta.index(etapa["aba"])
            pontos_var.set(
                "● " * (atual + 1)
                + "○ " * (len(abas_da_volta) - atual - 1))
            aba = getattr(self, "_abas", {}).get(etapa["aba"])
            if aba is not None:
                self.notebook.select(aba)
            # A aba trocou atras; o cartao continua na frente.
            painel.lift()
            ajustar_texto()
            continuar.configure(
                text="Concluir" if estado["indice"] == len(etapas) - 1
                else "Continuar")

        def encerrar():
            if estado["encerrado"]:
                return
            estado["encerrado"] = True
            self.config["assistente_versao_apresentada"] = \
                versao_apresentada_apos(etapas)
            self._salvar_config_arquivo()
            self._assistente_aberto = False
            self._painel_assistente = None
            self._fechar_assistente_sem_gravar = None
            painel.destroy()
            self._proximo_painel_interno()

        def fechar_sem_gravar():
            # Teste de um clique adiou o assistente: fechar aqui
            # nao e Pular nem Concluir, entao a versao
            # apresentada nao e gravada e ele volta depois.
            if estado["encerrado"]:
                return
            estado["encerrado"] = True
            self._assistente_aberto = False
            self._painel_assistente = None
            self._fechar_assistente_sem_gravar = None
            painel.destroy()

        self._fechar_assistente_sem_gravar = fechar_sem_gravar

        def avancar():
            # Continuar: proxima coisa, ainda nesta aba
            # enquanto houver o que explicar nela.
            destino = proximo_item_assistente(
                etapas, estado["indice"])
            if destino is None:
                encerrar()
            else:
                estado["indice"] = destino
                mostrar()

        def pular_aba():
            # Pular etapa: pula a explicacao da aba inteira e
            # vai para a proxima aba. Na ultima, encerra.
            destino = pular_aba_assistente(
                etapas, estado["indice"])
            if destino is None:
                encerrar()
            else:
                estado["indice"] = destino
                mostrar()

        botoes = tk.Frame(painel, bg=fundo)
        botoes.pack(fill="x", padx=18, pady=(8, 14))

        def botao(texto, comando, destaque=False):
            return tk.Button(
                botoes, text=texto, command=comando,
                bg="#1f6feb" if destaque else "#21262d",
                fg="white" if destaque else "#e6edf3",
                activebackground="#388bfd" if destaque else "#30363d",
                activeforeground="white",
                font=("Segoe UI", 10, "bold" if destaque else "normal"),
                relief="flat", bd=0, padx=12, pady=6,
                cursor="hand2")

        pular_tudo = botao("Pular assistente", encerrar)
        pular_tudo.pack(side="left", padx=(0, 6))
        pular_etapa = botao("Pular etapa", pular_aba)
        pular_etapa.pack(side="left", padx=6)
        continuar = botao("Continuar", avancar, destaque=True)
        continuar.pack(side="right", padx=(6, 0))
        for widget in (painel, pular_tudo, pular_etapa, continuar):
            widget.bind("<Escape>", lambda _e: encerrar())
        mostrar()
        continuar.focus_set()

    # ----------------------------------------------------------
    # Afinidade e prioridade de disco do fundo
    # ----------------------------------------------------------
    def _fundo_worker(self, generation=None):
        """Durante o foco, fundo fora do perfil pode morar em
        poucos nucleos e esperar mais na fila do disco. Cada um
        nasce desligado, original e lido antes de mexer e tudo
        restaura ao desativar, desligar a opcao ou entrar no
        perfil. Na duvida (sem original legivel), nao mexe."""
        aplicados = {}
        sistema = {}
        cache = {}

        def restaurar(pid, dados, peca=None):
            if peca in (None, "afinidade") and \
                    dados.get("afinidade") is not None:
                definir_afinidade(pid, dados["afinidade"])
                dados["afinidade"] = None
                dados["mascara"] = None
            if peca in (None, "disco") and \
                    dados.get("disco") is not None:
                definir_prioridade_disco(pid, dados["disco"])
                dados["disco"] = None

        try:
            while getattr(self, "guard_on", False) and \
                    generation == getattr(
                        self, "_guard_generation", None):
                time.sleep(2)
                if not getattr(self, "guard_on", False) or \
                        generation != getattr(
                            self, "_guard_generation", None):
                    break
                try:
                    config = getattr(self, "config", None) or {}
                    quer_afinidade = bool(
                        config.get("afinidade_ligada", False))
                    quer_disco = bool(config.get(
                        "prioridade_disco_ligada", False))
                    if not quer_afinidade and not quer_disco:
                        for pid, dados in list(aplicados.items()):
                            restaurar(pid, dados)
                        aplicados.clear()
                        continue
                    processes = list_processes(cache=cache)
                    by_pid = {p["pid"]: p for p in processes}
                    cache = {pid: v for pid, v in cache.items()
                             if pid in by_pid}
                    allowed = expand_webview_allowed(
                        set(getattr(self, "guard_allowed", set())),
                        getattr(self, "groups", []))
                    base, fisicos, logicos = base_teto_cpu()
                    mascara = mascara_nucleos_fundo(
                        config.get("afinidade_nucleos_fundo", 2),
                        fisicos or base, logicos)
                    for proc in processes:
                        if sistema.get(proc["pid"]) is None:
                            sistema[proc["pid"]] = \
                                leitura_auxiliar_segura(
                                    process_is_system, None,
                                    proc["pid"])
                        proc["is_system"] = sistema.get(proc["pid"])
                        proc["parent_lower"] = by_pid.get(
                            proc.get("parent", 0), {}).get(
                                "lower", "")
                    sistema = {pid: v for pid, v in sistema.items()
                               if pid in by_pid}
                    vivos_ajustaveis = set()
                    for proc in processes:
                        if not pode_limitar(proc, allowed, by_pid):
                            continue
                        pid = proc["pid"]
                        vivos_ajustaveis.add(pid)
                        dados = aplicados.setdefault(
                            pid, {"afinidade": None, "disco": None})
                        if quer_afinidade and \
                                dados["afinidade"] is None:
                            original = afinidade_atual(pid)
                            if original and definir_afinidade(
                                    pid, mascara):
                                dados["afinidade"] = original
                                dados["mascara"] = mascara
                        elif quer_afinidade and \
                                dados.get("mascara") != mascara:
                            if definir_afinidade(pid, mascara):
                                dados["mascara"] = mascara
                        elif not quer_afinidade:
                            restaurar(pid, dados, "afinidade")
                        if quer_disco and dados["disco"] is None:
                            original = prioridade_disco_atual(pid)
                            if original is not None and \
                                    definir_prioridade_disco(
                                        pid, IO_PRIORITY_LOW):
                                dados["disco"] = original
                        elif not quer_disco:
                            restaurar(pid, dados, "disco")
                    for pid in list(aplicados):
                        if pid not in vivos_ajustaveis:
                            if pid in by_pid:
                                restaurar(pid, aplicados[pid])
                            del aplicados[pid]
                except Exception as exc:
                    evento = self.valvula.registrar_erro(
                        f"fundo:{type(exc).__name__}",
                        time.time(), impede_vigilancia=True,
                        parte="fundo")
                    if evento:
                        self.after(0, self._acionar_valvula, evento)
        finally:
            for pid, dados in list(aplicados.items()):
                restaurar(pid, dados)

    # Seletor de perfil mostra o nome cortado (nome_exibicao), mas
    # por dentro quem manda e o nome completo: o mapa traduz o
    # texto da caixinha de volta para o perfil de verdade.
    def _definir_opcoes_perfil(self, selecionado):
        if selecionado in self.profiles and \
                getattr(self, "config", None) is not None:
            if self.config.get("perfil_foco_selecionado") != \
                    selecionado:
                self.config["perfil_foco_selecionado"] = selecionado
                self._salvar_config_arquivo()
        self._perfil_exibicao = mapa_exibicao(
            list(self.profiles), NOME_PERFIL_LIMITE_FOCO)
        if selecionado not in self.profiles:
            selecionado = next(iter(self.profiles))
        self.profile_box.configure(values=list(self._perfil_exibicao))
        self.profile_var.set(next(
            exibido for exibido, completo in self._perfil_exibicao.items()
            if completo == selecionado))
        if hasattr(self, "vinculo_perfil_box"):
            self._atualizar_vinculo_opcoes()

    def _nome_perfil_atual(self):
        exibido = self.profile_var.get()
        return getattr(self, "_perfil_exibicao", {}).get(exibido, exibido)

    def _definir_opcoes_prio(self, selecionado):
        self._prio_exibicao = mapa_exibicao(
            list(self.priority_data["profiles"]),
            NOME_PERFIL_LIMITE_PRIORIDADE)
        if selecionado not in self.priority_data["profiles"]:
            selecionado = next(iter(self.priority_data["profiles"]))
        self.prio_profile_box.configure(values=list(self._prio_exibicao))
        self.prio_profile_var.set(next(
            exibido for exibido, completo in self._prio_exibicao.items()
            if completo == selecionado))

    def _nome_prio_atual(self):
        exibido = self.prio_profile_var.get()
        return getattr(self, "_prio_exibicao", {}).get(exibido, exibido)

    def build_priority_tab(self, tab):
        self._rotulo_explicativo(
            tab, chave="prioridade_aplicativos", margem=50, padding=(10, 10),
            text="Aplicativos rodando agora. Marque os que quer "
                 "ajustar, escolha o nível de cada um e clique em "
                 "Aplicar prioridade. O perfil salvo é reaplicado "
                 "sozinho a cada 30 segundos somente durante o "
                 "foco; sem foco, nada é reaplicado. Tempo real "
                 "pode travar o PC: use só se souber o que está "
                 "fazendo.")
        top = ttk.Frame(tab, padding=(10, 0))
        top.pack(fill="x")
        ttk.Label(top, text="Perfil de prioridade:").pack(side="left")
        self.prio_profile_var = tk.StringVar(value="Padrao")
        self._prio_exibicao = {"Padrao": "Padrao"}
        self.prio_profile_box = ttk.Combobox(
            top, textvariable=self.prio_profile_var, state="readonly",
            width=NOME_PERFIL_LIMITE_PRIORIDADE, values=["Padrao"])
        self.prio_profile_box.pack(side="left", padx=6)
        self.prio_profile_box.bind(
            "<<ComboboxSelected>>", lambda _e: self._prio_profile_selected())
        ttk.Button(top, text="Salvar perfil",
                   command=self.save_priority_profile).pack(side="left", padx=3)
        ttk.Button(top, text="Novo perfil",
                   command=self.new_priority_profile).pack(side="left", padx=3)
        ttk.Button(top, text="Excluir perfil",
                   command=self.delete_priority_profile).pack(side="left", padx=3)
        compartilhar = ttk.Frame(tab, padding=(10, 4, 10, 0))
        compartilhar.pack(fill="x")
        ttk.Button(compartilhar, text="Exportar perfil",
                   command=lambda: self.exportar_perfil("prioridade")
                   ).pack(side="left", padx=3)
        ttk.Button(compartilhar, text="Importar perfil",
                   command=self.importar_perfil).pack(side="left", padx=3)
        self._rotulo_explicativo(
            tab, chave="prioridade_compartilhar", margem=50,
            padding=(10, 2),
            text="Exportar abre a lista de todos os perfis, de "
                 "prioridade e de foco, para você marcar os que quer, "
                 "do jeito que estão salvos. Dá para juntar os "
                 "marcados num arquivo só ou gerar um arquivo para "
                 "cada perfil. Importar lê arquivo de um perfil ou "
                 "de vários juntos, e vínculo pode apontar para "
                 "perfil que veio no mesmo arquivo. Só entra "
                 "aplicativo que o Modo Foco já conhece e nível que "
                 "existe; se um perfil estiver errado, o arquivo "
                 "inteiro é recusado com o motivo, sem mexer nos "
                 "seus perfis. Perfil de foco leva junto os "
                 "aplicativos vinculados a ele.")
        self._rotulo_explicativo(
            tab, chave="prioridade_perfis_ligados", margem=50, padding=(10, 8, 10, 0),
            text="Usar este perfil de prioridade junto com estes "
                 "perfis de foco (pode marcar vários):")
        self.prio_link_frame = ttk.Frame(tab, padding=(10, 2))
        self.prio_link_frame.pack(fill="x")
        bar = ttk.Frame(tab, padding=(10, 6, 10, 0))
        bar.pack(fill="x")
        ttk.Button(bar, text="Aplicar prioridade", style="Accent.TButton",
                   command=self.apply_priority).pack(side="left")
        container = ttk.Frame(tab, padding=10)
        container.pack(fill="both", expand=True)
        self.prio_canvas = tk.Canvas(container, highlightthickness=0,
                                     bg="#0d1117", height=120)
        scrollbar = ttk.Scrollbar(container, orient="vertical",
                                  command=self.prio_canvas.yview)
        self.prio_frame = ttk.Frame(self.prio_canvas)
        self.prio_frame.bind(
            "<Configure>",
            lambda _e: self.prio_canvas.configure(
                scrollregion=self.prio_canvas.bbox("all")))
        janela_prio = self.prio_canvas.create_window(
            (0, 0), window=self.prio_frame, anchor="nw")
        self.prio_canvas.bind(
            "<Configure>",
            lambda e: self.prio_canvas.itemconfigure(janela_prio,
                                                     width=e.width))
        self.prio_canvas.configure(yscrollcommand=scrollbar.set)
        self.prio_canvas.bind("<Enter>", lambda _e: self.prio_canvas.bind_all(
            "<MouseWheel>",
            lambda e: self.prio_canvas.yview_scroll(-int(e.delta / 120), "units")))
        self.prio_canvas.pack(side="left", fill="both", expand=True)
        scrollbar.pack(side="right", fill="y")
        self.prio_rows = {}
        data = {}
        try:
            with open(PRIORITY_FILE, encoding="utf-8") as fh:
                data = json.load(fh)
        except Exception:
            pass
        self.priority_data = migrate_priority_data(data)
        self.priority_profile = self.priority_data["profiles"][
            self.priority_data["selected"]]
        self._definir_opcoes_prio(self.priority_data["selected"])
        self._rebuild_prio_links()
        self.refresh_priority()

    def refresh_priority(self):
        # So aplicativo do usuario: processo do Windows, servico e
        # hospedeiro de sistema nao aparece e nao e selecionavel.
        groups = {}
        for proc in list_processes():
            if proc["pid"] in (os.getpid(), os.getppid()):
                continue
            # So aplicativo conhecido da lista fechada, igual a aba Foco.
            # Sistema, driver, AMD, SmartScreen e afins nunca aparecem.
            if proc["lower"] not in CLOSEABLE or proc["lower"] in PROTECTED:
                continue
            group = groups.setdefault(proc["lower"], {
                "name": proc["name"], "pids": [], "memory": 0,
                "path": proc["path"]})
            group["pids"].append(proc["pid"])
            group["memory"] += proc["memory"]
        # So redesenha se o conjunto de aplicativos mudou. Redesenhar
        # a cada 4 segundos fechava a selecao de nivel aberta e fazia
        # a lista piscar.
        signature = tuple(sorted(groups))
        if signature == getattr(self, "_prio_signature", None):
            for lower, group in groups.items():
                row = self.prio_rows.get(lower)
                if row:
                    self.prio_rows[lower] = (row[0], row[1], group["pids"])
            return
        self._prio_signature = signature
        previous = {lower: (check.get(), level.get())
                    for lower, (check, level, _p) in self.prio_rows.items()}
        scroll = self.prio_canvas.yview()[0]
        for child in self.prio_frame.winfo_children():
            child.destroy()
        self.prio_rows = {}
        for group in sorted(groups.values(), key=lambda g: -g["memory"]):
            row = ttk.Frame(self.prio_frame)
            row.pack(fill="x", pady=1)
            lower = group["name"].lower()
            check = tk.BooleanVar(
                value=previous.get(lower, (lower in self.priority_profile, "Alta"))[0])
            mb = group["memory"] / (1024 * 1024)
            ttk.Checkbutton(
                row, variable=check,
                text=(f"{group['name']}"
                      + (f"  -  {publisher_of(group.get('path', ''))}"
                         if publisher_of(group.get("path", "")) else "")
                      + f"  -  {mb:.0f} MB  ({len(group['pids'])} parte(s) aberta(s))"),
                width=52).pack(side="left")
            level = tk.StringVar(
                value=previous.get(lower, (False, self.priority_profile.get(lower, "Alta")))[1])
            ttk.Combobox(row, textvariable=level, state="readonly", width=18,
                         values=list(PRIORITY_LEVELS)).pack(side="left", padx=6)
            self.prio_rows[group["name"].lower()] = (check, level, group["pids"])
        self.prio_canvas.yview_moveto(scroll)


    def _save_priority_data(self):
        try:
            with open(PRIORITY_FILE, "w", encoding="utf-8") as fh:
                json.dump(self.priority_data, fh, ensure_ascii=False, indent=2)
            return True
        except OSError:
            return False

    def _rebuild_prio_links(self):
        for child in self.prio_link_frame.winfo_children():
            child.destroy()
        self.prio_link_vars = {}
        current = self._nome_prio_atual()
        for focus in self.profiles:
            var = tk.BooleanVar(
                value=current in self.priority_data["links"].get(focus, []))
            self.prio_link_vars[focus] = var
            ttk.Checkbutton(
                self.prio_link_frame, variable=var,
                text=nome_exibicao(focus, NOME_PERFIL_LIMITE_VINCULO),
                            command=self._prio_link_changed).pack(
                                side="left", padx=6)

    def _prio_link_changed(self):
        current = self._nome_prio_atual()
        for focus, var in self.prio_link_vars.items():
            linked = self.priority_data["links"].setdefault(focus, [])
            if var.get() and current not in linked:
                linked.append(current)
            elif not var.get() and current in linked:
                linked.remove(current)
        self._save_priority_data()
        self.write_log(
            f"Vinculos de '{nome_exibicao(current, NOME_PERFIL_LIMITE_MENSAGEM)}'"
            " atualizados.")

    def _prio_profile_selected(self):
        self._prioridade_sessao = None
        name = self._nome_prio_atual()
        self.priority_data["selected"] = name
        self.priority_profile = self.priority_data["profiles"].get(name, {})
        self._save_priority_data()
        self._prio_signature = None
        self.prio_rows = {}
        self._rebuild_prio_links()
        self.refresh_priority()

    def new_priority_profile(self):
        # Dialogo proprio (nao o askstring pronto) para o campo de
        # nome nascer com a mesma validacao de texto dos outros.
        dialog = tk.Toplevel(self)
        dialog.title("Novo perfil de prioridade")
        dialog.geometry("320x140")
        ttk.Label(dialog, text="Nome do perfil:", padding=10).pack(
            anchor="w")
        entry = ttk.Entry(dialog)
        aplicar_validacao_entrada(entry, "texto")
        entry.pack(fill="x", padx=10)
        entry.focus_set()

        def create():
            name = entry.get().strip()
            dialog.destroy()
            if not name:
                return
            self.priority_data["profiles"].setdefault(name, {})
            self._definir_opcoes_prio(name)
            self._prio_profile_selected()

        row = ttk.Frame(dialog)
        row.pack(pady=10)
        ttk.Button(row, text="Criar", command=create).pack(
            side="left", padx=4)
        ttk.Button(row, text="Cancelar",
                   command=dialog.destroy).pack(side="left", padx=4)
        entry.bind("<Return>", lambda _e: create())
        dialog.bind("<Escape>", lambda _e: dialog.destroy())

    def delete_priority_profile(self):
        name = self._nome_prio_atual()
        if len(self.priority_data["profiles"]) <= 1:
            messagebox.showinfo("Modo Foco", "Precisa sobrar pelo menos um perfil.")
            return
        if not messagebox.askyesno(
                "Excluir perfil",
                f"Excluir '{nome_exibicao(name, NOME_PERFIL_LIMITE_MENSAGEM)}'?"):
            return
        del self.priority_data["profiles"][name]
        for linked in self.priority_data["links"].values():
            if name in linked:
                linked.remove(name)
        first = next(iter(self.priority_data["profiles"]))
        self._definir_opcoes_prio(first)
        self._prio_profile_selected()

    def save_priority_profile(self):
        # Salva os marcados com o nivel de cada um. Desmarcar e salvar
        # de novo tira do perfil. O perfil e reaplicado sozinho a
        # cada 30 segundos somente durante o foco.
        # Aplicativo fechado nao aparece na lista e nao pode
        # sumir do perfil ao salvar outra coisa: preserva quem
        # nao esta rodando, desmarcar so tira quem esta visivel.
        anterior = self.priority_data["profiles"].get(
            self._nome_prio_atual(), {})
        self.priority_profile = {
            lower: level
            for lower, level in anterior.items()
            if lower not in self.prio_rows}
        self.priority_profile.update({
            lower: level.get()
            for lower, (check, level, _p) in self.prio_rows.items()
            if check.get()})
        self.priority_data["profiles"][self._nome_prio_atual()] = \
            self.priority_profile
        self.priority_data["selected"] = self._nome_prio_atual()
        if not self._save_priority_data():
            messagebox.showerror("Modo Foco", "Nao consegui salvar o Perfil de Prioridade.")
            return
        self.write_log(
            f"Perfil de Prioridade salvo com {len(self.priority_profile)} aplicativo(s).")
        messagebox.showinfo(
            "Modo Foco",
            f"Perfil de Prioridade salvo com {len(self.priority_profile)} aplicativo(s).\n"
            "Ele e reaplicado sozinho a cada 30 segundos "
            "somente durante o foco. Sem foco, nada e "
            "reaplicado.\n"
            "Para mudar, ajuste as marcacoes e salve de novo.")

    def apply_priority(self):
        chosen = [(lower, level.get(), pids)
                  for lower, (check, level, pids) in self.prio_rows.items()
                  if check.get()]
        if not chosen:
            messagebox.showinfo("Modo Foco", "Marque pelo menos um aplicativo.")
            return
        if any(level == "Tempo real" for _l, level, _p in chosen):
            if not messagebox.askyesno(
                    "Modo Foco",
                    "Tempo real pode travar o PC inteiro. Aplicar mesmo assim?"):
                return
        applied = failed = 0
        for _lower, level, pids in chosen:
            for pid in pids:
                if set_priority(pid, PRIORITY_LEVELS[level]):
                    applied += 1
                else:
                    failed += 1
        self.write_log(f"Prioridade aplicada em {applied} parte(s) de aplicativo(s)"
                       + (f", {failed} recusado(s) pelo Windows." if failed else "."))
        messagebox.showinfo(
            "Modo Foco",
            f"Prioridade aplicada em {applied} parte(s) de aplicativo(s)."
            + (f"\n{failed} recusado(s) pelo Windows." if failed else ""))


    def update_ram(self):
        status = ram_status()
        if status:
            total, used, free, percent = status
            self.ram_var.set(f"RAM {used:.1f} de {total:.1f} GB  |  livre {free:.1f} GB  ({percent}%)")
        self.after(2000, self.update_ram)

    def write_log(self, text):
        self.log.configure(state="normal")
        self.log.insert("end", text + "\n")
        self.log.see("end")
        self.log.configure(state="disabled")

    def auto_refresh(self):
        # Lista em tempo real: confere a cada 4 segundos e so redesenha se algo mudou.
        try:
            processes = list_processes()
            windows = visible_windows()
            groups = group_apps(processes, windows)
            oculto_mb = sum(
                d["memory"] for d in webview_diagnostico(processes)
                if not d["visible"]) / (1024 * 1024)
            signature = self._assinatura(groups, oculto_mb)
            if signature != getattr(self, "_signature", None):
                self.refresh(groups=groups, signature=signature,
                             quiet=True, webview_oculto_mb=oculto_mb)
            self.refresh_priority()
            atuais = {p["lower"] for p in processes}
            abertos = vinculos_que_abriram(
                getattr(self, "_processos_vistos", None), atuais,
                self._vinculos())
            self._processos_vistos = atuais
            if abertos and not self.focus_active:
                fila = getattr(self, "_fila_ofertas_vinculo", None)
                if fila is None:
                    fila = self._fila_ofertas_vinculo = []
                fila.extend(abertos)
                self.after(0, self._proxima_oferta_vinculo)
                # O aplicativo vinculado ja gera a oferta do
                # vinculo: nao oferecer ativar de novo por ele.
            else:
                self._check_game_started(groups, atuais)
        except Exception:
            pass
        self.after(4000, self.auto_refresh)

    def _check_game_started(self, groups, atuais=None):
        # Opcao nas Configuracoes: jogo conhecido abriu, oferece
        # ativar o foco na hora (com a mesma confirmacao de sempre).
        # Desativar ao fechar vale para qualquer aplicativo
        # vinculado ao perfil em uso, conferido em todos os
        # processos, nao so na lista de quem pode fechar: jogo
        # novo vinculado nao esta na lista e mesmo assim conta.
        current = {g["lower"] for g in groups}
        started = newly_started_games(getattr(self, "_games_seen", set()),
                                      current)
        self._games_seen = current & GAME_EXES
        config = getattr(self, "config", None) or {}
        if (started and not self.focus_active
                and not getattr(self, "_oferta_vinculo_aberta", False)
                and config.get("ativar_ao_abrir_jogo")):
            self.deiconify()
            self.lift()
            self.activate()
        if (self.focus_active
                and config.get("restaurar_ao_fechar_jogo")):
            rodando = ({str(n).lower() for n in atuais}
                       if atuais is not None else current)
            vinculados = aplicativos_para_desativar_ao_fechar(
                self._vinculos(), self._nome_perfil_atual(),
                getattr(self, "_aplicativo_vinculo_sessao", None))
            if vinculados & rodando:
                self._vinculado_sumiu_checks = 0
                self._vinculado_foi_visto = True
            elif getattr(self, "_vinculado_foi_visto", False):
                self._vinculado_sumiu_checks = getattr(
                    self, "_vinculado_sumiu_checks", 0) + 1
                if self._vinculado_sumiu_checks >= 2:
                    self._vinculado_foi_visto = False
                    self._vinculado_sumiu_checks = 0
                    self.restore()
        else:
            self._vinculado_foi_visto = False
            self._vinculado_sumiu_checks = 0

    @staticmethod
    def _assinatura(groups, webview_oculto_mb=0):
        return tuple(sorted(
            (g["lower"], len(g["pids"]), g["has_window"],
             round(g["memory"] / (50 * 1024 * 1024)),
             tuple(f["lower"] for f in g.get("filhos", [])))
            for g in groups)) + (round(webview_oculto_mb / 50),)

    def refresh(self, groups=None, signature=None, quiet=False,
                webview_oculto_mb=None):
        # Preserva as marcacoes manuais do usuario ao redesenhar a lista.
        previous = {lower: var.get() for lower, var in self.check_vars.items()}
        scroll = self.canvas.yview()[0] if hasattr(self, "canvas") else 0
        for child in self.list_frame.winfo_children():
            child.destroy()
        self.check_vars = {}
        if groups is None:
            processes = list_processes()
            windows = visible_windows()
            groups = group_apps(processes, windows)
            webview_oculto_mb = sum(
                d["memory"] for d in webview_diagnostico(processes)
                if not d["visible"]) / (1024 * 1024)
            signature = self._assinatura(groups, webview_oculto_mb)
        if webview_oculto_mb is not None:
            self._webview_oculto_mb = webview_oculto_mb
        self.groups = groups
        self._signature = signature
        allowed = expand_webview_allowed(
            with_dependencies(self.profiles.get(self._nome_perfil_atual(), [])),
            groups)
        # Primeiro cria todas as variaveis: saber quem esta marcado
        # decide quais filhos aparecem embaixo de cada pai.
        valores = {}
        for group in self.groups:
            lower = group["lower"]
            valores[lower] = previous[lower] if lower in previous \
                else lower in allowed
            self.check_vars[lower] = tk.BooleanVar(value=valores[lower])
        travados = ajudantes_travados(
            self.groups,
            [nome for nome, marcado in valores.items() if marcado])
        for group in self.groups:
            lower = group["lower"]
            var = self.check_vars[lower]
            mb = group["memory"] / (1024 * 1024)
            if group.get("is_webview"):
                kind = ("sem aplicativo principal aberto, fecha sozinho"
                        if group.get("orphan")
                        else "fecha junto com o aplicativo principal")
            else:
                kind = "janela aberta" if group["has_window"] else "segundo plano / ícone oculto"
            publisher = publisher_of(group.get("path", ""))
            who = f"  -  {publisher}" if publisher else ""
            label = (f"{group['name']}{who}  -  {mb:.0f} MB  -  {kind}  "
                     f"({len(group['pids'])} parte(s) aberta(s))")
            linhas = linhas_filhos(group, self.groups)
            abertos = getattr(self, "_filhos_abertos", None)
            if abertos is None:
                abertos = self._filhos_abertos = set()
            row = ttk.Frame(self.list_frame)
            row.pack(anchor="w", fill="x", pady=1)
            if linhas:
                # Setinha tipo menu: fechado esconde os filhos e nao
                # consome espaco; aberto mostra indentado embaixo.
                seta = ttk.Label(
                    row, width=2, cursor="hand2",
                    text="\u25bc" if lower in abertos else "\u25b6")
                seta.pack(side="left")
                seta.bind("<Button-1>",
                          lambda _e, n=lower: self._alternar_filhos(n))
            else:
                ttk.Label(row, width=2, text="").pack(side="left")
            ttk.Checkbutton(
                row, text=label, variable=var,
                state="disabled" if lower in travados else "normal",
                command=lambda n=lower: self._check_toggled(n)
            ).pack(side="left", anchor="w")
            if linhas and lower in abertos:
                for linha in linhas:
                    rotulo_filho = ttk.Label(
                        self.list_frame, foreground="#8b949e",
                        text=linha, justify="left")
                    rotulo_filho.pack(anchor="w", fill="x",
                                      padx=(28, 0), pady=0)
                    self._registrar_texto_reativo(rotulo_filho,
                                                  margem=98)
        self.canvas.yview_moveto(scroll)
        self._update_status()

    def _alternar_filhos(self, lower):
        abertos = getattr(self, "_filhos_abertos", None)
        if abertos is None:
            abertos = self._filhos_abertos = set()
        if lower in abertos:
            abertos.discard(lower)
        else:
            abertos.add(lower)
        # Estado fica guardado no conjunto: atualizar a lista
        # (auto_refresh, marcar, trocar perfil) nao fecha a setinha.
        self._agendar_refresh_lista()

    def _agendar_refresh_lista(self):
        # Redesenha depois do clique, para os filhos aparecerem ou
        # sumirem embaixo do pai sem destruir o botao clicado.
        if getattr(self, "_refresh_agendado", False):
            return
        self._refresh_agendado = True

        def redesenhar():
            self._refresh_agendado = False
            self.refresh(groups=self.groups, signature=self._signature)

        self.after(10, redesenhar)

    def _update_status(self):
        total_mb = sum(g["memory"] for g in self.groups) / (1024 * 1024)
        free_mb = reclaimable_mb(self.groups, self.selected_allowed())
        texto = (f"{len(self.groups)} aplicativos que podem fechar  -  "
                 f"{total_mb:.0f} MB somados  -  ativar libera "
                 f"~{free_mb:.0f} MB")
        oculto = getattr(self, "_webview_oculto_mb", 0) or 0
        if oculto >= 1:
            # WebView2 de dono do Windows (Widgets, pesquisa e
            # afins) nao aparece nem fecha: a memoria dele nao e
            # liberavel pelo foco, e o rodape diz isso em vez de
            # deixar a soma parecer errada.
            texto += (f"  |  parte do Edge usada pelo Windows "
                      f"~{oculto:.0f} MB, escondida e sem fechar")
        self.status_var.set(texto)

    def _check_toggled(self, lower):
        group = next((g for g in self.groups if g["lower"] == lower), {})
        if not self.check_vars[lower].get():
            # Ajudante de pai marcado nao desmarca sozinho: a
            # caixinha ja nasce travada na lista, e esta trava
            # segura qualquer caminho que tente por fora.
            outros_marcados = [
                nome for nome, var in self.check_vars.items()
                if nome != lower and var.get()]
            if lower in ajudantes_travados(self.groups,
                                           outros_marcados):
                self.check_vars[lower].set(True)
                self._update_status()
                return
            # WebView2 e dono sao inseparaveis: desmarcar um desmarca
            # o outro, para nunca fechar o motor com o dono aberto.
            if group.get("is_webview") and not group.get("orphan"):
                owner = group.get("owner")
                if owner in self.check_vars:
                    self.check_vars[owner].set(False)
            else:
                for outro in self.groups:
                    if (outro.get("is_webview")
                            and not outro.get("orphan")
                            and outro.get("owner") == lower
                            and outro["lower"] in self.check_vars):
                        self.check_vars[outro["lower"]].set(False)
            self._update_status()
            self._agendar_refresh_lista()
            return
        if group.get("is_webview") and not group.get("orphan"):
            # Filho puxa o proprio pai (e a familia dele), nunca
            # outro dono de WebView2.
            owner = group.get("owner")
            if owner in self.check_vars and not self.check_vars[owner].get():
                self.check_vars[owner].set(True)
                self._check_toggled(owner)
            self._update_status()
            self._agendar_refresh_lista()
            return
        # Marcou um aplicativo: marca junto o que ele precisa para rodar.
        if self.check_vars[lower].get():
            fila = [lower]
            vistos = set()
            while fila:
                atual = fila.pop()
                if atual in vistos:
                    continue
                vistos.add(atual)
                for dep in with_dependencies([atual]) | \
                        related_apps(atual, self.groups):
                    if dep in self.check_vars and \
                            not self.check_vars[dep].get():
                        self.check_vars[dep].set(True)
                        fila.append(dep)
        self._update_status()
        self._agendar_refresh_lista()

    def apply_profile_checks(self):
        atual = self._nome_perfil_atual()
        if atual in self.profiles and \
                getattr(self, "config", None) is not None and \
                self.config.get("perfil_foco_selecionado") != atual:
            self.config["perfil_foco_selecionado"] = atual
            self._salvar_config_arquivo()
        allowed = expand_webview_allowed(
            with_dependencies(
                self.profiles.get(self._nome_perfil_atual(), [])),
            self.groups)
        for lower, var in self.check_vars.items():
            var.set(lower in allowed)
        self._update_status()
        self._agendar_refresh_lista()

    def selected_allowed(self):
        # Mantem tambem permitidos do perfil que nao estao rodando agora (ex.: bf4 fechado).
        allowed = {name.lower() for name in self.profiles.get(self._nome_perfil_atual(), [])}
        for lower, var in self.check_vars.items():
            if var.get():
                allowed.add(lower)
            else:
                allowed.discard(lower)
        return expand_webview_allowed(with_dependencies(allowed),
                                      self.groups)

    def _profile_to_save(self):
        # WebView2 nao vai para o arquivo: quem manda e o dono, e a
        # expansao recoloca o grupo dele ao aplicar o perfil.
        return sorted(name for name in self.selected_allowed()
                      if not name.startswith("webview2:"))

    def save_current_profile(self):
        self.profiles[self._nome_perfil_atual()] = self._profile_to_save()
        self.save_profiles()
        self.write_log(
            f"Perfil '{nome_exibicao(self._nome_perfil_atual(), NOME_PERFIL_LIMITE_MENSAGEM)}'"
            " salvo.")

    def delete_profile(self):
        name = self._nome_perfil_atual()
        if len(self.profiles) <= 1:
            messagebox.showinfo("Modo Foco", "Esse e o unico perfil. Crie outro antes de excluir.")
            return
        if not messagebox.askyesno(
                "Modo Foco",
                f"Excluir o perfil '{nome_exibicao(name, NOME_PERFIL_LIMITE_MENSAGEM)}'"
                " de vez?"):
            return
        del self.profiles[name]
        # Vinculo nao ressuscita se um perfil novo nascer com o
        # mesmo nome: excluir limpa os dois lados.
        self.priority_data["links"].pop(name, None)
        self._save_priority_data()
        vinculos = self._vinculos()
        vinculos = {exe: perfil for exe, perfil
                    in vinculos.items() if perfil != name}
        self.config["vinculos_processo"] = vinculos
        self._salvar_config_arquivo()
        self.save_profiles()
        self._definir_opcoes_perfil(next(iter(self.profiles)))
        self.apply_profile_checks()
        self.write_log(
            f"Perfil '{nome_exibicao(name, NOME_PERFIL_LIMITE_MENSAGEM)}'"
            " excluido.")

    def new_profile(self):
        dialog = tk.Toplevel(self)
        dialog.title("Novo perfil")
        dialog.geometry("320x120")
        ttk.Label(dialog, text="Nome do perfil:", padding=10).pack(anchor="w")
        entry = ttk.Entry(dialog)
        aplicar_validacao_entrada(entry, "texto")
        entry.pack(fill="x", padx=10)
        entry.focus_set()

        def create():
            name = entry.get().strip()
            if name and name not in self.profiles:
                self.profiles[name] = self._profile_to_save()
                self.save_profiles()
                self._definir_opcoes_perfil(name)
                self.write_log(
                    f"Perfil '{nome_exibicao(name, NOME_PERFIL_LIMITE_MENSAGEM)}'"
                    " criado.")
            dialog.destroy()

        ttk.Button(dialog, text="Criar", command=create).pack(pady=10)
        entry.bind("<Return>", lambda _e: create())
        dialog.bind("<Escape>", lambda _e: dialog.destroy())

    def _selecionar_perfis_exportacao(self, tipo_inicial):
        # Janela de selecao: todos os perfis, de foco e de
        # prioridade, cada um com caixinha. Devolve
        # (selecionados, juntar) ou None se cancelar.
        dialog = tk.Toplevel(self)
        dialog.title("Exportar perfis")
        dialog.geometry("540x600")
        dialog.transient(self)
        ttk.Label(
            dialog, padding=(12, 12, 12, 4), justify="left",
            wraplength=500,
            text="Marque os perfis que quer exportar. Eles saem do "
                 "jeito que estão salvos: marcação mexida sem "
                 "salvar não vai junto.").pack(anchor="w", fill="x")
        area = ttk.Frame(dialog, padding=(12, 4))
        area.pack(fill="both", expand=True)
        canvas = tk.Canvas(area, highlightthickness=0, bg="#0d1117")
        scrollbar = ttk.Scrollbar(area, orient="vertical",
                                  command=canvas.yview)
        lista = ttk.Frame(canvas)
        lista.bind(
            "<Configure>",
            lambda _e: canvas.configure(
                scrollregion=canvas.bbox("all")))
        janela_lista = canvas.create_window(
            (0, 0), window=lista, anchor="nw")
        canvas.bind(
            "<Configure>",
            lambda e: canvas.itemconfigure(janela_lista,
                                           width=e.width))
        canvas.configure(yscrollcommand=scrollbar.set)
        canvas.pack(side="left", fill="both", expand=True)
        scrollbar.pack(side="right", fill="y")
        canvas.bind(
            "<MouseWheel>",
            lambda e: canvas.yview_scroll(
                -int(e.delta / 120), "units"))
        variaveis = []
        atuais = {"foco": self._nome_perfil_atual(),
                  "prioridade": self._nome_prio_atual()}
        grupos = (("foco", "Perfis de foco", list(self.profiles)),
                  ("prioridade", "Perfis de prioridade",
                   list(self.priority_data["profiles"])))
        for tipo, titulo, nomes in grupos:
            ttk.Label(lista, text=titulo,
                      padding=(4, 10, 4, 2)).pack(anchor="w")
            for nome in nomes:
                var = tk.BooleanVar(
                    value=(tipo == tipo_inicial
                           and nome == atuais[tipo]))
                variaveis.append((tipo, nome, var))
                rotulo = ("perfil de foco" if tipo == "foco"
                          else "perfil de prioridade")
                ttk.Checkbutton(
                    lista, variable=var,
                    text=f"{nome_exibicao(nome, 44)} — {rotulo}"
                    ).pack(anchor="w", padx=8, pady=1)
        juntar = tk.BooleanVar(value=True)
        ttk.Checkbutton(
            dialog, variable=juntar,
            text="Juntar os perfis marcados num arquivo só"
            ).pack(anchor="w", padx=12, pady=(8, 0))
        ttk.Label(
            dialog, padding=(34, 0, 12, 4), justify="left",
            wraplength=480,
            text="Marcado: um arquivo com todos, para mandar tudo "
                 "junto para um amigo. Desmarcado: um arquivo "
                 "para cada perfil, para mandar separado."
            ).pack(anchor="w", fill="x")
        resultado = {"valor": None}

        def marcar_todos(valor):
            for _tipo, _nome, var in variaveis:
                var.set(valor)

        def confirmar():
            selecionados = [(tipo, nome)
                            for tipo, nome, var in variaveis
                            if var.get()]
            if not selecionados:
                messagebox.showwarning(
                    "Modo Foco",
                    "Marque pelo menos um perfil para exportar.",
                    parent=dialog)
                return
            resultado["valor"] = (selecionados, bool(juntar.get()))
            dialog.destroy()

        linha = ttk.Frame(dialog, padding=12)
        linha.pack(fill="x")
        ttk.Button(linha, text="Marcar todos",
                   command=lambda: marcar_todos(True)
                   ).pack(side="left", padx=3)
        ttk.Button(linha, text="Desmarcar todos",
                   command=lambda: marcar_todos(False)
                   ).pack(side="left", padx=3)
        ttk.Button(linha, text="Cancelar",
                   command=dialog.destroy).pack(side="right", padx=3)
        ttk.Button(linha, text="Exportar", style="Accent.TButton",
                   command=confirmar).pack(side="right", padx=3)
        dialog.protocol("WM_DELETE_WINDOW", dialog.destroy)
        dialog.grab_set()
        self.wait_window(dialog)
        return resultado["valor"]

    def _salvar_json_exportacao(self, caminho, dados):
        with open(caminho, "w", encoding="utf-8") as fh:
            json.dump(dados, fh, ensure_ascii=False, indent=2)
            fh.write("\n")

    def _perguntar_arquivos_existentes(self, nomes):
        # Arquivo com o mesmo nome ja existe na pasta escolhida:
        # quem decide e a pessoa. Devolve "substituir", "ambos"
        # ou None (cancelou).
        dialog = tk.Toplevel(self)
        dialog.title("Arquivo com esse nome já existe")
        dialog.geometry("440x200")
        dialog.transient(self)
        mostrados = "\n".join(f"- {nome}" for nome in nomes[:5])
        extra = (f"\n... e mais {len(nomes) - 5}"
                 if len(nomes) > 5 else "")
        texto = ttk.Label(
            dialog, padding=12, justify="left",
            text=("Na pasta escolhida já existe arquivo com o "
                  f"mesmo nome:\n{mostrados}{extra}\n"
                  "Substituir troca o arquivo antigo pelo novo. "
                  "Guardar os dois salva o novo com nome ajustado, "
                  "sem apagar nada."))
        texto.pack(anchor="w", fill="x")
        self._registrar_texto_reativo(texto, margem=70)
        resultado = {"valor": None}

        def escolher(valor):
            resultado["valor"] = valor
            dialog.destroy()

        linha = ttk.Frame(dialog)
        linha.pack(pady=10)
        ttk.Button(linha, text="Substituir arquivos",
                   command=lambda: escolher("substituir")
                   ).pack(side="left", padx=4)
        ttk.Button(linha, text="Guardar os dois",
                   command=lambda: escolher("ambos")
                   ).pack(side="left", padx=4)
        ttk.Button(linha, text="Cancelar",
                   command=lambda: escolher(None)
                   ).pack(side="left", padx=4)
        dialog.protocol("WM_DELETE_WINDOW", lambda: escolher(None))
        dialog.grab_set()
        self.wait_window(dialog)
        return resultado["valor"]

    def exportar_perfil(self, tipo_inicial):
        # Seleciona perfis e exporta juntos num arquivo so ou
        # separados, um arquivo por perfil.
        from tkinter import filedialog
        selecao = self._selecionar_perfis_exportacao(tipo_inicial)
        if selecao is None:
            return
        selecionados, juntar = selecao
        exportacoes = montar_exportacoes_selecionadas(
            self.profiles, self.priority_data, selecionados,
            self._vinculos())
        if not exportacoes:
            return
        quantidade = len(exportacoes)
        rotulo_quantidade = ("1 perfil" if quantidade == 1
                             else f"{quantidade} perfis")
        if juntar:
            caminho = filedialog.asksaveasfilename(
                title="Exportar perfis juntos",
                defaultextension=".json",
                initialfile="modo-foco-perfis.json",
                filetypes=[("Perfis do Modo Foco", "*.json"),
                           ("Todos os arquivos", "*.*")])
            if not caminho:
                return
            try:
                self._salvar_json_exportacao(
                    caminho, montar_exportacao_perfis(exportacoes))
            except OSError:
                messagebox.showerror(
                    "Modo Foco",
                    "Não consegui salvar o arquivo dos perfis "
                    "nesse lugar. Tente outra pasta.")
                return
            self.write_log(
                f"{rotulo_quantidade} exportado(s) num arquivo só.")
            messagebox.showinfo(
                "Modo Foco",
                f"{rotulo_quantidade} exportado(s) num arquivo só.\n"
                "É só mandar o arquivo para quem quiser usar.")
            return
        pasta = filedialog.askdirectory(
            title="Escolher a pasta dos arquivos de perfil")
        if not pasta:
            return
        try:
            existentes = os.listdir(pasta)
        except OSError:
            messagebox.showerror(
                "Modo Foco",
                "Não consegui ler essa pasta. Tente outra pasta.")
            return
        planejados = nomes_arquivos_exportacao(exportacoes)
        existentes_minusculos = {nome.lower()
                                 for nome in existentes}
        conflitos = [nome for nome in planejados
                     if nome.lower() in existentes_minusculos]
        substituir = False
        if conflitos:
            escolha = self._perguntar_arquivos_existentes(conflitos)
            if escolha is None:
                return
            substituir = escolha == "substituir"
        nomes = nomes_arquivos_exportacao(
            exportacoes, existentes, substituir)
        salvos = []
        falhas = []
        for exportacao, nome_arquivo in zip(exportacoes, nomes):
            try:
                self._salvar_json_exportacao(
                    os.path.join(pasta, nome_arquivo), exportacao)
                salvos.append(nome_arquivo)
            except OSError:
                falhas.append(nome_arquivo)
        if falhas:
            messagebox.showerror(
                "Modo Foco",
                f"Salvei {len(salvos)} arquivo(s), mas não "
                "consegui salvar estes:\n"
                + "\n".join(f"- {nome}" for nome in falhas)
                + "\nTente outra pasta para os que faltaram.")
            if salvos:
                self.write_log(
                    f"{len(salvos)} arquivo(s) de perfil "
                    "exportado(s), com falha em "
                    f"{len(falhas)}.")
            return
        ajustados = [nome for nome, planejado in zip(nomes, planejados)
                     if nome != planejado]
        aviso = ""
        if ajustados:
            aviso = ("\nAlguns nomes foram ajustados para não "
                     "sobrescrever arquivo existente: "
                     + ", ".join(ajustados[:5]) + ".")
        self.write_log(
            f"{rotulo_quantidade} exportado(s) em arquivos "
            "separados.")
        messagebox.showinfo(
            "Modo Foco",
            f"{rotulo_quantidade} exportado(s), um arquivo para "
            f"cada perfil, na pasta escolhida.{aviso}\n"
            "É só mandar cada arquivo para quem quiser usar.")

    def _perguntar_nome_duplicado(self, nome, rotulo, lote=False):
        # Nome ja existe: quem decide e a pessoa.
        # Devolve "substituir", "ambos" ou None (cancelou).
        dialog = tk.Toplevel(self)
        dialog.title("Perfil com esse nome já existe")
        dialog.geometry("420x190")
        dialog.transient(self)
        aviso_lote = ("\nCancelar cancela a importação inteira: "
                      "nenhum perfil do arquivo entra."
                      if lote else "")
        texto = ttk.Label(
            dialog, padding=12, justify="left",
            text=(f"Já existe um {rotulo} chamado "
                  f"'{nome_exibicao(nome, NOME_PERFIL_LIMITE_MENSAGEM)}'.\n"
                  "Substituir troca o conteúdo e os vínculos dele "
                  "pelos do arquivo. Guardar os dois mantém o seu "
                  "e importa o novo com nome ajustado."
                  + aviso_lote))
        texto.pack(anchor="w", fill="x")
        self._registrar_texto_reativo(texto, margem=70)
        resultado = {"valor": None}

        def escolher(valor):
            resultado["valor"] = valor
            dialog.destroy()

        linha = ttk.Frame(dialog)
        linha.pack(pady=10)
        ttk.Button(linha, text="Substituir",
                   command=lambda: escolher("substituir")
                   ).pack(side="left", padx=4)
        ttk.Button(linha, text="Guardar os dois",
                   command=lambda: escolher("ambos")
                   ).pack(side="left", padx=4)
        ttk.Button(linha, text="Cancelar",
                   command=lambda: escolher(None)
                   ).pack(side="left", padx=4)
        dialog.protocol("WM_DELETE_WINDOW", lambda: escolher(None))
        dialog.grab_set()
        self.wait_window(dialog)
        return resultado["valor"]

    def importar_perfil(self):
        # Importa um perfil ou varios perfis juntos de um arquivo.
        # Arquivo de fora e entrada nao confiavel: valida tudo
        # antes de tocar nos perfis existentes. Um perfil ruim
        # recusa o arquivo inteiro. Recusou ou cancelou, nada
        # muda; importou, salva e ja seleciona os perfis novos.
        if getattr(self, "focus_active", False):
            messagebox.showinfo(
                "Modo Foco",
                "Desative o foco para importar perfil: importar "
                "no meio trocaria o perfil da tela sem trocar o "
                "que a vigilância está usando.")
            return
        from tkinter import filedialog
        caminho = filedialog.askopenfilename(
            title="Importar perfil",
            filetypes=[("Perfil do Modo Foco", "*.json"),
                       ("Todos os arquivos", "*.*")])
        if not caminho:
            return
        try:
            if os.path.getsize(caminho) > LIMITE_ARQUIVO_PERFIL_BYTES:
                messagebox.showerror(
                    "Modo Foco",
                    "Esse arquivo é grande demais para ser perfil "
                    "do Modo Foco. Nada foi importado.")
                return
            with open(caminho, encoding="utf-8") as fh:
                dados = json.load(fh)
        except (OSError, ValueError):
            messagebox.showerror(
                "Modo Foco",
                "Não consegui ler esse arquivo como perfil do Modo "
                "Foco. Ele pode estar quebrado ou não ser um perfil "
                "exportado pelo botão Exportar perfil.")
            return
        exportacoes, erro = validar_importacoes(
            dados, self.profiles, self.priority_data["profiles"])
        if erro:
            messagebox.showerror("Modo Foco", erro)
            return
        lote = len(exportacoes) > 1
        simulados = {"foco": set(self.profiles),
                     "prioridade": set(
                         self.priority_data["profiles"])}
        substituicoes = []
        for exportacao in exportacoes:
            tipo = exportacao["tipo"]
            rotulo = ("perfil de foco" if tipo == "foco"
                      else "perfil de prioridade")
            substituir = False
            if exportacao["nome"] in simulados[tipo]:
                escolha = self._perguntar_nome_duplicado(
                    exportacao["nome"], rotulo, lote)
                if escolha is None:
                    return
                substituir = escolha == "substituir"
            substituicoes.append(substituir)
            nome_final = (exportacao["nome"] if substituir else
                          nome_disponivel(exportacao["nome"],
                                          simulados[tipo]))
            simulados[tipo].add(nome_final)
        finais, perfis, dados_prioridade, vinculos_importados = \
            aplicar_importacoes(
                exportacoes, self.profiles, self.priority_data,
                substituicoes, self._vinculos())
        perfis_antigos = self.profiles
        prioridade_antiga = self.priority_data
        vinculos_antigos = self.config.get("vinculos_processo")
        self.profiles = perfis
        self.priority_data = dados_prioridade
        self.config["vinculos_processo"] = vinculos_importados
        try:
            self.save_profiles()
            if not self._save_priority_data():
                raise OSError("prioridades")
            self._salvar_config_arquivo()
        except OSError:
            self.profiles = perfis_antigos
            self.priority_data = prioridade_antiga
            self.config["vinculos_processo"] = vinculos_antigos
            messagebox.showerror(
                "Modo Foco",
                "Não consegui salvar o perfil importado. Nada foi "
                "mudado nos seus perfis.")
            return
        foco_final = self._nome_perfil_atual()
        prioridade_final = self.priority_data.get("selected")
        for tipo, nome_final in finais:
            if tipo == "foco":
                foco_final = nome_final
            else:
                prioridade_final = nome_final
        if prioridade_final not in self.priority_data["profiles"]:
            prioridade_final = next(
                iter(self.priority_data["profiles"]))
        self.priority_data["selected"] = prioridade_final
        self._save_priority_data()
        self.priority_profile = self.priority_data["profiles"][
            prioridade_final]
        self._definir_opcoes_perfil(foco_final)
        self.apply_profile_checks()
        self._definir_opcoes_prio(prioridade_final)
        self._atualizar_vinculo_opcoes()
        self._rebuild_prio_links()
        self._prio_signature = None
        self.refresh_priority()
        descricoes = []
        for tipo, nome_final in finais:
            rotulo = ("perfil de foco" if tipo == "foco"
                      else "perfil de prioridade")
            descricoes.append(
                f"{rotulo} '"
                f"{nome_exibicao(nome_final, NOME_PERFIL_LIMITE_MENSAGEM)}'")
        self.write_log(
            "Importado(s): " + "; ".join(descricoes) + ".")
        if len(finais) == 1:
            mensagem = (f"{descricoes[0].capitalize()} importado "
                        "e já selecionado.")
        else:
            mostrados = "\n".join(f"- {d}" for d in descricoes[:10])
            extra = (f"\n... e mais {len(descricoes) - 10}"
                     if len(descricoes) > 10 else "")
            mensagem = (f"{len(finais)} perfis importados e já "
                        f"selecionados:\n{mostrados}{extra}")
        messagebox.showinfo("Modo Foco", mensagem)

    def _update_toggle_btn(self):
        if hasattr(self, "tray_state"):
            self.tray_state["active"] = bool(self.focus_active)
        if self.focus_active:
            self.toggle_btn.configure(text="DESATIVAR FOCO", style="Danger.TButton")
        else:
            self.toggle_btn.configure(text="ATIVAR FOCO", style="Accent.TButton")

    def toggle_focus(self):
        if self.focus_active:
            self.restore()
        else:
            self.activate()

    def activate(self):
        if getattr(self, "_atualizando", False):
            messagebox.showinfo(
                "Modo Foco",
                "A atualização está baixando e o aplicativo vai "
                "reabrir sozinho. Ative o foco quando ele voltar.")
            return
        allowed = self.selected_allowed()
        to_close = [g for g in self.groups if g["lower"] not in allowed]
        # Mesmo sem nada para fechar agora, o foco ativa: o guarda fica
        # de olho em quem tentar abrir fora do perfil.
        if to_close:
            names = "\n".join(f"- {g['name']}" for g in to_close[:25])
            extra = f"\n... e mais {len(to_close) - 25}" if len(to_close) > 25 else ""
            aviso = ""
            for group in to_close:
                if group.get("is_webview") and not group.get("orphan"):
                    dono = WEBVIEW_OWNER_NAMES.get(
                        group.get("owner"), group.get("owner", ""))
                    aviso += (f"\nAviso: {group['name']} fecha junto com "
                              f"o {dono}, nunca sozinho com ele aberto.")
                elif group.get("is_webview"):
                    aviso += (f"\nAviso: {group['name']} está sem "
                              "aplicativo principal aberto e fecha "
                              "sozinho.")
            if not messagebox.askyesno(
                    "Ativar foco",
                    f"Fechar estes aplicativos?\n\n{names}{extra}{aviso}\n\n"
                    "Quem tiver trabalho não salvo vai pedir para salvar antes."):
                return
        self.toggle_btn.configure(state="disabled")
        threading.Thread(target=self._activate_worker, args=(allowed,), daemon=True).start()

    def _activate_worker(self, allowed):
        before = ram_status()
        processes = list_processes()
        windows = visible_windows()
        groups = group_apps(processes, windows)
        allowed = expand_webview_allowed(allowed, groups)
        closed_paths = []
        closed_names = []

        # Valvula: conferencia ANTES de fechar qualquer coisa.
        # Ignorado: aquele aplicativo nao fecha, o resto da
        # ativacao continua e o aviso espera na telinha. So o
        # evento final (decima vez) aborta a ativacao.
        ignorados_valvula = set()
        for group in groups:
            if group["lower"] in allowed:
                continue
            evento = self.valvula.conferir_fechamento(
                group["lower"])
            if evento:
                if evento.get("ignorado"):
                    ignorados_valvula.add(group["lower"])
                    self.after(0, self._acionar_valvula, evento)
                    continue
                self.after(0, self._abortar_ativacao_valvula,
                           evento)
                return
        # 1) Fecha com educacao quem tem janela (permite salvar trabalho).
        for group in groups:
            if group["lower"] in allowed or \
                    group["lower"] in ignorados_valvula:
                continue
            for pid in group["pids"]:
                for hwnd in windows.get(pid, []):
                    leitura_auxiliar_segura(
                        user32.PostMessageW, False,
                        hwnd, WM_CLOSE, 0, 0)
        time.sleep(3)

        # 2) O que sobrou fora da lista, encerra. Dono primeiro,
        # WebView2 por ultimo: se o dono sobreviveu, o grupo dele
        # nao e tocado (painel em branco, nunca).
        remaining = {p["pid"]: p for p in list_processes()}
        ordenados = sorted(groups, key=lambda g: bool(g.get("is_webview")))
        for group in ordenados:
            if group["lower"] in allowed or \
                    group["lower"] in ignorados_valvula:
                continue
            if group.get("is_webview"):
                if not group.get("orphan") \
                        and group.get("owner") in allowed:
                    continue
                remaining = {p["pid"]: p for p in list_processes()}
                if group.get("owner") and any(
                        p["lower"] == group.get("owner")
                        for p in remaining.values()):
                    # Dono vivo: nunca fecha o motor dele sozinho.
                    continue
            killed_any = False
            for pid in group["pids"]:
                if pid in remaining and terminate(pid):
                    killed_any = True
            if killed_any or not any(pid in remaining for pid in group["pids"]):
                closed_names.append(group["name"])
                if group["path"]:
                    closed_paths.append(group["path"])

        # 2b) Explorer nao e tocado: reiniciar abria a janela do Explorador
        # de Arquivos na cara do usuario ao ativar o foco.

        # 3) Prioridade alta para o que ficou permitido e esta rodando.
        for proc in list_processes():
            if proc["lower"] in allowed:
                set_priority(proc["pid"], HIGH_PRIORITY_CLASS)

        # 4) Energia em desempenho maximo, guardando o plano anterior.
        previous_scheme = power_scheme()
        if previous_scheme:
            set_power_scheme(HIGH_PERFORMANCE)

        # 5) Barra de tarefas quieta: pesquisa e Widgets desligados
        # durante o foco, para o Edge nao renascer por tras deles.
        taskbar_before = taskbar_quiet(True)
        reopen = bool(getattr(self, "config", {}).get("reabrir_fechadas", True))
        with open(STATE_FILE, "w", encoding="utf-8") as fh:
            json.dump({"closed_paths": sorted(set(closed_paths)) if reopen else [],
                        "previous_scheme": previous_scheme,
                        "taskbar_before": taskbar_before,
                        "allowed": sorted(allowed)}, fh, ensure_ascii=False, indent=2)

        self.after(0, self._activate_done, closed_names, allowed, before)

    def _abortar_ativacao_valvula(self, evento):
        self.toggle_btn.configure(state="normal")
        self._acionar_valvula(evento)

    def _activate_done(self, closed_names, allowed, before=None):
        self.focus_active = True
        self._update_toggle_btn()
        self.toggle_btn.configure(state="normal")
        self.write_log(f"Foco ativado. Fechados: {', '.join(closed_names) or 'nenhum'}.")
        self.write_log("Energia em desempenho maximo, prioridade alta e barra de tarefas quieta.")
        self.write_log("Vigilância ligada: quem tentar voltar durante o foco fecha de novo, conforme as Configurações.")
        after = ram_status()
        if before and after:
            gained = after[2] - before[2]
            self.write_log(
                f"RAM livre: {before[2]:.1f} GB -> {after[2]:.1f} GB "
                f"({gained:+.1f} GB).")
        self._iniciar_workers(allowed)
        self.refresh()

    def _iniciar_workers(self, allowed):
        self.guard_allowed = allowed
        self.guard_on = True
        # Historico e por ativacao: ativar (ou religar ao reabrir)
        # comeca vazio; desativar limpa em restore().
        self.cpu_status = {}
        self.cpu_desistidos = []
        self.cpu_historico = []
        self._cpu_worker_erro = ""
        self._cpu_worker_beat = time.time()
        self._guard_generation = getattr(self, "_guard_generation", 0) + 1
        generation = self._guard_generation
        self.valvula = ValvulaEscape(
            valvula_ligada(getattr(self, "config", {})),
            valvula_cpu_percent(getattr(self, "config", {})))
        threading.Thread(target=self._guard_worker, args=(generation,),
                         daemon=True).start()
        # Limitador de CPU vigia junto; desligado nas configuracoes,
        # ele fica quieto e sem tocar em nada.
        threading.Thread(target=self._cpu_limiter_worker,
                         args=(generation,), daemon=True).start()
        threading.Thread(target=self._fundo_worker,
                         args=(generation,), daemon=True).start()

    def _retomar_foco_ativo(self):
        """Reabriu o aplicativo com o foco ativo (estado.json no
        disco): guarda e limitador voltam a vigiar com o perfil
        salvo. Sem isso o foco parecia ativo, com botao DESATIVAR e
        tudo, mas ninguem vigiava: foi o defeito do BF4 a 26,9% com
        a lista do limitador vazia."""
        if not getattr(self, "focus_active", False):
            return
        try:
            with open(STATE_FILE, encoding="utf-8") as fh:
                state = json.load(fh)
        except Exception:
            state = None
        allowed = estado_para_retomar(state)
        if allowed is None:
            self._cpu_worker_erro = (
                "foco antigo sem perfil salvo no estado; desative e "
                "ative de novo para a vigilância e o limitador voltarem")
            self.write_log(
                "Foco estava ativo, mas o estado salvo não traz o "
                "perfil: vigilância e limitador não foram religados. "
                "Desative e ative o foco de novo.")
            return
        self._iniciar_workers(allowed)
        self.write_log(
            "Foco já estava ativo ao abrir: vigilância e limitador "
            "religados com o perfil salvo.")

    def _guard_worker(self, generation=None):
        # Guarda: fecha quem voltar fora do perfil acima da
        # memoria escolhida nas Configuracoes. Desligado la,
        # ninguem e fechado de novo. Desconhecido, servico e
        # driver nunca entram: so lista fechada.
        while getattr(self, "guard_on", False) and \
                generation == getattr(self, "_guard_generation", None):
            time.sleep(15)
            if not getattr(self, "guard_on", False) or \
                    generation != getattr(self, "_guard_generation", None):
                break
            try:
                config = getattr(self, "config", None) or {}
                limit_mb = config.get("limitador_ram_mb", 0)
                memory = {}
                procs = {}
                processes = list_processes()
                for proc in processes:
                    lower = proc["lower"]
                    if lower in CLOSEABLE and lower not in self.guard_allowed:
                        memory[lower] = memory.get(lower, 0) + proc["memory"]
                        procs.setdefault(lower, []).append(proc["pid"])
                for lower, pids in procs.items():
                    evento = self.valvula.conferir_fechamento(lower)
                    if evento:
                        self.after(0, self._acionar_valvula, evento)
                        if evento.get("ignorado"):
                            continue
                        return
                    if not over_ram_limit(memory[lower] / (1024 * 1024),
                                          limit_mb):
                        continue
                    for pid in pids:
                        terminate(pid)
                # WebView2 no guarda: so orfao fecha. Com dono vivo,
                # quem fecha e o dono (acima); o grupo some junto ou
                # vira orfao no proximo ciclo. Dono no perfil: intocado.
                vivos = {p["lower"] for p in processes}
                for group in webview_groups(processes):
                    if not group.get("orphan"):
                        continue
                    if group.get("owner") in vivos:
                        continue
                    if not over_ram_limit(
                            group["memory"] / (1024 * 1024), limit_mb):
                        continue
                    for pid in group["pids"]:
                        terminate(pid)
            except Exception as exc:
                # Registra em vez de engolir: worker que morre em
                # silencio faz o foco parecer ativo sem vigiar.
                self._guard_erro = f"{type(exc).__name__}: {exc}"
                evento = self.valvula.registrar_erro(
                    f"vigilancia:{type(exc).__name__}",
                    time.time(),
                    impede_vigilancia=True, parte="vigilancia")
                if evento:
                    self.after(0, self._acionar_valvula, evento)

    def _cpu_limiter_worker(self, generation=None):
        # Limitador de CPU integrado ao guarda: vigia o foco inteiro.
        # Ciclo de 1 segundo, ou de 0,25 segundo quando o gatilho e
        # zero (zero promete limitar na primeira amostra; com ciclo
        # de 1s ele virava espera de ate 1 segundo). O guarda de
        # fechamento continua no ciclo dele. Silencio total: nada
        # aparece na tela, o estado fica na aba Limitador de CPU.
        # Teto na base dos nucleos fisicos (1 nucleo fisico em 8 =
        # 12,5%); uso medido em % do total da maquina (threads),
        # que e a mesma unidade do CpuRate do Job Object.
        # Erro interno NAO e engolido: fica escrito na aba, com
        # heartbeat para a lista denunciar worker morto.
        cores, _fisicos, logicos = base_teto_cpu()
        jobs = {}          # chave da familia -> handle do job
        job_pids = {}      # chave -> pids ja dentro do job
        falhou = set()     # pid que o Windows recusou no job
        tempos = {}        # pid -> (segundos de CPU, instante)
        sistema = {}       # pid -> True/False/None (conta SYSTEM)
        sistema_tentativa = {}  # pid -> instante da ultima leitura
        renasce = RastreadorRenasce(
            limite=VALVULA_RENASCIMENTOS_LIMITE,
            janela_segundos=VALVULA_JANELA_SEG)
        historico = HistoricoLimitadosCpu()
        limitados_antes = {}  # chave da familia -> (nome, pids)
        gatilho = None
        teto_atual = None
        proc_cache = {}
        try:
            while getattr(self, "guard_on", False) and \
                    generation == getattr(self, "_guard_generation", None):
                # Intervalo lido da config a cada volta, para o
                # gatilho zero encurtar o ciclo na hora em que o
                # usuario escolhe zero, sem esperar o ciclo velho.
                config_atual = getattr(self, "config", None) or {}
                time.sleep(intervalo_ciclo_cpu(
                    config_atual.get("limitador_cpu_gatilho_seg", 3),
                    bool(config_atual.get(
                        "limitador_cpu_ligado", False))))
                if not getattr(self, "guard_on", False) or \
                        generation != getattr(
                            self, "_guard_generation", None):
                    break
                try:
                    config = getattr(self, "config", None) or {}
                    if not config.get("limitador_cpu_ligado", False):
                        # Valvula vigia o peso do proprio aplicativo
                        # mesmo com o limitador desligado.
                        agora_propria = time.time()
                        total_proprio = leitura_auxiliar_segura(
                            process_cpu_seconds, None, os.getpid())
                        antes_proprio = getattr(
                            self, "_cpu_propria_tempo", None)
                        if total_proprio is not None and \
                                antes_proprio and \
                                agora_propria > antes_proprio[1]:
                            uso_proprio = max(
                                0.0, (total_proprio - antes_proprio[0])
                                / (agora_propria - antes_proprio[1])
                                / logicos * 100.0)
                            evento = \
                                self.valvula.registrar_cpu_propria(
                                    uso_proprio, agora_propria,
                                    valvula_cpu_percent(config))
                            if evento:
                                self.after(
                                    0, self._acionar_valvula, evento)
                        if total_proprio is not None:
                            self._cpu_propria_tempo = (
                                total_proprio, agora_propria)
                        if jobs:
                            for job in jobs.values():
                                job_definir_teto(job, None)
                        self.cpu_status = {}
                        # Desligar o limitador no meio do foco nao
                        # apaga quem ja foi limitado nesta ativacao.
                        historico.marcar_inativos()
                        self.cpu_historico = historico.snapshot()
                        gatilho = None
                        self._cpu_worker_beat = time.time()
                        continue
                    # Mesmo teto da aba (preset ou porcentagem
                    # personalizada; config antiga em nucleos migra
                    # aqui tambem). A lista mostra o teto escolhido;
                    # o Job Object recebe o efetivo compensado.
                    _opcao, teto, _personalizado = teto_do_config(
                        config, cores)
                    segundos = clamp_gatilho_segundos(config.get(
                        "limitador_cpu_gatilho_seg", 3))
                    if gatilho is None or teto != teto_atual \
                            or gatilho.segundos != segundos:
                        # Configuracao mudou: gatilho novo, teto novo
                        # aplicado nos jobs que ja existem.
                        gatilho = GatilhoCpu(teto, segundos)
                        teto_atual = teto
                        for key in list(jobs):
                            job_definir_teto(jobs[key], None)
                    allowed = expand_webview_allowed(
                        set(getattr(self, "guard_allowed", set())),
                        getattr(self, "groups", []))
                    processes = list_processes(cache=proc_cache)
                    by_pid = {p["pid"]: p for p in processes}
                    proc_cache = {pid: v for pid, v in proc_cache.items()
                                  if pid in by_pid}
                    agora = time.time()
                    for proc in processes:
                        proc["parent_lower"] = by_pid.get(
                            proc.get("parent", 0), {}).get("lower", "")
                        # Conta incerta (None) nao fica congelada:
                        # tenta de novo a cada 30 segundos, em vez de
                        # excluir o processo para sempre em silencio.
                        if sistema.get(proc["pid"]) is None and \
                                agora - sistema_tentativa.get(
                                    proc["pid"], 0) >= 30:
                            sistema[proc["pid"]] = \
                                leitura_auxiliar_segura(
                                    process_is_system, None,
                                    proc["pid"])
                            sistema_tentativa[proc["pid"]] = agora
                        proc["is_system"] = sistema.get(proc["pid"])
                    # Uso por processo: delta do tempo de CPU acumulado.
                    uso_pid = {}
                    novos_tempos = {}
                    for proc in processes:
                        total = leitura_auxiliar_segura(
                            process_cpu_seconds, None, proc["pid"])
                        if total is None:
                            continue
                        novos_tempos[proc["pid"]] = (total, agora)
                        antes = tempos.get(proc["pid"])
                        if antes and agora > antes[1]:
                            uso_pid[proc["pid"]] = max(
                                0.0, (total - antes[0])
                                / (agora - antes[1]) / logicos * 100.0)
                    tempos = novos_tempos
                    sistema = {pid: v for pid, v in sistema.items()
                               if pid in by_pid}
                    sistema_tentativa = {
                        pid: v for pid, v in sistema_tentativa.items()
                        if pid in by_pid}
                    falhou &= set(by_pid)
                    # Familias candidatas e excluidos com motivo, sem
                    # repetir processo. Erro numa familia nao derruba
                    # o ciclo inteiro nem as outras familias.
                    familias = {}
                    excluidos = {}
                    ja_vistos = set()
                    for proc in processes:
                        if proc["pid"] in ja_vistos:
                            continue
                        try:
                            familia = cpu_family(proc, processes, allowed)
                        except Exception:
                            familia = None
                        if familia is None:
                            ja_vistos.add(proc["pid"])
                            motivo = leitura_auxiliar_segura(
                                motivo_nao_limitar, None,
                                proc, allowed, by_pid) or \
                                "erro ao avaliar este processo, " \
                                "na dúvida não limita"
                            # Desconhecido excluido tambem e por
                            # instancia: somar dez node.exe excluidos
                            # num nome so mostraria uso que nenhuma
                            # instancia tem. Conhecido, protegido e
                            # quem esta no perfil agregam pelo nome.
                            if proc["lower"] in CLOSEABLE \
                                    or proc["lower"] in PROTECTED \
                                    or proc["lower"] in allowed \
                                    or proc["lower"] == WEBVIEW_EXE:
                                chave_fora = f"fora:{proc['lower']}"
                                nome_fora = proc["name"]
                            else:
                                chave_fora = f"fora:pid:{proc['pid']}"
                                nome_fora = nome_exibicao_cpu(proc)
                            agg = excluidos.setdefault(
                                chave_fora,
                                [nome_fora, [], 0.0, motivo])
                            agg[1].append(proc["pid"])
                            agg[2] += uso_pid.get(proc["pid"], 0.0)
                            continue
                        key, name, pids = familia
                        ja_vistos.update(pids)
                        if key not in familias:
                            uso = sum(uso_pid.get(pid, 0.0)
                                      for pid in pids)
                            familias[key] = (name, pids, uso)
                    status, para_limitar = status_cpu_ciclo(
                        familias, {k: tuple(v)
                                   for k, v in excluidos.items()},
                        teto, gatilho, agora, renasce.desistidos)
                    # Quem saiu do gatilho: teto desligado no job.
                    for key in list(jobs):
                        if key not in para_limitar:
                            job_definir_teto(jobs[key], None)
                    limitados_agora = {}
                    for key in para_limitar:
                        name, pids, uso = familias[key]
                        try:
                            if key not in jobs:
                                job = job_criar()
                                if not job:
                                    status[key]["motivo"] = (
                                        "o Windows recusou aplicar "
                                        "o limite")
                                    continue
                                jobs[key] = job
                                job_pids[key] = set()
                            job = jobs[key]
                            if not job_definir_teto(
                                    job, teto_efetivo_percent(teto)):
                                status[key]["motivo"] = (
                                    "o Windows recusou aplicar o limite")
                                continue
                            for pid in pids:
                                if pid not in job_pids[key] \
                                        and pid not in falhou:
                                    if job_adicionar(job, pid):
                                        job_pids[key].add(pid)
                                    else:
                                        # Ja esta em outro job
                                        # (sandbox e afins): nao briga,
                                        # tenta so com pid novo.
                                        falhou.add(pid)
                            if job_pids[key] & set(pids):
                                # So entra no historico quem o teto
                                # pegou de verdade (pelo menos um
                                # processo dentro do job).
                                limitados_agora[key] = \
                                    (name, set(pids))
                                historico.registrar_limitado(
                                    name, pids, uso, teto, agora)
                            else:
                                status[key]["motivo"] = (
                                    "o Windows recusou aplicar o limite")
                        except Exception as exc:
                            status[key]["motivo"] = (
                                f"erro ao aplicar o limite: "
                                f"{type(exc).__name__}: {exc}")
                    bases_agora = {
                        nome_base_cpu(n).lower()
                        for n, _p, _u in familias.values()}
                    for chave_antes, (nome_antes, pids_antes) in \
                            limitados_antes.items():
                        if chave_antes in limitados_agora:
                            continue
                        if pids_antes & set(by_pid):
                            continue  # acalmou ou saiu: nao renasceu
                        base = nome_base_cpu(nome_antes).lower()
                        if base in bases_agora:
                            evento = \
                                self.valvula.registrar_renascimento(
                                    nome_antes, agora)
                            if evento:
                                self.after(
                                    0, self._acionar_valvula, evento)
                            # Contador unico: quem desiste e a
                            # valvula, na decima vez do mesmo
                            # problema. Rastreador separado
                            # desistia na quinta volta mesmo com
                            # a valvula desligada e a valvula
                            # nunca chegava a decima.
                            if evento and \
                                    evento.get("acao") == "desistir":
                                renasce.desistidos.add(base)
                                self.cpu_desistidos = sorted(
                                    renasce.desistidos)
                    recusas = sum(
                        1 for info in status.values()
                        if "Windows recusou" in
                        str(info.get("motivo", "")))
                    evento = self.valvula.registrar_recusas_teto(
                        recusas, len(para_limitar))
                    if evento:
                        self.after(0, self._acionar_valvula, evento)
                    evento = self.valvula.registrar_cpu_propria(
                        uso_pid.get(os.getpid(), 0.0), agora,
                        valvula_cpu_percent(config))
                    if evento:
                        self.after(0, self._acionar_valvula, evento)
                    limitados_antes = limitados_agora
                    # Uso atual de quem ja entrou no historico:
                    # acalmou continua listado com uso de agora;
                    # fechou continua listado como fechado.
                    usos_atuais = {}
                    for nome, pids, uso in list(familias.values()):
                        chave = nome.lower()
                        if chave in usos_atuais:
                            _n, pids_antes, uso_antes = \
                                usos_atuais[chave]
                            usos_atuais[chave] = (
                                nome, sorted(set(pids_antes)
                                             | set(pids)),
                                uso_antes + uso)
                        else:
                            usos_atuais[chave] = (nome, pids, uso)
                    for nome, pids, uso, _motivo in excluidos.values():
                        chave = nome.lower()
                        if chave in usos_atuais:
                            _n, pids_antes, uso_antes = \
                                usos_atuais[chave]
                            usos_atuais[chave] = (
                                nome, sorted(set(pids_antes)
                                             | set(pids)),
                                uso_antes + uso)
                        else:
                            usos_atuais[chave] = (nome, pids, uso)
                    historico.atualizar(
                        usos_atuais,
                        [nome for nome, _pids
                         in limitados_agora.values()])
                    self.cpu_historico = historico.snapshot()
                    self.cpu_status = status
                    self._cpu_worker_erro = ""
                    self._cpu_worker_beat = time.time()
                except Exception as exc:
                    # Nunca engolir: a aba mostra o erro em vez de
                    # uma lista vazia que parece "esta tudo bem".
                    self._cpu_worker_erro = \
                        f"{type(exc).__name__}: {exc}"
                    self._cpu_worker_beat = time.time()
                    evento = self.valvula.registrar_erro(
                        f"limitador:{type(exc).__name__}",
                        time.time(),
                        impede_vigilancia=True, parte="limitador")
                    if evento:
                        self.after(0, self._acionar_valvula, evento)
        finally:
            # Foco acabou: remove todos os tetos e fecha os jobs.
            # Sem KILL_ON_JOB_CLOSE, fechar o handle nao mata ninguem.
            for job in jobs.values():
                job_definir_teto(job, None)
                _fechar_handle(job)
            if generation == getattr(self, "_guard_generation", None):
                self.cpu_status = {}
                self.cpu_historico = []


    def restore(self):
        self._aplicativo_vinculo_sessao = None
        self._vinculado_foi_visto = False
        self._vinculado_sumiu_checks = 0
        self.guard_on = False
        self._guard_generation = getattr(self, "_guard_generation", 0) + 1
        self.focus_active = False
        self.cpu_status = {}
        self.cpu_desistidos = []
        self.cpu_historico = []
        self._update_toggle_btn()
        try:
            with open(STATE_FILE, encoding="utf-8") as fh:
                state = json.load(fh)
        except Exception:
            messagebox.showinfo("Modo Foco", "Nenhum foco ativo para desligar.")
            if getattr(self, "_copias_antigas_pendentes", False):
                self._copias_antigas_pendentes = False
                self.after(600, self._oferecer_limpeza_copias_antigas)
            return
        if state.get("previous_scheme"):
            set_power_scheme(state["previous_scheme"])
        taskbar_quiet(False, state.get("taskbar_before"))
        for proc in list_processes():
            if proc["lower"] in state.get("allowed", []):
                set_priority(proc["pid"], NORMAL_PRIORITY_CLASS)
        reopened = []
        for path in state.get("closed_paths", []):
            # Nao reabre ajudantes internos; so o aplicativo principal de cada pasta.
            base = os.path.basename(path).lower()
            if any(word in base for word in ("helper", "webhelper", "crashpad", "update",
                                             "webview", "widget", "textinput",
                                             "backgroundtask", "feedprovider",
                                             "crossdevice", "gamebar", "gamingservices")):
                continue
            if os.path.exists(path):
                try:
                    subprocess.Popen([path], cwd=os.path.dirname(path),
                                     creationflags=0x00000008)  # DETACHED_PROCESS
                    reopened.append(os.path.basename(path))
                except Exception:
                    pass
        try:
            os.remove(STATE_FILE)
        except OSError:
            pass
        self.write_log(f"Foco desligado. Energia restaurada. Reabertos: "
                       f"{', '.join(reopened) or 'nenhum'}.")
        self.refresh()
        # Pop-up das copias antigas adiado durante o foco so
        # aparece agora, com o jogo ja fora da frente.
        if getattr(self, "_copias_antigas_pendentes", False):
            self._copias_antigas_pendentes = False
            self.after(600, self._oferecer_limpeza_copias_antigas)
        if not getattr(self, "_teste_um_clique_ativo", False):
            self.after(900, self._mostrar_pendentes_valvula)
            self.after(1500, self._assistente_inicial_se_preciso)


_mutex = None


def single_instance():
    """False se ja existe um Modo Foco aberto. Espera alguns segundos
    para nao brigar com a reabertura do atualizador."""
    global _mutex
    if os.name != "nt" or kernel32 is None:
        return True
    for _ in range(30):
        _mutex = leitura_auxiliar_segura(
            kernel32.CreateMutexW, None, None, False, "ModoFocoUnico")
        erro = leitura_auxiliar_segura(kernel32.GetLastError, 0)
        if erro != 183:  # ERROR_ALREADY_EXISTS
            return True
        _fechar_handle(_mutex)
        time.sleep(0.1)
    return False


if __name__ == "__main__":
    if not single_instance():
        try:
            with open(os.path.join(DATA_DIR, "mostrar-janela.txt"),
                      "w", encoding="utf-8") as fh:
                fh.write("mostrar")
        except OSError:
            pass
        sys.exit(0)
    if sys.platform != "win32":
        raise SystemExit("Modo Foco e para Windows.")
    ModoFoco().mainloop()
