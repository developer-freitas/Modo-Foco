#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Teste do limitador de CPU do Modo Foco.

Duplo clique para abrir. Antes de clicar em "Iniciar teste":
  1. Abra o Modo Foco.
  2. Na aba "Limitador de CPU", ligue o limitador.
  3. Ative o foco (perfil qualquer que NAO inclua node.exe).
  4. Volte aqui e clique em "Iniciar teste".

O teste cria DEZ processos descartaveis (node.exe, que ja esta
instalado nesta maquina), cada um com 2 workers comendo CPU, para
saber o limite do limitador com muitos processos abusando ao mesmo
tempo. Por que 2 workers por instancia e nao 4? Dez instancias x 4
workers = 40 threads disputando 16: satura a maquina a ponto de a
medicao virar ruido. Com 2 por instancia sao 20 threads: livre, a
soma cola perto de 100% do total; com teto de 6,2% por instancia, a
soma limitada esperada e 62%. Um worker por instancia usaria livre
perto de 6,25% cada, igual ao teto, e o teste nao provaria nada.
Cada node.exe desconhecido fora do perfil e uma familia propria no
Modo Foco, com teto proprio: dez instancias, dez tetos. O veredito
tem faixa dos dois lados: PASSOU so se o depois somado ficar entre
70% e 115% do teto somado esperado. Muito abaixo nao e vitoria, e
estrangulamento ou conta errada (familias juntadas num teto so,
teto configurado diferente do assumido), e o txt diz isso.

Durante os 30 segundos, grava em teste-limitador.txt uma linha de log
a cada 0,5 segundo com o uso SOMADO das dez instancias, quantas
estao perto do teto (aproximacao pela amostra) e quantas continuam
vivas. O resumo (antes somado, depois somado, teto por instancia,
teto somado esperado = 10 x teto, veredito) vai no fim do mesmo txt,
que abre sozinho no editor padrao quando o teste termina. Se alguma
instancia morrer no meio, o log registra, a soma passa a ser das
restantes e o veredito sai INCOMPLETO: soma menor por morte nao e
prova de limite.

Por que node.exe e nao um queimador em Python? Porque python.exe /
pythonw.exe sao protegidos no Modo Foco (nunca sao limitados) e as
threads do Python disputam o GIL (1 nucleo so). Os workers do Node
rodam em paralelo de verdade e node.exe nao e protegido nem fica na
pasta do Windows, entao o limitador pode pegar ele.

