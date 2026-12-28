#!/usr/bin/env python3
# Modo Foco do Josue - perfis de aplicativos permitidos no Windows.
# Sem dependencias externas: so biblioteca padrao do Python 3.
import ctypes
import ctypes.wintypes as wt
import json
import queue
import os
import re
import subprocess
import sys
import threading
import time
import tkinter as tk
from tkinter import messagebox, ttk

VERSION = "1.10.0.0"  # MAJOR.MINOR.PATCH.BUILD; BUILD entra no CI
UPDATE_API = "https://api.github.com/repos/developer-freitas/Modo-Foco/releases?per_page=20"

if getattr(sys, "frozen", False):
    APP_DIR = os.path.dirname(os.path.abspath(sys.executable))
else:
    APP_DIR = os.path.dirname(os.path.abspath(__file__))
PROFILES_FILE = os.path.join(APP_DIR, "perfis.json")
STATE_FILE = os.path.join(APP_DIR, "estado.json")
PRIORITY_FILE = os.path.join(APP_DIR, "prioridades.json")
CONFIG_FILE = os.path.join(APP_DIR, "configuracoes.json")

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

try:
    kernel32 = ctypes.windll.kernel32
    user32 = ctypes.windll.user32
    psapi = ctypes.windll.psapi
except AttributeError:
    # Fora do Windows (testes automatizados): sem DLL, sem fechar nada.
    kernel32 = user32 = psapi = None

TH32CS_SNAPPROCESS = 0x00000002
PROCESS_TERMINATE = 0x0001
PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
PROCESS_SET_INFORMATION = 0x0200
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
    handle = kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, pid)
    if not handle:
        return ""
    try:
        size = wt.DWORD(32768)
        buf = ctypes.create_unicode_buffer(size.value)
        if kernel32.QueryFullProcessImageNameW(handle, 0, buf, ctypes.byref(size)):
            return buf.value
        return ""
    finally:
        kernel32.CloseHandle(handle)


def process_memory(pid):
    handle = kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, pid)
    if not handle:
        return 0
    try:
        counters = PROCESS_MEMORY_COUNTERS()
        counters.cb = ctypes.sizeof(counters)
        if psapi.GetProcessMemoryInfo(handle, ctypes.byref(counters), counters.cb):
            return counters.WorkingSetSize
        return 0
    finally:
        kernel32.CloseHandle(handle)


def process_session(pid):
    """Sessao do processo: 0 = servicos do Windows, 1+ = usuario logado.
    None quando nao da para saber (na duvida, nao mexe)."""
    if kernel32 is None:
        return None
    session = wt.DWORD()
    if kernel32.ProcessIdToSessionId(pid, ctypes.byref(session)):
        return session.value
    return None


TOKEN_QUERY = 0x0008


def process_is_system(pid):
    """True se roda como SYSTEM, False se e conta de usuario,
    None quando nao da para saber."""
    if kernel32 is None:
        return None
    handle = kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION,
                                  False, pid)
    if not handle:
        return None
    token = wt.HANDLE()
    try:
        if not kernel32.OpenProcessToken(handle, TOKEN_QUERY,
                                         ctypes.byref(token)):
            return None
        try:
            # TokenUser = 1: SID do dono do processo.
            size = wt.DWORD()
            kernel32.GetTokenInformation(token, 1, None, 0,
                                         ctypes.byref(size))
            if not size.value:
                return None
            buffer = ctypes.create_string_buffer(size.value)
            if not kernel32.GetTokenInformation(token, 1, buffer,
                                                size.value,
                                                ctypes.byref(size)):
                return None
            sid = ctypes.cast(buffer, ctypes.POINTER(ctypes.c_void_p))[0]
            text = wt.LPWSTR()
            if not ctypes.windll.advapi32.ConvertSidToStringSidW(
                    sid, ctypes.byref(text)):
                return None
            try:
                return text.value == "S-1-5-18"  # NT AUTHORITY\SYSTEM
            finally:
                kernel32.LocalFree(text)
        finally:
            kernel32.CloseHandle(token)
    finally:
        kernel32.CloseHandle(handle)


class _UNICODE_STRING(ctypes.Structure):
    _fields_ = [("Length", wt.USHORT), ("MaximumLength", wt.USHORT),
                ("Buffer", wt.LPWSTR)]


def process_command_line(pid):
    """Linha de comando via NtQueryInformationProcess (classe 60,
    ProcessCommandLineInformation). Vazio quando nao da para ler."""
    if kernel32 is None:
        return ""
    handle = kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION,
                                  False, pid)
    if not handle:
        return ""
    try:
        ntdll = ctypes.windll.ntdll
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
        kernel32.CloseHandle(handle)


def process_cpu_seconds(pid):
    """Tempo de CPU acumulado (kernel + usuario), em segundos.
    None quando nao da para ler."""
    if kernel32 is None:
        return None
    handle = kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION,
                                  False, pid)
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
    finally:
        kernel32.CloseHandle(handle)


def list_processes(cache=None):
    """cache (pid -> dados estaveis) deixa o ciclo de 1 segundo do
    limitador leve: caminho, sessao e linha de comando nao mudam
    durante a vida do processo, entao le uma vez so."""
    snap = kernel32.CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
    if snap == -1:
        return []
    result = []
    try:
        entry = PROCESSENTRY32W()
        entry.dwSize = ctypes.sizeof(entry)
        ok = kernel32.Process32FirstW(snap, ctypes.byref(entry))
        while ok:
            pid = entry.th32ProcessID
            name = entry.szExeFile
            if pid > 4:
                lower = name.lower()
                cached = cache.get(pid) if cache is not None else None
                if cached is None or cached.get("lower") != lower:
                    cached = {
                        "lower": lower,
                        "path": process_path(pid),
                        "session": process_session(pid),
                        # Linha de comando so do WebView2: e dela que
                        # sai o dono (--webview-exe-name/--user-data-dir).
                        "command_line": (process_command_line(pid)
                                         if lower == "msedgewebview2.exe"
                                         else ""),
                    }
                    if cache is not None:
                        cache[pid] = cached
                result.append({
                    "pid": pid, "parent": entry.th32ParentProcessID,
                    "name": name, "lower": lower,
                    "path": cached["path"],
                    "memory": 0 if cache is not None
                    else process_memory(pid),
                    "session": cached["session"],
                    "command_line": cached["command_line"],
                })
            ok = kernel32.Process32NextW(snap, ctypes.byref(entry))
    finally:
        kernel32.CloseHandle(snap)
    return result


def visible_windows():
    """pid -> [hwnd, ...] de janelas visiveis com titulo."""
    windows = {}

    @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    def callback(hwnd, _lparam):
        if user32.IsWindowVisible(hwnd) and user32.GetWindowTextLengthW(hwnd) > 0:
            pid = wt.DWORD()
            user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
            windows.setdefault(pid.value, []).append(hwnd)
        return True

    user32.EnumWindows(callback, 0)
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
    """Limitador de RAM: 0 ou menos = desligado, fecha qualquer um.
    Ligado, so fecha quem passar do limite."""
    return limit_mb <= 0 or memory_mb > limit_mb


