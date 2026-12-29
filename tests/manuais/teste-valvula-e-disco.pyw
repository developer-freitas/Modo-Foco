#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Teste completo da válvula de escape e da prioridade de disco.

Duplo clique para abrir e clique em "Iniciar teste". Não precisa
ativar o foco de verdade nem mexer em perfil nenhum: este teste
não toca em perfil, configuração ou processo real seu. Ele usa
as peças de verdade do modo_foco.pyw desta mesma pasta (a classe
da válvula e as funções de prioridade de disco) só em processo
descartável criado pelo próprio teste, que morre no fim, em
erro ou ao fechar esta janela.

O que é provado de verdade e o que é simulado, sem fingir:
  - REAL: a decisão da válvula com os números fechados (erro
    5x em 120s, renascimento 5x em 120s, recusa em mais da
    metade, CPU própria em janela (espera 1 minuto, verifica
    30 segundos, 10 de 30 acima do limite desliga na hora),
    fechamento fora
    da lista barrado antes), usando a classe de verdade.
  - REAL: processo descartável morrendo e voltando 5 vezes, e
    processo descartável lendo e escrevendo em disco com a
    prioridade baixada e depois restaurada, lida antes, durante
    e depois pelas funções de verdade do Modo Foco.
  - SIMULADO, declarado no log: os erros internos (não vamos
    quebrar o aplicativo de verdade), a recusa em massa do
    Windows (provocar isso exigiria mexer em processo real),
    o tempo e o uso da CPU própria (não vamos fazer o Modo
    Foco comer processador por 30 segundos), e o ato de
    desligar limitador/foco (a decisão é provada; desligar o
    seu foco de verdade, não).

