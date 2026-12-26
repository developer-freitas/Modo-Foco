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
from tkinter import messagebox, simpledialog, ttk

VERSION = "1.9.0.0"  # MAJOR.MINOR.PATCH.BUILD; BUILD entra no CI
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


def list_processes():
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
                result.append({
                    "pid": pid, "parent": entry.th32ParentProcessID,
                    "name": name, "lower": name.lower(),
                    "path": process_path(pid), "memory": process_memory(pid),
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


def update_interval_minutes(config):
    """Intervalo escolhido, com 30 de padrao e trava nos valores da lista."""
    try:
        minutes = int(config.get("intervalo_atualizacao_minutos", 30))
    except (TypeError, ValueError):
        return 30
    return max(1, min(1440, minutes))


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
    return sorted(groups.values(), key=lambda g: -g["memory"])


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
            for lower, level in linked_levels(self.priority_data, self.profile_var.get()).items():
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
        config_tab = ttk.Frame(notebook)
        self.config_tab = config_tab
        notebook.add(config_tab, text="Configurações")
        help_tab = ttk.Frame(notebook)
        notebook.add(help_tab, text="Ajuda")
        self.build_config_tab(self.scrollable(config_tab))
        self.build_priority_tab(prio_tab)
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
        self.profile_var = tk.StringVar(value=next(iter(self.profiles)))
        self.profile_box = ttk.Combobox(top, textvariable=self.profile_var,
                                        values=list(self.profiles), state="readonly", width=26)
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
            return
        self.config["limitador_ram_mb"] = max(1, min(value, 65536))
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
        if hasattr(self, "update_interval_var"):
            chosen = self.update_interval_var.get()
            if chosen == "Personalizado":
                chosen = getattr(self, "update_custom_var", None)
                chosen = chosen.get() if chosen else 30
            self.config["intervalo_atualizacao_minutos"] = \
                update_interval_minutes(
                    {"intervalo_atualizacao_minutos": chosen})
        try:
            with open(CONFIG_FILE, "w", encoding="utf-8") as fh:
                json.dump(self.config, fh, ensure_ascii=False, indent=2)
        except OSError:
            pass
        self.write_log("Configurações salvas.")


    def build_priority_tab(self, tab):
        ttk.Label(tab, text="Aplicativos rodando agora. Marque os que quer ajustar,\n"
                            "escolha o nivel de cada um e clique em Aplicar.\n"
                            "Tempo real pode travar o PC: use so se souber o que esta fazendo.",
                  padding=(10, 10), foreground="#8b949e").pack(anchor="w")
        top = ttk.Frame(tab, padding=(10, 0))
        top.pack(fill="x")
        ttk.Label(top, text="Perfil de prioridade:").pack(side="left")
        self.prio_profile_var = tk.StringVar(value="Padrao")
        self.prio_profile_box = ttk.Combobox(
            top, textvariable=self.prio_profile_var, state="readonly",
            width=24, values=["Padrao"])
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
        self.prio_profile_var.set(self.priority_data["selected"])
        self.prio_profile_box.configure(
            values=list(self.priority_data["profiles"]))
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
        current = self.prio_profile_var.get()
        for focus in self.profiles:
            var = tk.BooleanVar(
                value=current in self.priority_data["links"].get(focus, []))
            self.prio_link_vars[focus] = var
            ttk.Checkbutton(self.prio_link_frame, variable=var, text=focus,
                            command=self._prio_link_changed).pack(
                                side="left", padx=6)

    def _prio_link_changed(self):
        current = self.prio_profile_var.get()
        for focus, var in self.prio_link_vars.items():
            linked = self.priority_data["links"].setdefault(focus, [])
            if var.get() and current not in linked:
                linked.append(current)
            elif not var.get() and current in linked:
                linked.remove(current)
        self._save_priority_data()
        self.write_log(f"Vinculos de '{current}' atualizados.")

    def _prio_profile_selected(self):
        name = self.prio_profile_var.get()
        self.priority_data["selected"] = name
        self.priority_profile = self.priority_data["profiles"].get(name, {})
        self._save_priority_data()
        self._prio_signature = None
        self.prio_rows = {}
        self._rebuild_prio_links()
        self.refresh_priority()

    def new_priority_profile(self):
        name = simpledialog.askstring(
            "Novo perfil de prioridade", "Nome do perfil:", parent=self)
        if not name or not name.strip():
            return
        name = name.strip()
        self.priority_data["profiles"].setdefault(name, {})
        self.prio_profile_box.configure(
            values=list(self.priority_data["profiles"]))
        self.prio_profile_var.set(name)
        self._prio_profile_selected()

    def delete_priority_profile(self):
        name = self.prio_profile_var.get()
        if len(self.priority_data["profiles"]) <= 1:
            messagebox.showinfo("Modo Foco", "Precisa sobrar pelo menos um perfil.")
            return
        if not messagebox.askyesno("Excluir perfil", f"Excluir '{name}'?"):
            return
        del self.priority_data["profiles"][name]
        for linked in self.priority_data["links"].values():
            if name in linked:
                linked.remove(name)
        first = next(iter(self.priority_data["profiles"]))
        self.prio_profile_box.configure(
            values=list(self.priority_data["profiles"]))
        self.prio_profile_var.set(first)
        self._prio_profile_selected()

    def save_priority_profile(self):
        # Salva os marcados com o nivel de cada um. Desmarcar e salvar
        # de novo tira do perfil. O perfil e aplicado sozinho sempre
        # que o aplicativo estiver rodando.
        self.priority_profile = {
            lower: level.get()
            for lower, (check, level, _p) in self.prio_rows.items()
            if check.get()}
        self.priority_data["profiles"][self.prio_profile_var.get()] = \
            self.priority_profile
        self.priority_data["selected"] = self.prio_profile_var.get()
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
            signature = tuple(sorted(
                (g["lower"], len(g["pids"]), g["has_window"],
                 round(g["memory"] / (50 * 1024 * 1024)))
                for g in groups))
            if signature != getattr(self, "_signature", None):
                self.refresh(groups=groups, signature=signature, quiet=True)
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

    def refresh(self, groups=None, signature=None, quiet=False):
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
            signature = tuple(sorted(
                (g["lower"], len(g["pids"]), g["has_window"],
                 round(g["memory"] / (50 * 1024 * 1024)))
                for g in groups))
        self.groups = groups
        self._signature = signature
        allowed = with_dependencies(self.profiles.get(self.profile_var.get(), []))
        for group in self.groups:
            lower = group["lower"]
            value = previous[lower] if lower in previous else lower in allowed
            var = tk.BooleanVar(value=value)
            self.check_vars[lower] = var
            mb = group["memory"] / (1024 * 1024)
            kind = "janela aberta" if group["has_window"] else "segundo plano / icone oculto"
            publisher = publisher_of(group.get("path", ""))
            who = f"  -  {publisher}" if publisher else ""
            label = (f"{group['name']}{who}  -  {mb:.0f} MB  -  {kind}  "
                     f"({len(group['pids'])} processo(s))")
            ttk.Checkbutton(self.list_frame, text=label, variable=var,
                            command=lambda n=lower: self._check_toggled(n)).pack(anchor="w", pady=1)
        self.canvas.yview_moveto(scroll)
        self._update_status()

    def _update_status(self):
        total_mb = sum(g["memory"] for g in self.groups) / (1024 * 1024)
        free_mb = reclaimable_mb(self.groups, self.selected_allowed())
        self.status_var.set(
            f"{len(self.groups)} aplicativos fechaveis  -  {total_mb:.0f} MB "
            f"somados  -  ativar libera ~{free_mb:.0f} MB")

    def _check_toggled(self, lower):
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

    def apply_profile_checks(self):
        allowed = with_dependencies(
            self.profiles.get(self.profile_var.get(), []))
        for lower, var in self.check_vars.items():
            var.set(lower in allowed)

    def selected_allowed(self):
        # Mantem tambem permitidos do perfil que nao estao rodando agora (ex.: bf4 fechado).
        allowed = {name.lower() for name in self.profiles.get(self.profile_var.get(), [])}
        for lower, var in self.check_vars.items():
            if var.get():
                allowed.add(lower)
            else:
                allowed.discard(lower)
        return with_dependencies(allowed)

    def save_current_profile(self):
        self.profiles[self.profile_var.get()] = sorted(self.selected_allowed())
        self.save_profiles()
        self.write_log(f"Perfil '{self.profile_var.get()}' salvo.")

    def delete_profile(self):
        name = self.profile_var.get()
        if len(self.profiles) <= 1:
            messagebox.showinfo("Modo Foco", "Esse e o unico perfil. Crie outro antes de excluir.")
            return
        if not messagebox.askyesno(
                "Modo Foco", f"Excluir o perfil '{name}' de vez?"):
            return
        del self.profiles[name]
        self.save_profiles()
        self.profile_box.configure(values=list(self.profiles))
        self.profile_var.set(next(iter(self.profiles)))
        self.apply_profile_checks()
        self.write_log(f"Perfil '{name}' excluido.")

    def new_profile(self):
        dialog = tk.Toplevel(self)
        dialog.title("Novo perfil")
        dialog.geometry("320x120")
        ttk.Label(dialog, text="Nome do perfil:", padding=10).pack(anchor="w")
        entry = ttk.Entry(dialog)
        entry.pack(fill="x", padx=10)
        entry.focus_set()

        def create():
            name = entry.get().strip()
            if name and name not in self.profiles:
                self.profiles[name] = sorted(self.selected_allowed())
                self.save_profiles()
                self.profile_box.configure(values=list(self.profiles))
                self.profile_var.set(name)
                self.write_log(f"Perfil '{name}' criado.")
            dialog.destroy()

        ttk.Button(dialog, text="Criar", command=create).pack(pady=10)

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
            if not messagebox.askyesno(
                    "Ativar foco",
                    f"Fechar estes aplicativos?\n\n{names}{extra}\n\n"
                    "Quem tiver trabalho nao salvo vai pedir para salvar antes."):
                return
        self.toggle_btn.configure(state="disabled")
        threading.Thread(target=self._activate_worker, args=(allowed,), daemon=True).start()

    def _activate_worker(self, allowed):
        before = ram_status()
        processes = list_processes()
        windows = visible_windows()
        groups = group_apps(processes, windows)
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

        # 2) O que sobrou fora da lista, encerra.
        remaining = {p["pid"]: p for p in list_processes()}
        for group in groups:
            if group["lower"] in allowed:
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
        threading.Thread(target=self._guard_worker, daemon=True).start()
        self.refresh()

    def _guard_worker(self):
        # Guarda: fecha quem voltar fora do perfil, respeitando o
        # limitador de RAM e o numero de tentativas das Configuracoes.
        # Desconhecido, servico e driver nunca entram: so lista fechada.
        attempts = {}
        while getattr(self, "guard_on", False):
            time.sleep(15)
            if not getattr(self, "guard_on", False):
                break
            try:
                config = getattr(self, "config", None) or {}
                limit_mb = config.get("limitador_ram_mb", 0)
                max_attempts = config.get("limite_fechamentos", 0)
                memory = {}
                procs = {}
                for proc in list_processes():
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
            except Exception:
                pass

    def restore(self):
        self.guard_on = False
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