def attempts_exhausted(count, max_attempts):
    """-1 = indefinido, nunca desiste. Senao, desiste ao atingir."""
    return max_attempts >= 0 and count >= max_attempts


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
        version = ctypes.windll.version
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
            f"vai junto ({len(outro['pids'])} processo(s))")
    for filho in group.get("filhos", []):
        if filho["lower"] in mostrados:
            continue
        mb = filho["memory"] / (1024 * 1024)
        linhas.append(
            f"\u21b3 {filho['name']}  -  {mb:.0f} MB  -  "
            f"filho dele rodando agora ({len(filho['pids'])} processo(s))")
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
            label = (f"WebView2 órfão do "
                     f"{WEBVIEW_OWNER_NAMES.get(owner, owner[:-4])}"
                     if owner else "WebView2 órfão (sem dono)")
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
    """Texto da aba, consistente com o teto aplicado."""
    base = fisicos or logicos or 1
    percent = cpu_cap_percent(base, nucleos)
    percent_txt = f"{percent:.1f}".replace(".", ",")
    if fisicos:
        return (f"\u2248 {percent_txt}% do total nesta máquina "
                f"({fisicos} núcleos físicos, {logicos} threads)")
    return (f"\u2248 {percent_txt}% do total nesta máquina "
            f"({logicos} threads; núcleos físicos não detectados)")


def cpu_rate_value(percent):
    """CpuRate do Job Object: percentual x 100 (10000 = 100%)."""
    return max(1, min(10000, int(round(float(percent) * 100))))


def _path_in_windows(path):
    normalized = (path or "").replace("/", "\\").lower()
    return bool(re.match(r"^[a-z]:\\windows(\\|$)", normalized))


def pode_limitar(proc, allowed, by_pid=None):
    """Decisao pura: este processo pode entrar no limitador?"""
    lower = proc["lower"]
    if proc["pid"] in (os.getpid(), os.getppid()):
        return False
    if lower in PROTECTED or lower == WEBVIEW_EXE:
        # WebView2 so limita dentro do job do dono, nunca solto:
        # limitar o motor de um dono permitido quebraria o painel dele.
        return False
    if lower in allowed:
        return False
    if proc.get("session") in (None, 0):
        return False
    if proc.get("is_system") is not False:
        return False
    if not proc.get("path") or _path_in_windows(proc["path"]):
        return False
    parent = (by_pid or {}).get(proc.get("parent", 0))
    if parent is not None and parent["lower"] == "services.exe":
        return False
    if proc.get("parent_lower") == "services.exe":
        return False
    # Filho de quem esta no perfil tambem esta no perfil.
    seen = set()
    atual = proc
    while by_pid:
        pai = by_pid.get(atual.get("parent", 0))
        if pai is None or pai["pid"] in seen:
            break
        if pai["lower"] in allowed:
            return False
        seen.add(pai["pid"])
        atual = pai
    return True


def cpu_family(proc, processes, allowed):
    """Familia do processo para somar no job: (chave, nome, pids).

    Conhecido fora do perfil: familia pelo nome, incluindo filhos e o
    WebView2 dele. Desconhecido: familia pela raiz da arvore dele.
    Devolve None quando nao pode limitar.
    """
    by_pid = {p["pid"]: p for p in processes}
    if not pode_limitar(proc, allowed, by_pid):
        return None
    # Sobe ate a raiz limitavel: filho de aplicativo conhecido soma
    # na familia do pai, nao vira familia separada.
    root = proc
    seen_root = set()
    while True:
        pai = by_pid.get(root.get("parent", 0))
        if (pai is None or pai["pid"] in seen_root
                or pai["lower"] in PROTECTED
                or pai["lower"] == "explorer.exe"
                or not pode_limitar(pai, allowed, by_pid)):
            break
        seen_root.add(root["pid"])
        root = pai
    if root["lower"] in CLOSEABLE:
        key, name = root["lower"], root["name"]
        pids = [p["pid"] for p in processes if p["lower"] == key]
        # Filhos (ajudantes e WebView2 do dono) somam na mesma familia,
        # menos protegido e quem esta no perfil.
        for group in webview_groups(processes):
            if group.get("owner") == key and not group.get("orphan"):
                pids.extend(group["pids"])
        seen = set(pids)
        fila = list(pids)
        while fila:
            atual_pid = fila.pop()
            for outro in processes:
                if (outro.get("parent") == atual_pid
                        and outro["pid"] not in seen
                        and outro["lower"] not in PROTECTED
                        and outro["lower"] not in allowed):
                    seen.add(outro["pid"])
                    pids.append(outro["pid"])
                    fila.append(outro["pid"])
        return key, name, sorted(set(pids))
    # Desconhecido: familia e a arvore inteira a partir da raiz.
    pids = []
    fila = [root["pid"]]
    vistos = set()
    while fila:
        atual_pid = fila.pop()
        if atual_pid in vistos:
            continue
        vistos.add(atual_pid)
        atual = by_pid.get(atual_pid)
        if atual is not None and atual["lower"] not in PROTECTED \
                and atual["lower"] not in allowed:
            pids.append(atual_pid)
        for outro in processes:
            if outro.get("parent") == atual_pid:
                fila.append(outro["pid"])
    return f"pid:{root['pid']}", root["name"], sorted(set(pids))


class GatilhoCpu:
    """Estilo Process Lasso: so limita quem passar do teto pelo tempo
    do gatilho, sem parar. Limitado, so sai quando o uso cair bem
    abaixo do teto pelo mesmo tempo (uso colado no teto e o limite
    segurando, nao calmaria)."""

    def __init__(self, limite_percent, segundos=3):
        self.limite = float(limite_percent)
        self.segundos = max(1, int(segundos))
        self._acima_desde = {}
        self._abaixo_desde = {}
        self.limitados = set()

    def update(self, key, uso_percent, agora):
        if key in self.limitados:
            if uso_percent >= self.limite * 0.9:
                self._abaixo_desde.pop(key, None)
                return True
            desde = self._abaixo_desde.setdefault(key, agora)
            if agora - desde >= self.segundos:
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


JOB_OBJECT_CPU_RATE_CONTROL = 15
JOB_CPU_ENABLE = 0x00000001
JOB_CPU_HARD_CAP = 0x00000004
PROCESS_SET_QUOTA = 0x0100


class _JOBOBJECT_CPU_RATE_CONTROL(ctypes.Structure):
    _fields_ = [("ControlFlags", wt.DWORD), ("CpuRate", wt.DWORD)]


def job_criar():
    if kernel32 is None:
        return None
    handle = kernel32.CreateJobObjectW(None, None)
    return handle or None


def job_definir_teto(job, percent):
    """percent None/0 desliga o teto (processo continua no job, sem
    limite: nao existe sair de job, entao o mesmo job liga e desliga)."""
    if kernel32 is None or not job:
        return False
    info = _JOBOBJECT_CPU_RATE_CONTROL()
    if percent:
        info.ControlFlags = JOB_CPU_ENABLE | JOB_CPU_HARD_CAP
        info.CpuRate = cpu_rate_value(percent)
    return bool(kernel32.SetInformationJobObject(
        job, JOB_OBJECT_CPU_RATE_CONTROL, ctypes.byref(info),
        ctypes.sizeof(info)))


def job_adicionar(job, pid):
    if kernel32 is None or not job:
        return False
    handle = kernel32.OpenProcess(
        PROCESS_SET_QUOTA | PROCESS_TERMINATE, False, pid)
    if not handle:
        return False
    try:
        return bool(kernel32.AssignProcessToJobObject(job, handle))
    finally:
        kernel32.CloseHandle(handle)