Sem o foco ativo / limitador desligado, o "depois" continua alto:
isso e o teste mostrando que ninguem limitou, nao um defeito dele.
"""

import ctypes
import ctypes.wintypes as wt
import json
import os
import queue
import shutil
import subprocess
import threading
import time
import tkinter as tk
from tkinter import ttk

BASE = os.path.dirname(os.path.abspath(__file__))
INSTANCIAS = 10
# Faixa de aprovacao do veredito, sobre o teto somado esperado.
# Teto do lado de cima: a media observada oscila em volta do teto
# (compensacao declarada do Modo Foco segura a media nele), entao
# 115% da folga para oscilacao sem deixar passar limite frouxo.
# Piso de 70%: abaixo disso nao e "limitou bem", e estrangulou ou
# a conta esta errada. Log real de 2026-12-28: depois somado de
# 6,72% contra 62% esperados saiu como PASSOU, e era defeito.
VEREDITO_FAIXA_MIN = 0.70
VEREDITO_FAIXA_MAX = 1.15
WORKERS_POR_INSTANCIA = 2  # 10 x 2 = 20 threads em 16: satura sem virar ruido
DURACAO = 30.0  # segundos de queima/medição no total
INTERVALO_LOG = 0.5  # uma linha de log a cada meio segundo
kernel32 = ctypes.WinDLL("kernel32", use_last_error=True) \
    if os.name == "nt" else None

CODIGO_QUEIMADOR = (
    "const {Worker} = require('worker_threads');"
    f"for (let i = 0; i < {WORKERS_POR_INSTANCIA}; i++) "
    "new Worker('while (true) {}', {eval: true});"
    "setTimeout(() => process.exit(0), 60000);"
)


def nucleos_fisicos():
    """Nucleos fisicos via GetLogicalProcessorInformationEx; None se
    nao der para detectar (ai a conta usa as threads logicas)."""
    if kernel32 is None:
        return None
    try:
        length = wt.DWORD(0)
        kernel32.GetLogicalProcessorInformationEx(
            0, None, ctypes.byref(length))
        if not length.value:
            return None
        buffer = ctypes.create_string_buffer(length.value)
        if not kernel32.GetLogicalProcessorInformationEx(
                0, buffer, ctypes.byref(length)):
            return None
        dados = buffer.raw[:length.value]
        count = 0
        offset = 0
        while offset + 8 <= len(dados):
            relationship = int.from_bytes(dados[offset:offset + 4],
                                          "little")
            size = int.from_bytes(dados[offset + 4:offset + 8],
                                  "little")
            if size <= 0:
                break
            if relationship == 0:  # RelationProcessorCore
                count += 1
            offset += size
        logicos = os.cpu_count() or 0
        if 1 <= count <= max(logicos, count):
            return count
    except Exception:
        pass
    return None


def cpu_segundos(pid):
    """Tempo de CPU acumulado do processo, em segundos. None se
    nao der para ler."""
    if kernel32 is None:
        return None
    handle = kernel32.OpenProcess(0x1000, False, pid)  # QUERY_LIMITED
    if not handle:
        return None
    try:
        creation, exit_, kernel, user = (wt.FILETIME()
                                         for _ in range(4))
        if not kernel32.GetProcessTimes(
                handle, ctypes.byref(creation), ctypes.byref(exit_),
                ctypes.byref(kernel), ctypes.byref(user)):
            return None
        total = (((kernel.dwHighDateTime << 32) | kernel.dwLowDateTime)
                 + ((user.dwHighDateTime << 32) | user.dwLowDateTime))
        return total / 10_000_000
    finally:
        kernel32.CloseHandle(handle)


def media_ponderada(amostras, inicio, fim):
    """Media de uso (% do total) das amostras que terminam em
    (inicio, fim], ponderada pela duracao real de cada intervalo.
    Amostra = (t_fim, cpu_percent, delta_cpu_seg, dt_seg)."""
    delta = sum(a[2] for a in amostras if inicio < a[0] <= fim)
    dt = sum(a[3] for a in amostras if inicio < a[0] <= fim)
    if dt <= 0:
        return None
    return delta / dt / (os.cpu_count() or 1) * 100


def achar_node():
    caminho = shutil.which("node")
    if caminho:
        return caminho
    for candidato in (r"C:\Program Files\nodejs\node.exe",
                      r"C:\Program Files (x86)\nodejs\node.exe"):
        if os.path.isfile(candidato):
            return candidato
    return None


def teto_somado_esperado(teto_percent, instancias=INSTANCIAS):
    """Soma esperada com todas as instancias limitadas: instancias x
    teto, sem passar de 100% do total da maquina."""
    return min(100.0, float(teto_percent) * int(instancias))


def uso_somado(usos):
    """Uso somado das instancias, em % do total da maquina."""
    return sum(float(u) for u in usos)


def instancias_no_teto(usos, teto_percent, tolerancia=2.0):
    """Quantas instancias estao perto do teto nesta amostra.
    Aproximacao honesta: amostra curta oscila em volta do teto, entao
    conta quem esta ate teto + tolerancia."""
    return sum(1 for u in usos if u <= float(teto_percent) + tolerancia)


def faixa_veredito(teto_percent, instancias=INSTANCIAS):
    """(minimo, maximo) do depois somado para PASSOU, em % do total:
    entre 70% e 115% do teto somado esperado."""
    esperado = teto_somado_esperado(teto_percent, instancias)
    return (esperado * VEREDITO_FAIXA_MIN,
            esperado * VEREDITO_FAIXA_MAX)


def veredito_teste(antes, depois, teto_percent,
                   instancias=INSTANCIAS, gatilho_seg=None,
                   livre_esperado_percent=100.0):
    """Veredito com faixa dos DOIS lados sobre o teto somado.

    PASSOU so se o depois somado ficar perto do esperado (70% a
    115%): acima e limite frouxo ou ausente; muito abaixo e
    estrangulamento ou conta errada, nunca vitoria. Antes e o pico
    somado dos primeiros 2 segundos; com gatilho zero o limitador
    entra tao rapido que o pico pode nao capturar o livre, entao
    antes baixo nao invalida um depois dentro da faixa. O que
    invalida e teto alto demais: se a faixa de aprovacao encosta no
    uso livre esperado, o teste nao prova nada."""
    esperado = teto_somado_esperado(teto_percent, instancias)
    minimo, maximo = faixa_veredito(teto_percent, instancias)
    if maximo >= float(livre_esperado_percent):
        return ("INCONCLUSIVO: o teto somado esperado "
                f"({esperado:.1f}%) encosta no uso livre esperado "
                f"({float(livre_esperado_percent):.0f}%); baixe o "
                "teto ou o teste nao prova nada.")
    if antes <= maximo and gatilho_seg != 0:
        return ("INCONCLUSIVO: o antes somado ja estava perto do "
                "teto somado esperado; baixe o teto ou o teste nao "
                "prova nada.")
    if minimo <= depois <= maximo:
        return ("PASSOU: o limitador esta segurando as "
                f"{int(instancias)} instancias no teto somado "
                f"(depois {depois:.1f}% dentro da faixa de "
                f"{minimo:.1f}% a {maximo:.1f}%).")
    if depois < minimo:
        return ("NAO PASSOU (abaixo demais): o depois somado "
                f"({depois:.1f}%) ficou muito abaixo do teto somado "
                f"esperado ({esperado:.1f}%, faixa de {minimo:.1f}% "
                f"a {maximo:.1f}%). Isso e estrangulamento ou conta "
                "errada (instancias juntadas num teto so, ou teto "
                "configurado diferente do assumido pelo teste), nao "
                "limite no teto. Confira o teto na aba Limitador de "
                "CPU e a lista de limitados.")
    if depois < antes - 3.0:
        return ("PARCIAL: a soma caiu, mas ainda acima do teto "
                "somado esperado. Olhe a lista na aba Limitador "
                "de CPU do Modo Foco.")
    return ("NAO LIMITOU: confira se o foco esta ativo, se o "
            "limitador esta ligado e se node.exe esta fora do "
            "perfil. O motivo aparece na lista da aba Limitador "
            "de CPU.")

PRESETS_NUCLEOS = {"Meio n\u00facleo": 0.5, "Um n\u00facleo": 1.0,
                   "Dois n\u00facleos": 2.0}


def ler_config():
    """(ligado, teto em % por instancia, gatilho em segundos, fonte)
    das configuracoes do Modo Foco.

    A opcao salva manda: preset vira porcentagem na base dos
    nucleos fisicos, personalizado e a porcentagem digitada. Sem
    opcao, vale a porcentagem gravada; config antiga em nucleos
    converte. Fonte diz de onde o teto veio, para o txt nunca
    assumir um teto em silencio: se o configuracoes.json nao der
    para ler, o teto assumido e declarado como assumido.

    As configuracoes moram na pasta de dados do usuario
    (%APPDATA%\\ModoFoco); a copia na pasta do aplicativo e so
    reserva antiga da migracao, nunca a fonte principal, senao o
    teste le teto velho e a conta sai errada."""
    base = nucleos_fisicos() or (os.cpu_count() or 1)
    candidatos = []
    appdata = str(os.environ.get("APPDATA") or "").strip()
    if appdata:
        candidatos.append(os.path.join(
            appdata, "ModoFoco", "configuracoes.json"))
    candidatos.append(os.path.join(BASE, "configuracoes.json"))
    caminho = next((c for c in candidatos if os.path.isfile(c)),
                   candidatos[-1])
    try:
        with open(caminho, encoding="utf-8") as fh:
            config = json.load(fh)
        opcao = config.get("limitador_cpu_opcao")
        if opcao in PRESETS_NUCLEOS:
            percent = PRESETS_NUCLEOS[opcao] / base * 100
        elif opcao == "Personalizado":
            percent = config.get(
                "limitador_cpu_personalizado_percent")
            if percent is None:
                nucleos = float(config.get(
                    "limitador_cpu_personalizado") or 1)
                percent = nucleos / base * 100
        elif config.get("limitador_cpu_percent") is not None:
            percent = config.get("limitador_cpu_percent")
        else:
            nucleos = float(config.get("limitador_cpu_nucleos") or 1)
            percent = nucleos / base * 100
        percent = max(0.1, min(100.0, float(percent)))
        bruto = config.get("limitador_cpu_gatilho_seg", 3)
        try:
            gatilho = float(bruto)
        except (TypeError, ValueError):
            gatilho = 3.0
        gatilho = max(0.0, min(30.0, gatilho))
        return (bool(config.get("limitador_cpu_ligado")), percent,
                gatilho, "configuracoes.json")
    except Exception:
        return (None, 100.0 / base, 3.0,
                "assumido (configuracoes.json nao lido)")

class TesteLimitador(tk.Tk):
    def __init__(self):
        super().__init__()
        self.title("Teste do limitador de CPU")
        self.geometry("560x520")
        self.minsize(520, 460)
        self.fila = queue.Queue()
        self.procs = []
        self.rodando = False
        self.protocol("WM_DELETE_WINDOW", self.fechar)

        ligado, teto_percent, gatilho, fonte = ler_config()
        self.fonte_teto = fonte
        self.limitador_ligado = ligado
        self.gatilho = gatilho
        fisicos = nucleos_fisicos()
        self.base = fisicos or (os.cpu_count() or 1)
        self.teto_percent = teto_percent
        self.teto_somado = teto_somado_esperado(teto_percent)
        livre_esperado = min(
            100.0, INSTANCIAS * WORKERS_POR_INSTANCIA
            / (os.cpu_count() or 1) * 100)

        texto = (
            "Antes de iniciar:\n"
            "1. Abra o Modo Foco.\n"
            "2. Aba \"Limitador de CPU\": ligue o limitador.\n"
            "3. Ative o foco (perfil que NAO inclua node.exe).\n"
            "4. Volte aqui e clique em \"Iniciar teste\".\n\n"
            f"O teste cria {INSTANCIAS} node.exe descartaveis, cada "
            f"um com {WORKERS_POR_INSTANCIA} workers comendo CPU "
            f"({INSTANCIAS * WORKERS_POR_INSTANCIA} threads no "
            "total: satura de proposito, para saber o limite do "
            "limitador com muitos processos abusando ao mesmo "
            "tempo).\n"
            f"Livre, a soma cola perto de {livre_esperado:.0f}% do "
            "total da maquina.\n"
            f"Teto configurado: {self.teto_percent:.1f}% por "
            f"instancia (fonte: {fonte}); soma esperada limitada: "
            f"{self.teto_somado:.1f}% "
            f"({INSTANCIAS} x teto), gatilho de {gatilho:g}s.\n"
            "O teto e relido das configuracoes ao iniciar o "
            "teste.\n"
            "O teste dura 30 segundos: acompanhe na aba do limitador\n"
            "e no Gerenciador de Tarefas. O uso somado e gravado\n"
            "a cada 0,5s em teste-limitador.txt nesta pasta.\n"
            "Passou = o \"depois\" somado fica entre 70% e 115% "
            f"de {self.teto_somado:.1f}%. Muito abaixo reprova: "
            "e estrangulamento, nao vitoria.\n"
            "Se o foco nao estiver ativo ou o limitador estiver "
            "desligado, o \"depois\" continua alto.\n"
        )
        if ligado is False:
            texto += ("\nAtencao: nas configuracoes salvas o "
                      "limitador esta DESLIGADO. Ligue na aba dele "
                      "antes do teste.\n")
        ttk.Label(self, text=texto, wraplength=520,
                  justify="left").pack(anchor="w", padx=14, pady=12)

        self.botao = ttk.Button(self, text="Iniciar teste",
                                command=self.iniciar)
        self.botao.pack(pady=4)

        self.progresso = ttk.Progressbar(self, maximum=DURACAO, value=0)
        self.progresso.pack(fill="x", padx=14, pady=(8, 2))
        self.contagem = ttk.Label(self, text="")
        self.contagem.pack(pady=(0, 4))
        self.inicio_teste = None
        self.saida = tk.Text(self, height=14, wrap="word",
                             state="disabled")
        self.saida.pack(fill="both", expand=True, padx=14, pady=12)
        self.after(100, self.drenar_fila)

    def log(self, mensagem):
        self.fila.put(mensagem)

    def drenar_fila(self):
        try:
            while True:
                mensagem = self.fila.get_nowait()
                self.saida.configure(state="normal")
                self.saida.insert("end", mensagem + "\n")
                self.saida.see("end")
                self.saida.configure(state="disabled")
        except queue.Empty:
            pass
        if self.rodando and self.inicio_teste is not None:
            decorrido = min(DURACAO, time.time() - self.inicio_teste)
            self.progresso.configure(value=decorrido)
            self.contagem.configure(
                text=f"Testando: faltam {max(0, DURACAO - decorrido):.0f}s "
                     f"de {DURACAO:.0f}s")
        self.after(100, self.drenar_fila)

    def iniciar(self):
        if self.rodando:
            return
        self.rodando = True
        self.botao.configure(state="disabled", text="Testando...")
        threading.Thread(target=self.executar, daemon=True).start()

    def matar_queimadores(self):
        # Mata TODAS as instancias, mesmo se alguma ja morreu ou se
        # a criacao falhou no meio: nenhum orfao comendo CPU.
        procs, self.procs = self.procs, []
        for proc in procs:
            if proc.poll() is not None:
                continue
            try:
                proc.terminate()
            except Exception:
                pass
        for proc in procs:
            try:
                proc.wait(timeout=5)
            except Exception:
                try:
                    proc.kill()
                    proc.wait(timeout=5)
                except Exception:
                    pass

    def executar(self):
        fh = None
        try:
            node = achar_node()
            if not node:
                self.log("ERRO: node.exe nao encontrado nesta "
                         "maquina. Sem ele nao ha queimador.")
                return
            # Reler o teto na hora de testar: abrir o teste, mudar
            # o teto no Modo Foco e clicar em iniciar nao pode
            # julgar com o teto velho (foi assim que um log saiu
            # com esperado 62,5% e teto real de 2%).
            ligado, teto_percent, gatilho, fonte = ler_config()
            if teto_percent != self.teto_percent \
                    or gatilho != self.gatilho:
                self.log(
                    f"Teto relido das configuracoes: "
                    f"{teto_percent:.1f}% por instancia, gatilho "
                    f"de {gatilho:g}s (fonte: {fonte}).")
            self.limitador_ligado = ligado
            self.teto_percent = teto_percent
            self.gatilho = gatilho
            self.fonte_teto = fonte
            self.teto_somado = teto_somado_esperado(teto_percent)
            if ligado is False:
                self.log("Atencao: nas configuracoes salvas o "
                         "limitador esta DESLIGADO.")
            self.log(f"Queimadores: {INSTANCIAS} x {node} com "
                     f"{WORKERS_POR_INSTANCIA} workers cada.")
            self.procs = []
            for _ in range(INSTANCIAS):
                self.procs.append(subprocess.Popen(
                    [node, "-e", CODIGO_QUEIMADOR],
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                    creationflags=getattr(subprocess,
                                          "CREATE_NO_WINDOW", 0)))
            pids = [p.pid for p in self.procs]
            self.inicio_teste = time.time()
            self.log(f"{INSTANCIAS} queimadores criados "
                     f"(pids {', '.join(str(p) for p in pids)}). "
                     "Teste de 30s, log a cada 0,5s em "
                     "teste-limitador.txt...")
            # Log incremental: abre ja no inicio e da flush a cada
            # linha, para o log existir mesmo se a janela fechar
            # no meio do teste.
            try:
                fh = open(os.path.join(BASE, "teste-limitador.txt"),
                          "w", encoding="utf-8")
                fh.write("# teste do limitador de CPU - "
                         f"{INSTANCIAS} instancias, log a cada 0,5s\n")
                fh.write(f"instancias={INSTANCIAS}\n")
                fh.write("workers_por_instancia="
                         f"{WORKERS_POR_INSTANCIA}\n")
                fh.write("pids=" + ",".join(str(p) for p in pids)
                         + "\n")
                fh.write("teto_por_instancia_percent="
                         f"{self.teto_percent:.2f}\n")
                fh.write("teto_somado_esperado_percent="
                         f"{self.teto_somado:.2f}\n")
                fh.write(f"teto_fonte={self.fonte_teto}\n")
                fh.write(f"gatilho_seg={self.gatilho:g}\n")
                fh.write("limitador_ligado="
                         f"{self.limitador_ligado}\n")
                faixa_min, faixa_max = faixa_veredito(
                    self.teto_percent)
                fh.write("faixa_aprovacao_percent="
                         f"{faixa_min:.2f}-{faixa_max:.2f}\n")
                fh.write("t_s cpu_total_percent "
                         "instancias_no_teto_aprox vivas\n")
                fh.flush()
            except OSError:
                fh = None
                self.log("Aviso: nao deu para abrir "
                         "teste-limitador.txt para o log.")
            # Amostragem a cada 0,5s, por instancia: uso = delta do
            # tempo de CPU no intervalo / tempo decorrido / total de
            # threads da maquina. A linha do log e a SOMA das dez.
            amostras = []
            cpu_anterior = {pid: cpu_segundos(pid) for pid in pids}
            instante_anterior = time.time()
            if any(v is None for v in cpu_anterior.values()):
                self.log("ERRO: nao deu para medir o uso dos "
                         "queimadores.")
                return
            antes = None
            mortas = set()
            passo = 1
            while passo * INTERVALO_LOG <= DURACAO + 1e-9:
                alvo = self.inicio_teste + passo * INTERVALO_LOG
                espera = alvo - time.time()
                if espera > 0:
                    time.sleep(espera)
                agora = time.time()
                dt = agora - instante_anterior
                t = agora - self.inicio_teste
                usos = []
                delta_total = 0.0
                for proc in self.procs:
                    pid = proc.pid
                    if pid in mortas:
                        continue
                    cpu_agora = cpu_segundos(pid)
                    if cpu_agora is None or proc.poll() is not None:
                        # Morreu no meio: registra e segue medindo
                        # as restantes; o veredito sai INCOMPLETO,
                        # porque soma menor por morte nao prova
                        # limite nenhum.
                        mortas.add(pid)
                        if fh is not None:
                            fh.write(f"# instancia pid={pid} "
                                     f"encerrou em t={t:.1f}s\n")
                            fh.flush()
                        continue
                    delta = cpu_agora - cpu_anterior[pid]
                    cpu_anterior[pid] = cpu_agora
                    delta_total += delta
                    usos.append(delta / dt / (os.cpu_count() or 1)
                                * 100 if dt > 0 else 0.0)
                vivas = INSTANCIAS - len(mortas)
                uso_total = uso_somado(usos)
                amostras.append((t, uso_total, delta_total, dt))
                if fh is not None:
                    fh.write(
                        f"{t:.1f} {uso_total:.2f} "
                        f"{instancias_no_teto(usos, self.teto_percent)}"
                        f" {vivas}\n")
                    fh.flush()
                instante_anterior = agora
                if antes is None and t >= 2.0:
                    # Antes somado: PICO dos primeiros 2s. Com
                    # gatilho zero o limitador entra na primeira
                    # amostra, entao media de 0,5s a 2,0s ja vem
                    # limitada e nao mostra o livre; o pico mostra
                    # o mais alto que a soma chegou antes de cair.
                    antes = max(a[1] for a in amostras
                                if a[0] <= 2.0)
                    self.log(
                        f"Antes somado (pico inicial): {antes:.1f}% "
                        "do total. Queimando ate 30s; acompanhe os "
                        "node.exe na aba Limitador de CPU e no "
                        "Gerenciador de Tarefas.")
                passo += 1
            if antes is None:
                antes = max((a[1] for a in amostras if a[0] <= 2.0),
                            default=0.0)
            # Depois somado: media dos ultimos 3s (27s a 30s).
            depois = media_ponderada(amostras, DURACAO - 3.0,
                                     DURACAO + 1.0)
            if antes is None or depois is None:
                self.log("ERRO: nao deu para medir antes/depois "
                         "(o log ficou no txt).")
                return
            self.log(f"Depois somado: {depois:.1f}% do total "
                     f"(teto somado esperado: "
                     f"{self.teto_somado:.1f}%).")
            if mortas:
                veredito = (
                    f"INCOMPLETO: {len(mortas)} de {INSTANCIAS} "
                    "instancias encerraram durante o teste "
                    "(fechadas pelo guarda? confira o perfil). "
                    "Soma menor por morte nao prova limite.")
            else:
                veredito = veredito_teste(
                    antes, depois, self.teto_percent,
                    gatilho_seg=self.gatilho)
            self.log(veredito)
            if fh is not None:
                fh.write("# resumo\n")
                fh.write(f"instancias={INSTANCIAS}\n")
                fh.write("workers_por_instancia="
                         f"{WORKERS_POR_INSTANCIA}\n")
                fh.write("pids=" + ",".join(str(p) for p in pids)
                         + "\n")
                fh.write(f"antes={antes:.2f}\n")
                fh.write(f"depois={depois:.2f}\n")
                fh.write("teto_por_instancia_percent="
                         f"{self.teto_percent:.2f}\n")
                fh.write("teto_somado_esperado_percent="
                         f"{self.teto_somado:.2f}\n")
                fh.write(f"teto_percent={self.teto_percent:.2f}\n")
                fh.write(f"teto_fonte={self.fonte_teto}\n")
                fh.write(f"gatilho_seg={self.gatilho:g}\n")
                faixa_min, faixa_max = faixa_veredito(
                    self.teto_percent)
                fh.write("faixa_aprovacao_percent="
                         f"{faixa_min:.2f}-{faixa_max:.2f}\n")
                fh.write(f"veredito={veredito}\n")
                fh.flush()
                self.log("Log e resultado salvos em "
                         "teste-limitador.txt nesta pasta. "
                         "Abrindo o txt...")
                # Fecha antes de abrir, para o editor ler o
                # arquivo completo. So abre no fim normal do
                # teste; fechar a janela no meio nao forca
                # abertura nenhuma.
                caminho_txt = os.path.join(
                    BASE, "teste-limitador.txt")
                fh.close()
                fh = None
                try:
                    os.startfile(caminho_txt)
                except Exception:
                    self.log("Nao deu para abrir o txt sozinho; "
                             "ele esta nesta pasta.")
        except Exception as exc:
            self.log(f"ERRO inesperado: {type(exc).__name__}: {exc}")
        finally:
            self.matar_queimadores()
            if fh is not None:
                try:
                    fh.close()
                except Exception:
                    pass
            self.log("Queimadores encerrados. Nada ficou rodando.")
            self.rodando = False
            self.inicio_teste = None
            try:
                self.after(0, self._terminar_ui)
            except Exception:
                pass

    def _terminar_ui(self):
        try:
            self.botao.configure(state="normal", text="Iniciar teste")
            self.progresso.configure(value=DURACAO)
            self.contagem.configure(text="Teste concluido (30s).")
        except Exception:
            pass

    def fechar(self):
        self.matar_queimadores()
        self.destroy()


if __name__ == "__main__":
    TesteLimitador().mainloop()