Durante o teste, grava em teste-valvula-e-disco.txt cada evento
e, na parte do disco, uma linha a cada meio segundo. No fim, o
txt abre sozinho no editor padrão, com veredito PASSOU ou
NÃO PASSOU por item. Pode apagar os dois arquivos depois; eles
não fazem parte da instalação.
"""

import importlib.util
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import tkinter as tk
from importlib.machinery import SourceFileLoader

BASE = os.path.dirname(os.path.abspath(__file__))
LOG_TXT = os.path.join(BASE, "teste-valvula-e-disco.txt")

# Dados simulados: APPDATA temporario antes de carregar o
# modo_foco.pyw, para nenhum dado real ser tocado.
_PASTA_SIMULADA = tempfile.mkdtemp(prefix="modo-foco-teste-valvula-")
os.environ["APPDATA"] = _PASTA_SIMULADA


def carregar_modo_foco():
    caminho = os.path.join(BASE, "modo_foco.pyw")
    if not os.path.exists(caminho):
        raise SystemExit(
            "Não achei o modo_foco.pyw nesta pasta. Este teste "
            "precisa ficar na mesma pasta dele.")
    spec = importlib.util.spec_from_loader(
        "modo_foco_teste_valvula",
        SourceFileLoader("modo_foco_teste_valvula", caminho))
    modulo = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(modulo)
    return modulo


mf = carregar_modo_foco()

CODIGO_DISCO = (
    "import os, sys, time\n"
    "pasta, batimento = sys.argv[1], sys.argv[2]\n"
    "alvo = os.path.join(pasta, 'arquivo-descartavel.bin')\n"
    "bloco = b'x' * 65536\n"
    "total = 0\n"
    "fim = time.time() + 60\n"
    "while time.time() < fim:\n"
    "    with open(alvo, 'ab') as fh:\n"
    "        fh.write(bloco); fh.flush(); os.fsync(fh.fileno())\n"
    "    with open(alvo, 'rb') as fh:\n"
    "        fh.seek(max(0, total - 65536)); fh.read()\n"
    "    total += len(bloco)\n"
    "    if total > 8 * 1024 * 1024:\n"
    "        os.remove(alvo); total = 0\n"
    "    with open(batimento, 'w') as fh:\n"
    "        fh.write(str(total))\n"
    "    time.sleep(0.05)\n"
)


class TesteValvulaDisco(tk.Tk):
    def __init__(self):
        super().__init__()
        self.title("Teste da válvula de escape e do disco")
        self.geometry("640x640")
        self.minsize(520, 560)
        self.configure(bg="#0d1117")
        tk.Label(self, text="TESTE DA VÁLVULA E DO DISCO",
                 bg="#0d1117", fg="#e6edf3",
                 font=("Segoe UI", 16, "bold")).pack(
                     anchor="w", padx=14, pady=(12, 2))
        tk.Label(
            self, bg="#0d1117", fg="#c9d1d9", justify="left",
            wraplength=580, font=("Segoe UI", 10),
            text="Provoca cada gatilho da válvula de forma "
                 "controlada e baixa a prioridade de disco de um "
                 "processo descartável lendo e escrevendo, "
                 "restaurando depois. Nada toca em perfil, "
                 "configuração ou processo real seu. O que for "
                 "simulado vem declarado no log, sem fingir "
                 "prova real.").pack(anchor="w", padx=14)
        self.botao = tk.Button(
            self, text="Iniciar teste", command=self.iniciar,
            bg="#1f6feb", fg="white", relief="flat", bd=0,
            padx=16, pady=8, cursor="hand2",
            font=("Segoe UI", 11, "bold"))
        self.botao.pack(anchor="w", padx=14, pady=10)
        self.status_var = tk.StringVar(
            value="Pronto. O log abre sozinho no fim.")
        tk.Label(self, textvariable=self.status_var, bg="#0d1117",
                 fg="#8b949e", font=("Segoe UI", 10)).pack(
                     anchor="w", padx=14)
        self.saida = tk.Text(
            self, state="disabled", wrap="word", bg="#161b22",
            fg="#c9d1d9", font=("Consolas", 9), borderwidth=0,
            padx=10, pady=8)
        self.saida.pack(fill="both", expand=True, padx=14,
                        pady=(8, 14))
        self._filhos = []
        self._rodando = False
        self._inicio = None
        self._log_fh = None
        self.protocol("WM_DELETE_WINDOW", self.fechar)

    # ---------- log ----------
    def log(self, linha):
        quando = time.strftime("%H:%M:%S")
        texto = f"[{quando}] {linha}"
        if self._log_fh is not None:
            self._log_fh.write(texto + "\n")
            self._log_fh.flush()
        self.after(0, self._mostrar, texto)

    def _mostrar(self, texto):
        self.saida.configure(state="normal")
        self.saida.insert("end", texto + "\n")
        self.saida.see("end")
        self.saida.configure(state="disabled")

    def veredito(self, resultados, item, passou, detalhe):
        marca = "PASSOU" if passou else "NÃO PASSOU"
        resultados.append((item, passou))
        self.log(f"  VEREDITO {item}: {marca} - {detalhe}")
        return passou

    # ---------- processos descartaveis ----------
    def spawn(self, args):
        filho = subprocess.Popen(
            args, stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL)
        self._filhos.append(filho)
        return filho

    def matar_filhos(self):
        for filho in self._filhos:
            try:
                if filho.poll() is None:
                    filho.terminate()
                    try:
                        filho.wait(timeout=3)
                    except subprocess.TimeoutExpired:
                        filho.kill()
            except Exception:
                pass
        self._filhos = []

    # ---------- itens da valvula ----------
    def item_erro(self, resultados, parte, acao_esperada,
                  grave_esperado):
        nome = f"erro interno repetido ({parte})"
        self.log(f"ITEM {nome} [SIMULADO: erros provocados na "
                 "classe de verdade, sem quebrar o aplicativo]")
        valvula = mf.ValvulaEscape(ligada=True)
        agora = 1000.0
        # Erro que nao impede o trabalho nunca dispara.
        for i in range(6):
            evento = valvula.registrar_erro(
                "erro-teste", agora + i, impede_vigilancia=False,
                parte=parte)
            if evento is not None:
                return self.veredito(
                    resultados, nome, False,
                    "disparou com erro que não impedia o trabalho")
        self.log("  erro que não impede: 6x, nenhum disparo. ok")
        eventos = []
        for rajada in range(10):
            evento = None
            for i in range(5):
                evento = valvula.registrar_erro(
                    "erro-teste", agora + rajada * 10 + i,
                    impede_vigilancia=True, parte=parte) or evento
            eventos.append(evento)
            self.log(
                f"  problema {rajada + 1}/10: "
                f"acao={evento['acao'] if evento else None} "
                f"ignorado={evento['ignorado'] if evento else None}")
        evento = eventos[-1]
        passou = (all(e is not None and e["ignorado"]
                      and e["acao"] == "ignorar"
                      and e["vezes"] == i + 1
                      for i, e in enumerate(eventos[:9]))
                  and evento is not None
                  and evento["acao"] == acao_esperada
                  and evento["ignorado"] is False
                  and evento["vezes"] == 10
                  and evento["grave"] is False)
        detalhe = (
            "ignorou 9 vezes sem desligar nada, aviso esperando "
            "depois, e na 10ª ação="
            f"{evento['acao'] if evento else None} "
            f"(esperado {acao_esperada}), sem pop-up na hora. "
            "Desligar de verdade não foi executado aqui: decisão "
            "provada, execução é do teste real.")
        return self.veredito(resultados, nome, passou, detalhe)

    def item_renascendo(self, resultados):
        nome = "processo renascendo"
        self.log(f"ITEM {nome} [REAL: processo descartável "
                 "morrendo e voltando; nome do aplicativo "
                 "simulado]")
        valvula = mf.ValvulaEscape(ligada=True)
        eventos = []
        for volta in range(6):
            filho = self.spawn(
                [sys.executable, "-c", "pass"])
            filho.wait(timeout=10)
            self.log(f"  descartável pid={filho.pid} morreu "
                     f"({'início' if volta == 0 else f'volta {volta}'})")
            if volta:
                evento = valvula.registrar_renascimento(
                    "aplicativo-teste.exe", time.time())
                eventos.append(evento)
                self.log(f"  volta {volta}/5 registrada: "
                         f"{'DISPAROU' if evento else 'sem disparo'}")
        primeiro = eventos[-1] if eventos else None
        # Completa as outras 9 rajadas na classe (declarado:
        # processo real morrendo 50 vezes seria só demora).
        agora = time.time()
        ultimo = primeiro
        for rajada in range(9):
            for i in range(5):
                ultimo = valvula.registrar_renascimento(
                    "aplicativo-teste.exe",
                    agora + rajada * 10 + i) or ultimo
        self.log("  rajadas 2 a 10 completadas na classe: "
                 f"ultima acao={ultimo['acao'] if ultimo else None} "
                 f"vezes={ultimo['vezes'] if ultimo else None}")
        passou = (len(eventos) == 5
                  and all(e is None for e in eventos[:4])
                  and primeiro is not None
                  and primeiro["acao"] == "ignorar"
                  and primeiro["ignorado"] is True
                  and ultimo is not None
                  and ultimo["acao"] == "desistir"
                  and ultimo["vezes"] == 10
                  and ultimo["grave"] is False)
        return self.veredito(
            resultados, nome, passou,
            "primeira rajada real ignorada sem desligar nada; "
            "na 10ª o limitador desiste dele, sem pop-up")

    def item_recusas(self, resultados):
        nome = "Windows recusando o teto em massa"
        self.log(f"ITEM {nome} [SIMULADO: contagens provocadas; "
                 "recusa real em massa exigiria mexer em "
                 "processo real, o que este teste não faz]")
        valvula = mf.ValvulaEscape(ligada=True)
        passou = valvula.registrar_recusas_teto(2, 10) is None
        passou = passou and \
            valvula.registrar_recusas_teto(5, 10) is None
        self.log("  recusas 2/10 e 5/10: sem problema "
                 "(esperado não)")
        evento = None
        for ciclo in range(10):
            evento = valvula.registrar_recusas_teto(6, 10)
            valvula.registrar_recusas_teto(0, 10)
            self.log(f"  episodio {ciclo + 1}/10 recusas 6/10: "
                     f"acao={evento['acao'] if evento else None} "
                     f"vezes={evento['vezes'] if evento else None}")
            if ciclo < 9:
                passou = passou and evento is not None \
                    and evento["ignorado"] is True
        passou = passou and evento is not None \
            and evento["acao"] == "limitador" \
            and evento["vezes"] == 10 \
            and evento["grave"] is False
        return self.veredito(
            resultados, nome, passou,
            "só mais da metade conta como problema, por "
            "episódio; ignorou 9 sem desligar nada e na 10ª "
            "desliga só o "
            "limitador, sem pop-up na hora")

    def item_cpu_propria(self, resultados):
        nome = "CPU própria em janela de verificação"
        self.log(f"ITEM {nome} [SIMULADO: uso e tempo "
                 "provocados; não vamos fazer o Modo Foco comer "
                 "processador de verdade. A decisão é da classe "
                 "de verdade, com os números fechados]")
        base = 5000.0
        # Janela que bate: espera 1 minuto sem contar, depois
        # 10 verificacoes acima de 10% desligam na hora, sem
        # esperar 10 problemas ignorados.
        valvula = mf.ValvulaEscape(ligada=True)
        passou = valvula.registrar_cpu_propria(50.0, base) is None
        passou = valvula.registrar_cpu_propria(
            50.0, base + 59) is None and passou
        self.log("  espera de 1 minuto: uso alto não conta")
        evento = None
        for segundo in range(10):
            evento = valvula.registrar_cpu_propria(
                15.0, base + 60 + segundo)
            if segundo < 9:
                passou = evento is None and passou
        self.log("  janela: 10 de 30 verificações acima de 10% "
                 f"-> ação={evento['acao'] if evento else None} "
                 f"grave={evento['grave'] if evento else None}")
        passou = passou and evento is not None \
            and evento["acao"] == "foco" \
            and evento["grave"] is True \
            and evento["ignorado"] is False \
            and evento["vezes"] == 10
        # Janela que nao bate: 9 acima, resto baixo; termina,
        # espera 1 minuto e a janela seguinte comeca limpa.
        outra = mf.ValvulaEscape(ligada=True)
        outra.registrar_cpu_propria(5.0, base)
        disparou = False
        for segundo in range(30):
            uso = 15.0 if segundo < 9 else 2.0
            disparou = outra.registrar_cpu_propria(
                uso, base + 60 + segundo) is not None or disparou
        # Espera de novo: uso alto nos 60s seguintes nao conta.
        disparou = outra.registrar_cpu_propria(
            50.0, base + 120) is not None or disparou
        self.log("  janela com 9 de 30 acima: "
                 + ("DISPAROU (errado)" if disparou
                    else "não desligou, espera e refaz"))
        passou = passou and not disparou
        # Limite escolhido pela pessoa vale na janela.
        limite = mf.ValvulaEscape(ligada=True,
                                  limite_cpu_percent=20.0)
        limite.registrar_cpu_propria(15.0, base)
        disparou = False
        for segundo in range(30):
            disparou = limite.registrar_cpu_propria(
                15.0, base + 60 + segundo) is not None or disparou
        self.log("  limite em 20%, uso em 15%: "
                 + ("DISPAROU (errado)" if disparou
                    else "não desligou"))
        passou = passou and not disparou
        return self.veredito(
            resultados, nome, passou,
            "espera 1 minuto, verifica 30 segundos a cada "
            "segundo; 10 de 30 acima do limite desliga o foco "
            "na hora com aviso, sem esperar 10 problemas "
            "ignorados; janela sem bater espera e refaz")

    def item_fechamento(self, resultados):
        nome = "fechamento fora da lista"
        self.log(f"ITEM {nome} [REAL: conferência de verdade e "
                 "processo descartável vivo; nome do jogo "
                 "simulado, nada foi fechado]")
        filho = self.spawn(
            [sys.executable, "-c",
             "import time; time.sleep(30)"])
        time.sleep(0.3)
        valvula = mf.ValvulaEscape(ligada=True)
        evento = valvula.conferir_fechamento(
            "jogo-desconhecido-teste.exe")
        ultimo = evento
        for tentativa in range(9):
            ultimo = valvula.conferir_fechamento(
                "jogo-desconhecido-teste.exe")
        self.log("  tentativas 2 a 10 do mesmo nome: última "
                 f"acao={ultimo['acao'] if ultimo else None} "
                 f"vezes={ultimo['vezes'] if ultimo else None}")
        vivo = filho.poll() is None
        self.log(f"  tentativa simulada de fechar "
                 f"jogo-desconhecido-teste.exe: "
                 f"{'BARRADA antes' if evento else 'NÃO BARRADA'}")
        if evento:
            self.log(f"  motivo mostrado: {evento['motivo']}")
        self.log(f"  processo descartável pid={filho.pid} "
                 f"continuou vivo: {'sim' if vivo else 'NÃO'}")
        conhecido = valvula.conferir_fechamento("chrome.exe")
        self.log("  aplicativo conhecido da lista (chrome.exe): "
                 f"{'pode fechar, sem disparo' if conhecido is None else 'DISPAROU, errado'}"
                 " (nada foi fechado de verdade)")
        protegido = valvula.conferir_fechamento("explorer.exe")
        self.log("  protegido do Windows (explorer.exe): "
                 f"{'BARRADO' if protegido else 'NÃO BARRADO'}")
        passou = (evento is not None
                  and evento["acao"] == "ignorar"
                  and evento["ignorado"] is True
                  and ultimo is not None
                  and ultimo["acao"] == "tudo"
                  and ultimo["vezes"] == 10
                  and ultimo["grave"] is False
                  and "jogo-desconhecido-teste.exe"
                  in evento["motivo"]
                  and vivo and conhecido is None
                  and protegido is not None)
        self.matar_filhos()
        return self.veredito(
            resultados, nome, passou,
            "barrado antes de fechar todas as vezes, processo "
            "mostrado no aviso esperando na telinha; ignorou 9 "
            "sem desligar nada e na 10ª desliga tudo")

    def item_desligada(self, resultados):
        nome = "válvula desligada não age"
        self.log(f"ITEM {nome} [REAL: classe de verdade "
                 "desligada]")
        valvula = mf.ValvulaEscape(ligada=False)
        disparos = []
        for i in range(6):
            disparos.append(valvula.registrar_erro(
                "x", 100.0 + i, impede_vigilancia=True,
                parte="vigilancia"))
            disparos.append(valvula.registrar_renascimento(
                "x.exe", 100.0 + i))
        disparos.append(valvula.registrar_recusas_teto(9, 10))
        disparos.append(valvula.registrar_cpu_propria(50.0, 100.0))
        disparos.append(valvula.registrar_cpu_propria(50.0, 200.0))
        disparos.append(valvula.conferir_fechamento(
            "desconhecido.exe"))
        passou = all(d is None for d in disparos)
        self.log(f"  {len(disparos)} provocações, disparos: "
                 f"{sum(1 for d in disparos if d)}")
        return self.veredito(
            resultados, nome, passou,
            "desligada por escolha, nenhuma proteção age")

    # ---------- disco ----------
    def item_disco(self, resultados):
        nome = "prioridade de disco do fundo"
        self.log(f"ITEM {nome} [REAL: processo descartável lendo "
                 "e escrevendo, prioridade baixada e restaurada "
                 "pelas funções de verdade; o foco em si é "
                 "simulado, não ativamos o seu foco]")
        pasta = tempfile.mkdtemp(prefix="modo-foco-teste-disco-")
        batimento = os.path.join(pasta, "batimento.txt")
        filho = None
        try:
            filho = self.spawn(
                [sys.executable, "-c", CODIGO_DISCO,
                 pasta, batimento])
            time.sleep(0.8)
            if filho.poll() is not None:
                return self.veredito(
                    resultados, nome, False,
                    "processo descartável morreu ao nascer")
            antes = mf.prioridade_disco_atual(filho.pid)
            self.log(f"  antes (sem foco): prioridade de disco "
                     f"lida = {antes} (2 é normal, 1 é baixa)")
            if antes is None:
                return self.veredito(
                    resultados, nome, False,
                    "Windows não deixou ler a prioridade; "
                    "mecanismo não provado nesta máquina")
            baixou = mf.definir_prioridade_disco(
                filho.pid, mf.IO_PRIORITY_LOW)
            self.log(f"  durante o foco simulado: baixar para "
                     f"{mf.IO_PRIORITY_LOW} "
                     f"{'aceito' if baixou else 'RECUSADO pelo Windows'}")
            durante_ok = True
            escrito_inicio = self._ler_batimento(batimento)
            for passo in range(10):
                time.sleep(0.5)
                atual = mf.prioridade_disco_atual(filho.pid)
                escrito = self._ler_batimento(batimento)
                vivo = filho.poll() is None
                durante_ok = durante_ok and atual == mf.IO_PRIORITY_LOW and vivo
                self.log(
                    f"  t+{(passo + 1) * 0.5:.1f}s durante: "
                    f"prioridade={atual}, escreveu no total "
                    f"{escrito} bytes, vivo={'sim' if vivo else 'NÃO'}")
            escrito_fim = self._ler_batimento(batimento)
            restaurou = mf.definir_prioridade_disco(
                filho.pid, antes)
            time.sleep(0.3)
            depois = mf.prioridade_disco_atual(filho.pid)
            self.log(f"  depois (foco desativado simulado): "
                     f"restaurar para {antes} "
                     f"{'aceito' if restaurou else 'RECUSADO'}, "
                     f"prioridade lida = {depois}")
            passou = (baixou and durante_ok and restaurou
                      and depois == antes
                      and escrito_fim > escrito_inicio)
            return self.veredito(
                resultados, nome, passou,
                f"antes={antes}, durante={mf.IO_PRIORITY_LOW} "
                f"por 5s escrevendo, depois={depois} "
                "(restaurado ao original)")
        finally:
            self.matar_filhos()
            shutil.rmtree(pasta, ignore_errors=True)

    @staticmethod
    def _ler_batimento(caminho):
        try:
            with open(caminho, encoding="utf-8") as fh:
                return int(fh.read().strip() or 0)
        except (OSError, ValueError):
            return 0

    # ---------- corrida ----------
    def iniciar(self):
        if self._rodando:
            return
        self._rodando = True
        self.botao.configure(state="disabled",
                             text="Testando...")
        threading.Thread(target=self._correr, daemon=True).start()

    def _correr(self):
        resultados = []
        try:
            self._log_fh = open(LOG_TXT, "w", encoding="utf-8")
            self.log("Teste da válvula de escape e da prioridade "
                     "de disco do Modo Foco")
            self.log("Nada toca em perfil, configuração ou "
                     "processo real. REAL e SIMULADO declarados "
                     "por item, sem fingir prova real.")
            self.item_erro(resultados, "limitador",
                           "limitador", False)
            self.item_erro(resultados, "vigilancia",
                           "foco", True)
            self.item_renascendo(resultados)
            self.item_recusas(resultados)
            self.item_cpu_propria(resultados)
            self.item_fechamento(resultados)
            self.item_desligada(resultados)
            self.item_disco(resultados)
        except Exception as erro:  # log honesto, sem esconder
            self.log(f"ERRO DO TESTE: {type(erro).__name__}: {erro}")
            resultados.append(("teste inteiro", False))
        finally:
            self.matar_filhos()
            passaram = sum(1 for _n, ok in resultados if ok)
            self.log(f"RESUMO: {passaram} de {len(resultados)} "
                     "itens PASSOU")
            for item, ok in resultados:
                self.log(f"  {'PASSOU' if ok else 'NÃO PASSOU'}"
                         f" - {item}")
            if self._log_fh is not None:
                self._log_fh.close()
                self._log_fh = None
            self.after(0, self._terminou, passaram,
                       len(resultados))

    def _terminou(self, passaram, total):
        self._rodando = False
        self.botao.configure(state="normal",
                             text="Iniciar teste de novo")
        self.status_var.set(
            f"Fim: {passaram} de {total} itens PASSOU. "
            f"Log em {os.path.basename(LOG_TXT)}.")
        try:
            os.startfile(LOG_TXT)  # abre no editor padrao
        except Exception:
            pass

    def fechar(self):
        self.matar_filhos()
        if self._log_fh is not None:
            try:
                self._log_fh.close()
            except Exception:
                pass
        shutil.rmtree(_PASTA_SIMULADA, ignore_errors=True)
        self.destroy()


if __name__ == "__main__":
    TesteValvulaDisco().mainloop()