def terminate(pid):
    handle = kernel32.OpenProcess(PROCESS_TERMINATE, False, pid)
    if not handle:
        return False
    try:
        return bool(kernel32.TerminateProcess(handle, 0))
    finally:
        kernel32.CloseHandle(handle)


def set_priority(pid, priority):
    handle = kernel32.OpenProcess(PROCESS_SET_INFORMATION, False, pid)
    if not handle:
        return False
    try:
        return bool(kernel32.SetPriorityClass(handle, priority))
    finally:
        kernel32.CloseHandle(handle)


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
    status.dwLength = ctypes.sizeof(status)
    if not kernel32.GlobalMemoryStatusEx(ctypes.byref(status)):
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
    user32.SendMessageTimeoutW(0xFFFF, 0x001A, 0, "TraySettings", 0, 1000, None)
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
3. Clique no botao azul ATIVAR FOCO e confirme a lista do que vai fechar.
4. Para voltar ao normal, clique no mesmo botao, agora vermelho: DESATIVAR FOCO.

PERFIS

Salvar perfil: ajuste as marcacoes e clique em Salvar perfil.
Novo perfil: clique em Novo perfil, de um nome e ajuste as marcacoes.
Exemplo: perfil "Battlefield + Discord", marcando o jogo e o Discord.

Perfis que ja vem embutidos:

- Battlefield solo: so o Battlefield 4, o EA app e a Steam rodam. Todo o
  resto fecha. Para jogar sem nada disputando memoria e processador.
- Battlefield + WhatsApp: o mesmo do solo, mas o WhatsApp fica
  aberto junto, para nao perder mensagem enquanto joga.
- Estudo: so o VS Code e o Chrome rodam. Fecha jogo, loja, chat e
  o resto, para estudar e programar sem distracao pesando no PC.

SEGURANCA

- So fecha aplicativo conhecido: navegador, Steam, Epic, Discord,
  WhatsApp, VS Code, ChatGPT, BlueStacks, OneDrive e afins.
- Servico, driver, licenca e qualquer processo desconhecido NUNCA
  fecham, nem aparecem na lista. Acer, AMD, Realtek, AVG, CODESYS
  e anticheat ficam intocados.
- Aplicativo com trabalho nao salvo pede para salvar antes de fechar.
- Antes de fechar qualquer coisa, o programa mostra a lista e pede
  sua confirmacao.

DESEMPENHO

Ao ativar: energia em desempenho maximo e prioridade alta no que
ficou rodando, como o jogo.
Ao desligar: a energia volta ao plano anterior e o que foi fechado
reabre.

ABA PRIORIDADE

Lista tudo que esta rodando. Marque o aplicativo, escolha o nivel
(Tempo real, Alta, Acima do normal, Normal, Abaixo do normal ou
Baixa, igual ao Gerenciador de Tarefas) e clique em Aplicar.
Tempo real pode travar o PC: use so se souber o que esta fazendo.

WEBVIEW2 POR DONO

Alguns programas mostram pagina web por dentro usando o motor do
Edge (WebView2). Ele aparece na lista pelo dono, por exemplo
"WebView2 do Muse", e so fecha junto com o dono, nunca sozinho
com ele aberto. Grupo orfao, sem dono vivo, fecha sozinho.
WebView2 de dono do Windows (Widgets, pesquisa) nao aparece nem
fecha; o rodape da lista mostra quanta memoria ele ocupa.
Na lista, aplicativo com setinha ao lado tem filhos ou familia:
clique na setinha para ver, indentado embaixo dele, quem vai
junto com ele. Fechado, os filhos nao ocupam espaco.

ABA LIMITADOR DE CPU

Durante o foco, quem esta fora do perfil e passar do teto pelo
tempo do gatilho fica limitado ao teto (meio, um, dois nucleos
fisicos ou quantidade personalizada, de meio nucleo ate o total
de nucleos fisicos da maquina; a aba mostra o percentual),
com a familia inteira somada. Quem esta no perfil nunca e limitado,
e sistema, servico e processo do Windows nunca sao tocados.
Desligado e o padrao. Sem aviso na tela: a lista de quem esta
limitado fica na propria aba.

ICONES OCULTOS

Aqueles icones sao programas em segundo plano. Quando o Modo Foco
fecha o programa, o icone some junto.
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
        if user32 is None:
            return
        shell32 = ctypes.windll.shell32
        # Sem isto o ctypes corta o endereco da janela em 32 bits e
        # o Windows recusa o icone calado.
        user32.CreateWindowExW.restype = ctypes.c_void_p
        user32.LoadImageW.restype = ctypes.c_void_p
        user32.LoadIconW.restype = ctypes.c_void_p
        kernel32.GetModuleHandleW.restype = ctypes.c_void_p
        user32.CreateWindowExW.argtypes = [
            wt.DWORD, wt.LPCWSTR, wt.LPCWSTR, wt.DWORD,
            ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int,
            ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p,
            ctypes.c_void_p]
        user32.LoadImageW.argtypes = [
            ctypes.c_void_p, wt.LPCWSTR, wt.UINT,
            ctypes.c_int, ctypes.c_int, wt.UINT]
        user32.LoadIconW.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
        user32.DefWindowProcW.argtypes = [
            ctypes.c_void_p, wt.UINT, ctypes.c_size_t, ctypes.c_ssize_t]
        user32.DefWindowProcW.restype = ctypes.c_ssize_t
        user32.CreatePopupMenu.restype = ctypes.c_void_p
        user32.AppendMenuW.argtypes = [
            ctypes.c_void_p, wt.UINT, ctypes.c_size_t, wt.LPCWSTR]
        user32.TrackPopupMenu.argtypes = [
            ctypes.c_void_p, wt.UINT, ctypes.c_int, ctypes.c_int,
            ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p]
        user32.SetForegroundWindow.argtypes = [ctypes.c_void_p]
        user32.DestroyMenu.argtypes = [ctypes.c_void_p]
        user32.RegisterClassW.argtypes = [ctypes.c_void_p]
        shell32.Shell_NotifyIconW.argtypes = [wt.DWORD, ctypes.c_void_p]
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
            with open(os.path.join(APP_DIR, "icone-oculto.log"), "a",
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
        if self.nid is not None and user32 is not None:
            ctypes.windll.shell32.Shell_NotifyIconW(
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
        self.profiles = self.load_profiles()
        self.check_vars = {}
        self.groups = []
        self.build_ui()
        self.refresh()
        self.update_ram()
        self.auto_refresh()
        self.after(600, self.offer_desktop_shortcut)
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
        self._games_seen = set()
        threading.Thread(target=self._hotkey_worker, daemon=True).start()
        self.after(300, self._poll_tray)

    def _on_minimize(self, _event=None):
        # Minimizar manda para os icones ocultos, se a opcao estiver
        # ligada nas Configuracoes. Fechar no X continua fechando.
        config = getattr(self, "config", None) or self.load_config()
        if self.state() == "iconic" and config.get("minimizar_ocultos"):
            self.withdraw()
            if self.tray is None:
                icon = next((c for c in (
                    os.path.join(APP_DIR, "modo_foco.ico"),
                    os.path.join(getattr(sys, "_MEIPASS", APP_DIR),
                                 "modo_foco.ico"))
                    if os.path.exists(c)), "")
                self.tray = TrayIcon(self.tray_events, icon, self.tray_state)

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

    def _poll_tray(self):
        try:
            while True:
                event = self.tray_events.get_nowait()
                if event in ("open", "config", "toggle"):
                    self.deiconify()
                    self.lift()
                    self.focus_force()
                    if event == "config":
                        self.notebook.select(self.config_tab)
                    elif event == "toggle":
                        self.toggle_focus()
                elif event == "exit":
                    if self.tray is not None:
                        self.tray.remove()
                    self.destroy()
                    return
        except queue.Empty:
            pass
        self.after(300, self._poll_tray)

    def _apply_priority_profile(self):
        # Perfil de Prioridade reaplicado a cada 30 segundos: pega
        # aplicativo que abriu depois, sem brigar a cada 4 segundos
        # com ajuste manual feito no Gerenciador de Tarefas.
        try:
            for lower, level in linked_levels(self.priority_data, self._nome_perfil_atual()).items():
                row = self.prio_rows.get(lower)
                if row:
                    for pid in row[2]:
                        set_priority(pid, PRIORITY_LEVELS[level])
        except Exception:
            pass
        self.after(30 * 1000, self._apply_priority_profile)

    def _periodic_update_check(self):
        config = getattr(self, "config", None) or self.load_config()
        if config.get("perguntar_atualizacao_aberto", True):
            threading.Thread(target=self.check_update, args=(True,),
                             daemon=True).start()
        self._last_update_check = time.time()
        self.after(60 * 1000, self._periodic_update_check)

    def check_update(self, periodic=False):
        # Confere a ultima release no GitHub. Atualizar troca so o .exe:
        # perfis.json fica intacto, ninguem perde as listas que fez.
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
        # Pacote em pasta (.zip): nada de extrair DLL em pasta temporaria
        # a cada abertura, que era a causa do erro "Failed to load Python DLL".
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
            current = os.path.join(APP_DIR, "ModoFoco.exe")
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
                         "timeout /t 2 /nobreak >nul\r\n"
                         f'start "" "{current}"\r\n'
                         f'rmdir /s /q "{destino}"\r\n'
                         f'del "{pacote}"\r\n'
                         'del "%~f0"\r\n')
            subprocess.Popen(["cmd", "/c", bat],
                             creationflags=0x08000000)
            self.after(0, self.destroy)
        except Exception:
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
                        old = self.write_shortcut(path, sys.executable, "")
                        if old and os.path.abspath(sys.executable) not in old:
                            self.write_log(
                                "Atalho antigo corrigido para esta versao.")
                    except Exception:
                        pass
        if os.path.exists(shortcut) or os.path.exists(pinned):
            return
        config = getattr(self, "config", None) or self.load_config()
        if config.get("nao_perguntar_atalho"):
            return
        resposta = self.ask_shortcut()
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
            target, arguments = sys.executable, ""
        else:
            target = sys.executable.replace("python.exe", "pythonw.exe")
            arguments = f'"{os.path.abspath(__file__)}"'
        try:
            self.write_shortcut(shortcut, target, arguments)
            if os.path.exists(shortcut):
                self.write_log("Atalho criado na Area de Trabalho.")
        except Exception:
            pass

    def ask_shortcut(self):
        # Pop-up classico de tres opcoes: Sim, Nao e Nao perguntar novamente.
        dialog = tk.Toplevel(self)
        dialog.title("Modo Foco")
        dialog.configure(bg="#0d1117")
        dialog.resizable(False, False)
        dialog.transient(self)
        dialog.grab_set()
        dialog.attributes("-topmost", True)
        dialog.lift()
        dialog.focus_force()
        ttk.Label(dialog, padding=(16, 14),
                  text="Quer criar um atalho do Modo Foco na Área de Trabalho?"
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
        ttk.Button(row, text="Não perguntar novamente",
                   command=lambda: choose("nunca")).pack(side="left", padx=4)
        dialog.protocol("WM_DELETE_WINDOW", lambda: choose("nao"))
        self.wait_window(dialog)
        return result["value"]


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
        style.configure("TNotebook.Tab", background="#161b22", foreground="#8b949e",
                        padding=(16, 7), font=("Segoe UI", 10, "bold"))
        style.map("TNotebook.Tab", background=[("selected", "#1f6feb")],
                  foreground=[("selected", "white")])
        style.configure("TCombobox", fieldbackground="#161b22", foreground="#e6edf3")

        header = ttk.Frame(self, padding=(14, 12, 14, 2))
        header.pack(fill="x")
        ttk.Label(header, text="MODO FOCO", font=("Segoe UI", 20, "bold"),
                  foreground="#58a6ff").pack(side="left")
        ttk.Label(header, text="  so roda o que voce deixar",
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
        config_tab = ttk.Frame(notebook)
        self.config_tab = config_tab
        notebook.add(config_tab, text="Configurações")
        help_tab = ttk.Frame(notebook)
        notebook.add(help_tab, text="Ajuda")
        self.build_config_tab(self.scrollable(config_tab))
        self.build_priority_tab(prio_tab)
        self.build_cpu_tab(cpu_tab)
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
        self._definir_opcoes_perfil(next(iter(self.profiles)))
        self.profile_box.pack(side="left", padx=6)
        self.profile_box.bind("<<ComboboxSelected>>", lambda _e: self.apply_profile_checks())
        ttk.Button(top, text="Salvar perfil", command=self.save_current_profile).pack(side="left", padx=3)
        ttk.Button(top, text="Novo perfil", command=self.new_profile).pack(side="left", padx=3)
        ttk.Button(top, text="Excluir perfil", command=self.delete_profile).pack(side="left", padx=3)

        ttk.Label(tab, text="Marque o que PODE rodar. So aplicativo conhecido desta lista fecha.\n"
                            "Servico, driver, licenca e desconhecido nunca fecham, nem aparecem aqui.",
                  padding=(10, 0), foreground="#8b949e").pack(anchor="w")

        container = ttk.Frame(tab, padding=10)
        container.pack(fill="both", expand=True)
        self.canvas = tk.Canvas(container, highlightthickness=0, bg="#0d1117")
        scrollbar = ttk.Scrollbar(container, orient="vertical", command=self.canvas.yview)
        self.list_frame = ttk.Frame(self.canvas)
        self.list_frame.bind("<Configure>",
                             lambda _e: self.canvas.configure(scrollregion=self.canvas.bbox("all")))
        self.canvas.create_window((0, 0), window=self.list_frame, anchor="nw")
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
        tk.Label(tab, textvariable=self.status_var, bg="#0d1117",
                 fg="#e6edf3", font=("Segoe UI", 12, "bold"),
                 anchor="w").pack(fill="x", padx=12, pady=(2, 4))

        self.log = tk.Text(tab, height=7, state="disabled", wrap="word",
                           bg="#161b22", fg="#8b949e", font=("Consolas", 9),
                           borderwidth=0, padx=8, pady=6)
        self.log.pack(fill="x", padx=10, pady=(0, 10))

    def load_config(self):
        try:
            with open(CONFIG_FILE, encoding="utf-8") as fh:
                data = json.load(fh)
            if isinstance(data, dict):
                return data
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
        ttk.Label(
            tab, foreground="#8b949e", padding=(12, 0),
            text="Esta funcionalidade só funciona se for ativada/desativada "
                 "antes de ativar o modo foco.\n"
                 "Desligada, o Modo Foco nem registra o que estava aberto, "
                 "então não há o que reabrir depois.").pack(anchor="w")
        self.restore_game_var = tk.BooleanVar(
            value=bool(self.config.get("restaurar_ao_fechar_jogo", False)))
        ttk.Checkbutton(
            tab, variable=self.restore_game_var,
            text="Desativar o foco sozinho quando o jogo fechar",
            command=self.save_config).pack(anchor="w", padx=12, pady=(10, 2))
        ttk.Label(
            tab, foreground="#8b949e", padding=(12, 0),
            text="Complemento da opção acima: o jogo fechou, o foco "
                 "desliga sozinho e o que\n"
                 "foi fechado reabre, se a opção de reabrir estiver "
                 "ligada.").pack(anchor="w")
        self.update_open_var = tk.BooleanVar(
            value=bool(self.config.get("perguntar_atualizacao_aberto", True)))
        ttk.Checkbutton(
            tab, variable=self.update_open_var,
            text="Perguntar atualização com o "
                 "aplicativo aberto",
            command=self._update_open_changed).pack(anchor="w", padx=12, pady=(14, 2))
        self.update_interval_anchor = ttk.Label(
            tab, foreground="#8b949e", padding=(12, 0),
            text="Desligada, ele só pergunta ao abrir. O tempo entre "
                 "perguntas é escolhido abaixo.\nNa caixinha, "
                 "\"Não perguntar mais desta versão\" fica salvo e\n"
                 "persiste entre aberturas e atualizações: só volta a "
                 "perguntar quando sair versão mais nova.").pack(anchor="w")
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
            tab, padding=(12, 14), text="Limitador de RAM do guarda")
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
        ttk.Label(
            tab, foreground="#8b949e", padding=(12, 0),
            text="Vale para aplicativo conhecido fora do perfil que "
                 "reabrir durante o foco.\n"
                 "Desconhecido, serviço e driver nunca são tocados, "
                 "com ou sem limitador.").pack(anchor="w")

        max_att = int(self.config.get("limite_fechamentos", 0))
        att_options = {"Desligado": 0, "1 vez": 1, "3 vezes": 3,
                       "5 vezes": 5, "10 vezes": 10,
                       "Indefinidamente": -1}
        att_label = next((k for k, v in att_options.items()
                          if v == max_att), "Desligado")
        att_row = ttk.Frame(tab)
        att_row.pack(anchor="w", padx=12, pady=(12, 0))
        ttk.Label(att_row,
                  text="Fechar o mesmo aplicativo no máximo").pack(
                      side="left")
        self.attempts_var = tk.StringVar(value=att_label)
        self.attempts_options = att_options
        att_box = ttk.Combobox(
            att_row, textvariable=self.attempts_var, width=16,
            state="readonly", values=list(att_options))
        att_box.pack(side="left", padx=6)
        att_box.bind("<<ComboboxSelected>>", self._attempts_changed)
        ttk.Label(
            tab, foreground="#8b949e", padding=(12, 0),
            text="Desligado é o padrão: quem decide é você. "
                 "Desligado, o guarda não fecha\n"
                 "de novo quem reabrir durante o foco.").pack(anchor="w")
        ttk.Label(
            tab, foreground="#d29922", padding=(12, 0),
            text="Aviso do indefinidamente: aplicativo que o Windows "
                 "reabre sozinho vai ser\n"
                 "fechado sem parar, a cada 15 segundos. Isso pode "
                 "gastar processador,\n"
                 "fazer o aplicativo perder trabalho não salvo e "
                 "virar um loop.").pack(anchor="w")
        self.game_var = tk.BooleanVar(
            value=bool(self.config.get("ativar_ao_abrir_jogo", False)))
        ttk.Checkbutton(
            tab, variable=self.game_var,
            text="Oferecer ativar o foco quando um jogo abrir",
            command=self.save_config).pack(anchor="w", padx=12, pady=(14, 2))
        ttk.Label(
            tab, foreground="#8b949e", padding=(12, 0),
            text="Battlefield, Genshin, Roblox ou League abriu, a "
                 "confirmação de ativar aparece na hora.\n"
                 "Atalho global: Ctrl+Alt+F liga e desliga o foco de "
                 "qualquer lugar.").pack(anchor="w")
        self.tray_var = tk.BooleanVar(
            value=bool(self.config.get("minimizar_ocultos", False)))
        ttk.Checkbutton(
            tab, variable=self.tray_var,
            text="Minimizar para os ícones ocultos",
            command=self.save_config).pack(anchor="w", padx=12, pady=(14, 2))
        ttk.Label(
            tab, foreground="#8b949e", padding=(12, 0),
            text="Minimizar esconde a janela e deixa o Modo Foco nos "
                 "ícones ocultos, perto do relógio.\n"
                 "Duplo clique no ícone abre de volta; botão direito "
                 "tem Abrir, Configurações, Ativar/Desativar foco e Fechar.").pack(anchor="w")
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

    def _attempts_changed(self, _event=None):
        self.config["limite_fechamentos"] = self.attempts_options[
            self.attempts_var.get()]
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
        if hasattr(self, "update_open_var"):
            self.config["perguntar_atualizacao_aberto"] = bool(
                self.update_open_var.get())
        if hasattr(self, "cpu_on_var"):
            self.config["limitador_cpu_ligado"] = bool(
                self.cpu_on_var.get())
            base, _fisicos, _logicos = base_teto_cpu()
            opcao = self.cpu_cap_var.get()
            if opcao == CPU_CUSTOM_LABEL:
                nucleos = parse_nucleos(
                    self.cpu_custom_var.get()
                    if hasattr(self, "cpu_custom_var") else "", base,
                    getattr(self, "_cpu_custom_last", 1.0))
                self._cpu_custom_last = nucleos
                # Mostra o valor corrigido (faixa da maquina ou
                # ultimo valido), sem erro feio.
                if hasattr(self, "cpu_custom_var"):
                    self.cpu_custom_var.set(formatar_nucleos(nucleos))
                self.config["limitador_cpu_personalizado"] = nucleos
            elif opcao in CPU_CORE_OPTIONS:
                nucleos = clamp_nucleos(CPU_CORE_OPTIONS[opcao], base)
                # Guarda o personalizado para quando voltar a ele.
                self.config["limitador_cpu_personalizado"] = \
                    parse_nucleos(
                        self.cpu_custom_var.get()
                        if hasattr(self, "cpu_custom_var") else "", base,
                        getattr(self, "_cpu_custom_last", 1.0))
            else:
                opcao = "Um núcleo"
                nucleos = clamp_nucleos(1.0, base)
            self.config["limitador_cpu_opcao"] = opcao
            self.config["limitador_cpu_nucleos"] = nucleos
            try:
                gatilho = int(self.cpu_trigger_var.get())
            except (TypeError, ValueError):
                gatilho = 3
            gatilho = max(1, min(CPU_TRIGGER_MAX_SECONDS, gatilho))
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
        # que esta limitado abre esta aba e ve a lista ao vivo.
        self.cpu_status = {}
        self.cpu_desistidos = []
        ttk.Label(tab, text="Limitador de CPU", font=("Segoe UI", 14, "bold"),
                  padding=(12, 12)).pack(anchor="w")
        ttk.Label(
            tab, foreground="#8b949e", padding=(12, 0),
            text="Durante o foco, quem estiver fora do perfil e passar do "
                 "teto pelo tempo do\ngatilho fica limitado ao teto, com a "
                 "família inteira somada. Quem está no perfil\n"
                 "(pai e filhos) nunca é limitado. Sistema, serviço e "
                 "processo do Windows\nnunca são tocados. Sem aviso na tela: "
                 "o foco trabalha em silêncio.").pack(anchor="w")
        self.cpu_on_var = tk.BooleanVar(
            value=bool(self.config.get("limitador_cpu_ligado", False)))
        ttk.Checkbutton(
            tab, variable=self.cpu_on_var,
            text="Ligar o limitador de CPU durante o foco",
            command=self.save_config).pack(anchor="w", padx=12, pady=(14, 2))
        ttk.Label(
            tab, foreground="#8b949e", padding=(12, 0),
            text="Desligado é o padrão, igual ao limitador de RAM: "
                 "quem decide é você.").pack(anchor="w")
        base, _fisicos, _logicos = base_teto_cpu()
        # Valor salvo corrigido para os nucleos desta maquina (ex.:
        # personalizado 8 salvo, maquina de 4: vira 4 ja na abertura).
        label, nucleos, personalizado = nucleos_do_config(
            self.config, base)
        self.config["limitador_cpu_opcao"] = label
        self.config["limitador_cpu_nucleos"] = nucleos
        self.config["limitador_cpu_personalizado"] = personalizado
        self._cpu_custom_last = personalizado
        row = ttk.Frame(tab)
        row.pack(anchor="w", padx=12, pady=(14, 2))
        ttk.Label(row, text="Teto por família:").pack(side="left")
        self.cpu_cap_var = tk.StringVar(value=label)
        cap_box = ttk.Combobox(
            row, textvariable=self.cpu_cap_var, width=16,
            state="readonly",
            values=list(CPU_CORE_OPTIONS) + [CPU_CUSTOM_LABEL])
        cap_box.pack(side="left", padx=6)
        cap_box.bind("<<ComboboxSelected>>", lambda _e: self.save_config())
        self.cpu_custom_var = tk.StringVar(
            value=formatar_nucleos(personalizado))
        self.cpu_custom_entry = ttk.Entry(
            row, textvariable=self.cpu_custom_var, width=6)
        # Decimal: a faixa (0,5 ate os nucleos da maquina) continua
        # corrigida ao sair/Enter, para o percentual ao vivo mostrar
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
            row, foreground="#8b949e",
            text=f"núcleos (0,5 a {formatar_nucleos(base)})")
        self.cpu_cap_info = ttk.Label(row, foreground="#8b949e")
        self.cpu_cap_info.pack(side="left")
        self._cpu_cap_info_update()
        row2 = ttk.Frame(tab)
        row2.pack(anchor="w", padx=12, pady=(10, 2))
        ttk.Label(row2, text="Tempo do gatilho:").pack(side="left")
        self.cpu_trigger_var = tk.StringVar(
            value=str(int(self.config.get("limitador_cpu_gatilho_seg", 3))))
        trigger = ttk.Spinbox(row2, textvariable=self.cpu_trigger_var,
                              width=6, from_=1, to=CPU_TRIGGER_MAX_SECONDS,
                              command=self.save_config)
        aplicar_validacao_entrada(trigger, "inteiro",
                                  CPU_TRIGGER_MAX_SECONDS)
        trigger.pack(side="left", padx=6)
        trigger.bind("<FocusOut>", lambda _e: self.save_config())
        trigger.bind("<Return>", lambda _e: self.save_config())
        ttk.Label(row2, text="segundos acima do teto para limitar",
                  foreground="#8b949e").pack(side="left")
        ttk.Label(tab, text="Limitado agora", font=("Segoe UI", 11, "bold"),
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
                    self.cpu_custom_entry.pack(
                        side="left", padx=(0, 4),
                        before=self.cpu_cap_info)
                    self.cpu_custom_label.pack(
                        side="left", padx=(0, 6),
                        before=self.cpu_cap_info)
            else:
                self.cpu_custom_entry.pack_forget()
                self.cpu_custom_label.pack_forget()
        if personalizado:
            nucleos = parse_nucleos(
                self.cpu_custom_var.get(), base,
                getattr(self, "_cpu_custom_last", 1.0))
        else:
            nucleos = clamp_nucleos(
                CPU_CORE_OPTIONS.get(opcao, 1.0), base)
        if hasattr(self, "cpu_cap_info"):
            self.cpu_cap_info.configure(
                text=texto_teto_cpu(nucleos, fisicos, logicos))

    def _cpu_list_refresh(self):
        try:
            lines = []
            for info in sorted(getattr(self, "cpu_status", {}).values(),
                               key=lambda i: -i.get("uso", 0)):
                lines.append(
                    f"{info['name']}  -  usando {info['uso']:.1f}%  -  "
                    f"teto {info['teto']:.1f}%  ({info['processos']} "
                    f"processo(s))")
            for nome in getattr(self, "cpu_desistidos", []):
                lines.append(f"{nome}  -  renasce toda hora, "
                             "limitador desistiu nesta sessão")
            if not lines:
                lines = ["Nada limitado agora."]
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

    # Seletor de perfil mostra o nome cortado (nome_exibicao), mas
    # por dentro quem manda e o nome completo: o mapa traduz o
    # texto da caixinha de volta para o perfil de verdade.
    def _definir_opcoes_perfil(self, selecionado):
        self._perfil_exibicao = mapa_exibicao(
            list(self.profiles), NOME_PERFIL_LIMITE_FOCO)
        if selecionado not in self.profiles:
            selecionado = next(iter(self.profiles))
        self.profile_box.configure(values=list(self._perfil_exibicao))
        self.profile_var.set(next(
            exibido for exibido, completo in self._perfil_exibicao.items()
            if completo == selecionado))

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
        ttk.Label(tab, text="Aplicativos rodando agora. Marque os que quer ajustar,\n"
                            "escolha o nivel de cada um e clique em Aplicar.\n"
                            "Tempo real pode travar o PC: use so se souber o que esta fazendo.",
                  padding=(10, 10), foreground="#8b949e").pack(anchor="w")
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
        ttk.Label(tab, padding=(10, 8, 10, 0), foreground="#8b949e",
                  text="Vincular este perfil de prioridade aos perfis de foco "
                       "(pode ser varios, e um foco pode ter varios):").pack(anchor="w")
        self.prio_link_frame = ttk.Frame(tab, padding=(10, 2))
        self.prio_link_frame.pack(fill="x")
        bar = ttk.Frame(tab, padding=(10, 6, 10, 0))
        bar.pack(fill="x")
        ttk.Button(bar, text="Aplicar prioridade", style="Accent.TButton",
                   command=self.apply_priority).pack(side="left")
        container = ttk.Frame(tab, padding=10)
        container.pack(fill="both", expand=True)
        self.prio_canvas = tk.Canvas(container, highlightthickness=0, bg="#0d1117")
        scrollbar = ttk.Scrollbar(container, orient="vertical",
                                  command=self.prio_canvas.yview)
        self.prio_frame = ttk.Frame(self.prio_canvas)
        self.prio_frame.bind(
            "<Configure>",
            lambda _e: self.prio_canvas.configure(
                scrollregion=self.prio_canvas.bbox("all")))
        self.prio_canvas.create_window((0, 0), window=self.prio_frame, anchor="nw")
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
                      + f"  -  {mb:.0f} MB  ({len(group['pids'])} processo(s))"),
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
        # de novo tira do perfil. O perfil e aplicado sozinho sempre
        # que o aplicativo estiver rodando.
        self.priority_profile = {
            lower: level.get()
            for lower, (check, level, _p) in self.prio_rows.items()
            if check.get()}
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
            "Ele e aplicado sozinho sempre que o aplicativo abrir.\n"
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
        self.write_log(f"Prioridade aplicada em {applied} processo(s)"
                       + (f", {failed} recusado(s) pelo Windows." if failed else "."))
        messagebox.showinfo(
            "Modo Foco",
            f"Prioridade aplicada em {applied} processo(s)."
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
            self._check_game_started(groups)
        except Exception:
            pass
        self.after(4000, self.auto_refresh)

    def _check_game_started(self, groups):
        # Opcao nas Configuracoes: jogo do perfil abriu, oferece
        # ativar o foco na hora (com a mesma confirmacao de sempre).
        current = {g["lower"] for g in groups}
        started = newly_started_games(getattr(self, "_games_seen", set()),
                                      current)
        self._games_seen = current & GAME_EXES
        config = getattr(self, "config", None) or {}
        if (started and not self.focus_active
                and config.get("ativar_ao_abrir_jogo")):
            self.deiconify()
            self.lift()
            self.activate()
        if (self.focus_active
                and config.get("restaurar_ao_fechar_jogo")):
            if current & GAME_EXES:
                self._game_gone_checks = 0
                self._game_was_running = True
            elif getattr(self, "_game_was_running", False):
                self._game_gone_checks = getattr(
                    self, "_game_gone_checks", 0) + 1
                if self._game_gone_checks >= 2:
                    self._game_was_running = False
                    self._game_gone_checks = 0
                    self.restore()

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
        for group in self.groups:
            lower = group["lower"]
            var = self.check_vars[lower]
            mb = group["memory"] / (1024 * 1024)
            if group.get("is_webview"):
                kind = ("órfão, fecha sozinho" if group.get("orphan")
                        else "fecha junto com o dono")
            else:
                kind = "janela aberta" if group["has_window"] else "segundo plano / icone oculto"
            publisher = publisher_of(group.get("path", ""))
            who = f"  -  {publisher}" if publisher else ""
            label = (f"{group['name']}{who}  -  {mb:.0f} MB  -  {kind}  "
                     f"({len(group['pids'])} processo(s))")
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
                command=lambda n=lower: self._check_toggled(n)
            ).pack(side="left", anchor="w")
            if linhas and lower in abertos:
                for linha in linhas:
                    ttk.Label(self.list_frame, foreground="#8b949e",
                              text=linha).pack(
                                  anchor="w", padx=(28, 0), pady=0)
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
        texto = (f"{len(self.groups)} aplicativos fechaveis  -  "
                 f"{total_mb:.0f} MB somados  -  ativar libera "
                 f"~{free_mb:.0f} MB")
        oculto = getattr(self, "_webview_oculto_mb", 0) or 0
        if oculto >= 1:
            # WebView2 de dono do Windows (Widgets, pesquisa e
            # afins) nao aparece nem fecha: a memoria dele nao e
            # liberavel pelo foco, e o rodape diz isso em vez de
            # deixar a soma parecer errada.
            texto += (f"  |  WebView2 do Windows ~{oculto:.0f} MB "
                      "oculto (dono do sistema, nao fecha)")
        self.status_var.set(texto)

    def _check_toggled(self, lower):
        group = next((g for g in self.groups if g["lower"] == lower), {})
        if not self.check_vars[lower].get():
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
                    aviso += (f"\nAviso: {group['name']} está sem dono "
                              "vivo e fecha sozinho.")
            if not messagebox.askyesno(
                    "Ativar foco",
                    f"Fechar estes aplicativos?\n\n{names}{extra}{aviso}\n\n"
                    "Quem tiver trabalho nao salvo vai pedir para salvar antes."):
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

        # 1) Fecha com educacao quem tem janela (permite salvar trabalho).
        for group in groups:
            if group["lower"] in allowed:
                continue
            for pid in group["pids"]:
                for hwnd in windows.get(pid, []):
                    user32.PostMessageW(hwnd, WM_CLOSE, 0, 0)
        time.sleep(3)

        # 2) O que sobrou fora da lista, encerra. Dono primeiro,
        # WebView2 por ultimo: se o dono sobreviveu, o grupo dele
        # nao e tocado (painel em branco, nunca).
        remaining = {p["pid"]: p for p in list_processes()}
        ordenados = sorted(groups, key=lambda g: bool(g.get("is_webview")))
        for group in ordenados:
            if group["lower"] in allowed:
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

    def _activate_done(self, closed_names, allowed, before=None):
        self.focus_active = True
        self._update_toggle_btn()
        self.toggle_btn.configure(state="normal")
        self.write_log(f"Foco ativado. Fechados: {', '.join(closed_names) or 'nenhum'}.")
        self.write_log("Energia em desempenho maximo, prioridade alta e barra de tarefas quieta.")
        self.write_log("Guarda ligado: quem tentar voltar durante o foco fecha de novo.")
        after = ram_status()
        if before and after:
            gained = after[2] - before[2]
            self.write_log(
                f"RAM livre: {before[2]:.1f} GB -> {after[2]:.1f} GB "
                f"({gained:+.1f} GB).")
        self.guard_allowed = allowed
        self.guard_on = True
        self._guard_generation = getattr(self, "_guard_generation", 0) + 1
        generation = self._guard_generation
        threading.Thread(target=self._guard_worker, args=(generation,),
                         daemon=True).start()
        # Limitador de CPU vigia junto; desligado nas configuracoes,
        # ele fica quieto e sem tocar em nada.
        threading.Thread(target=self._cpu_limiter_worker,
                         args=(generation,), daemon=True).start()
        self.refresh()

    def _guard_worker(self, generation=None):
        # Guarda: fecha quem voltar fora do perfil, respeitando o
        # limitador de RAM e o numero de tentativas das Configuracoes.
        # Desconhecido, servico e driver nunca entram: so lista fechada.
        attempts = {}
        while getattr(self, "guard_on", False) and \
                generation == getattr(self, "_guard_generation", None):
            time.sleep(15)
            if not getattr(self, "guard_on", False) or \
                    generation != getattr(self, "_guard_generation", None):
                break
            try:
                config = getattr(self, "config", None) or {}
                limit_mb = config.get("limitador_ram_mb", 0)
                max_attempts = config.get("limite_fechamentos", 0)
                memory = {}
                procs = {}
                processes = list_processes()
                for proc in processes:
                    lower = proc["lower"]
                    if lower in CLOSEABLE and lower not in self.guard_allowed:
                        memory[lower] = memory.get(lower, 0) + proc["memory"]
                        procs.setdefault(lower, []).append(proc["pid"])
                for lower, pids in procs.items():
                    if attempts_exhausted(attempts.get(lower, 0),
                                          max_attempts):
                        continue
                    if not over_ram_limit(memory[lower] / (1024 * 1024),
                                          limit_mb):
                        continue
                    for pid in pids:
                        terminate(pid)
                    attempts[lower] = attempts.get(lower, 0) + 1
                # WebView2 no guarda: so orfao fecha. Com dono vivo,
                # quem fecha e o dono (acima); o grupo some junto ou
                # vira orfao no proximo ciclo. Dono no perfil: intocado.
                vivos = {p["lower"] for p in processes}
                for group in webview_groups(processes):
                    if not group.get("orphan"):
                        continue
                    if group.get("owner") in vivos:
                        continue
                    key = group["lower"]
                    if attempts_exhausted(attempts.get(key, 0),
                                          max_attempts):
                        continue
                    if not over_ram_limit(
                            group["memory"] / (1024 * 1024), limit_mb):
                        continue
                    for pid in group["pids"]:
                        terminate(pid)
                    attempts[key] = attempts.get(key, 0) + 1
            except Exception:
                pass

    def _cpu_limiter_worker(self, generation=None):
        # Limitador de CPU integrado ao guarda: vigia o foco inteiro,
        # de 1 em 1 segundo (o gatilho e de segundos, o guarda de
        # fechamento continua no ciclo dele). Silencio total: nada
        # aparece na tela, o estado fica na aba Limitador de CPU.
        # Teto na base dos nucleos fisicos (1 nucleo fisico em 8 =
        # 12,5%); uso medido em % do total da maquina (threads),
        # que e a mesma unidade do CpuRate do Job Object.
        cores, _fisicos, logicos = base_teto_cpu()
        jobs = {}          # chave da familia -> handle do job
        job_pids = {}      # chave -> pids ja dentro do job
        falhou = set()     # pid que o Windows recusou no job
        tempos = {}        # pid -> (segundos de CPU, instante)
        sistema = {}       # pid -> True/False/None (conta SYSTEM)
        renasce = RastreadorRenasce()
        limitados_antes = {}  # nome -> pids limitados no ciclo anterior
        gatilho = None
        teto_atual = None
        proc_cache = {}
        try:
            while getattr(self, "guard_on", False) and \
                    generation == getattr(self, "_guard_generation", None):
                time.sleep(1)
                if not getattr(self, "guard_on", False) or \
                        generation != getattr(
                            self, "_guard_generation", None):
                    break
                try:
                    config = getattr(self, "config", None) or {}
                    if not config.get("limitador_cpu_ligado", False):
                        if jobs:
                            for job in jobs.values():
                                job_definir_teto(job, None)
                            self.cpu_status = {}
                        gatilho = None
                        continue
                    # Mesmo valor da aba (preset ou personalizado),
                    # corrigido para os nucleos desta maquina.
                    nucleos = clamp_nucleos(
                        config.get("limitador_cpu_nucleos", 1.0), cores)
                    teto = cpu_cap_percent(cores, nucleos)
                    segundos = int(config.get(
                        "limitador_cpu_gatilho_seg", 3))
                    if gatilho is None or teto != teto_atual \
                            or gatilho.segundos != max(1, segundos):
                        # Configuracao mudou: gatilho novo, teto novo
                        # aplicado nos jobs que ja existem.
                        gatilho = GatilhoCpu(teto, segundos)
                        teto_atual = teto
                        for key in list(jobs):
                            job_definir_teto(jobs[key], None)
                    allowed = expand_webview_allowed(
                        set(getattr(self, "guard_allowed", set())),
                        self.groups)
                    processes = list_processes(cache=proc_cache)
                    by_pid = {p["pid"]: p for p in processes}
                    proc_cache = {pid: v for pid, v in proc_cache.items()
                                  if pid in by_pid}
                    for proc in processes:
                        proc["parent_lower"] = by_pid.get(
                            proc.get("parent", 0), {}).get("lower", "")
                        if proc["pid"] not in sistema:
                            sistema[proc["pid"]] = process_is_system(
                                proc["pid"])
                        proc["is_system"] = sistema[proc["pid"]]
                    agora = time.time()
                    # Uso por processo: delta do tempo de CPU acumulado.
                    uso_pid = {}
                    novos_tempos = {}
                    for proc in processes:
                        total = process_cpu_seconds(proc["pid"])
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
                    falhou &= set(by_pid)
                    # Familias candidatas, sem repetir processo.
                    familias = {}
                    ja_vistos = set()
                    for proc in processes:
                        if proc["pid"] in ja_vistos:
                            continue
                        familia = cpu_family(proc, processes, allowed)
                        if familia is None:
                            continue
                        key, name, pids = familia
                        ja_vistos.update(pids)
                        if key not in familias:
                            familias[key] = (name, pids)
                    # Quem estava limitado e sumiu: se voltar com nome
                    # novo (pid novo) varias vezes, desiste dele.
                    status = {}
                    limitados_agora = {}
                    for key, (name, pids) in familias.items():
                        uso = sum(uso_pid.get(pid, 0.0) for pid in pids)
                        nome_chave = name.lower()
                        if nome_chave in renasce.desistidos:
                            if key in jobs:
                                job_definir_teto(jobs[key], None)
                            gatilho.forget(key)
                            continue
                        if not gatilho.update(key, uso, agora):
                            if key in jobs:
                                job_definir_teto(jobs[key], None)
                            continue
                        # Passou do gatilho: aplica o teto na familia.
                        if key not in jobs:
                            job = job_criar()
                            if not job:
                                continue
                            jobs[key] = job
                            job_pids[key] = set()
                        job = jobs[key]
                        job_definir_teto(job, teto)
                        for pid in pids:
                            if pid not in job_pids[key] \
                                    and pid not in falhou:
                                if job_adicionar(job, pid):
                                    job_pids[key].add(pid)
                                else:
                                    # Ja esta em outro job (sandbox e
                                    # afins): nao briga, tenta so com
                                    # pid novo.
                                    falhou.add(pid)
                        limitados_agora[nome_chave] = set(pids)
                        recusado = not (job_pids[key] & set(pids))
                        status[key] = {
                            "name": name + (" (Windows recusou o teto)"
                                            if recusado else ""),
                            "uso": uso, "teto": teto,
                            "processos": len(pids)}
                    for nome, pids_antes in limitados_antes.items():
                        pids_agora = limitados_agora.get(nome, set())
                        if pids_antes and not (pids_antes & pids_agora) \
                                and nome in {n.lower() for n, _p
                                             in familias.values()}:
                            if renasce.registrar_volta(nome, agora):
                                self.cpu_desistidos = sorted(
                                    renasce.desistidos)
                    limitados_antes = limitados_agora
                    self.cpu_status = status
                except Exception:
                    pass
        finally:
            # Foco acabou: remove todos os tetos e fecha os jobs.
            # Sem KILL_ON_JOB_CLOSE, fechar o handle nao mata ninguem.
            for job in jobs.values():
                job_definir_teto(job, None)
                if kernel32 is not None:
                    kernel32.CloseHandle(job)
            self.cpu_status = {}

    def restore(self):
        self.guard_on = False
        self._guard_generation = getattr(self, "_guard_generation", 0) + 1
        self.focus_active = False
        self._update_toggle_btn()
        try:
            with open(STATE_FILE, encoding="utf-8") as fh:
                state = json.load(fh)
        except Exception:
            messagebox.showinfo("Modo Foco", "Nenhum foco ativo para desligar.")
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


_mutex = None


def single_instance():
    """False se ja existe um Modo Foco aberto. Espera alguns segundos
    para nao brigar com a reabertura do atualizador."""
    global _mutex
    if os.name != "nt":
        return True
    for _ in range(30):
        _mutex = kernel32.CreateMutexW(None, False, "ModoFocoUnico")
        if kernel32.GetLastError() != 183:  # ERROR_ALREADY_EXISTS
            return True
        if _mutex:
            kernel32.CloseHandle(_mutex)
        time.sleep(0.1)
    return False


if __name__ == "__main__":
    if not single_instance():
        sys.exit(0)
    if sys.platform != "win32":
        raise SystemExit("Modo Foco e para Windows.")
    ModoFoco().mainloop()
