#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Teste de UM CLIQUE do Modo Foco: duplo clique e ele faz tudo.

Sem configurar nada na mao. Ao abrir, este teste:
  1. Se o Modo Foco nao estiver aberto, abre a copia desta
     pasta (modo_foco.pyw) sozinho e espera responder. O
     assistente inicial e os cartoes de abertura ficam
     adiados nessa abertura, sem gravar versao apresentada:
     depois do teste eles aparecem normal.
  2. Guarda suas configuracoes atuais, aplica a combinacao
     de teste (valvula ligada, limitador ligado 6,2% espera
     0, afinidade ligada 2 nucleos, disco ligado, prioridade
     da ativacao, perfil temporario que permite todo
     aplicativo conhecido, para NAO fechar nada real seu) e
     ativa o foco sozinho.
  3. Roda os itens na ordem, religando o que desligou entre
     um item e outro, sem voce clicar em nada:
       1. Erro no limitador: ignora 9, na 10a desliga so ele.
       2. Erro na vigilancia: ignora 9, na 10a desliga o foco.
       3. Fechamento fora da lista: barrado antes, nome
          mostrado, ignora 9, na 10a desliga tudo.
       4. Peso proprio: janela 10 de 30 desliga na hora.
       5. Disco 2 para 1 para 2, desativando sozinho no meio.
  4. No fim, mesmo em erro ou fechando no meio, restaura
     suas configuracoes exatamente como estavam, apaga o
     perfil temporario (que nunca foi salvo) e abre o log
     teste-tudo-um-clique.txt com veredito por item.

Nada disso vai para a versao final: a configuracao de teste
so existe durante o teste, o gancho so acorda com arquivo de
teste nesta pasta e perfil nenhum seu e tocado. Processo
descartavel (node.exe do item do disco) morre no fim, em
erro ou ao fechar. Pode apagar este arquivo e o log depois;
eles nao fazem parte da instalacao.

Se o foco ja estiver ativo quando clicar, o teste para e diz
exatamente o que falta (desativar e clicar de novo), para
nao mexer na sua sessao. Se o executavel instalado antigo
estiver aberto no lugar da copia desta pasta, idem: ele diz
para fechar e clicar de novo, que ele abre a copia certa.
"""

import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import tkinter as tk
import uuid
from importlib.machinery import SourceFileLoader

BASE = os.path.dirname(os.path.abspath(__file__))
LOG_TXT = os.path.join(BASE, "teste-tudo-um-clique.txt")
_APPDATA_REAL = os.environ.get("APPDATA", "")
DATA_REAL = os.path.join(_APPDATA_REAL, "ModoFoco") \
    if _APPDATA_REAL else ""
# Se este teste morrer no meio (fechado a forca, queda de
# energia), o marcador guarda o snapshot e a proxima abertura
# restaura antes de qualquer outra coisa.
MARCADOR = os.path.join(
    DATA_REAL, "teste-tudo-um-clique-pendente.json") \
    if DATA_REAL else ""
_PASTA_SIMULADA = tempfile.mkdtemp(prefix="modo-foco-um-clique-")
os.environ["APPDATA"] = _PASTA_SIMULADA


def carregar_modo_foco():
    caminho = os.path.join(BASE, "modo_foco.pyw")
    if not os.path.exists(caminho):
        raise SystemExit(
            "Nao achei o modo_foco.pyw nesta pasta. Este teste "
            "precisa ficar na mesma pasta dele.")
    spec = importlib.util.spec_from_loader(
        "modo_foco_um_clique",
        SourceFileLoader("modo_foco_um_clique", caminho))
    modulo = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(modulo)
    return modulo


mf = carregar_modo_foco()

CODIGO_NODE = (
    "const fs=require('fs');const alvo=process.argv[2];"
    "const bat=process.argv[3];let total=0;"
    "const fim=Date.now()+180000;"
    "const bloco=Buffer.alloc(65536,120);"
    "function passo(){if(Date.now()>fim)process.exit(0);"
    "fs.appendFileSync(alvo,bloco);total+=bloco.length;"
    "if(total>8*1024*1024){fs.rmSync(alvo,{force:true});total=0;}"
    "fs.writeFileSync(bat,String(total));setTimeout(passo,50);}"
    "passo();"
)


class TesteUmClique(tk.Tk):
    def __init__(self):
        super().__init__()
        self.title("Teste de um clique do Modo Foco")
        self.geometry("680x640")
        self.minsize(540, 520)
        self.configure(bg="#0d1117")
        self._cancelar = threading.Event()
        self._terminou = threading.Event()
        self._snapshot = None
        self._resultados = []
        self._filho = None
        self._io_proprio_original = None
        self._log_fh = open(LOG_TXT, "w", encoding="utf-8")
        tk.Label(self, text="TESTE DE UM CLIQUE",
                 bg="#0d1117", fg="#e6edf3",
                 font=("Segoe UI", 16, "bold")).pack(
                     anchor="w", padx=14, pady=(12, 2))
        tk.Label(
            self, bg="#0d1117", fg="#c9d1d9", justify="left",
            wraplength=640, font=("Segoe UI", 10),
            text="Ja esta rodando sozinho: guarda suas "
                 "configuracoes, aplica a combinacao de teste, "
                 "ativa o foco sem fechar nada seu, roda os 5 "
                 "itens religando o que desligar e no fim "
                 "restaura tudo como estava. Nao precisa "
                 "clicar em mais nada; so olhe o Modo Foco "
                 "ignorando 9 vezes e desligando na 10a.").pack(
                     anchor="w", padx=14)
        self.botao_parar = tk.Button(
            self, text="Parar e restaurar minhas configuracoes",
            bg="#b62324", fg="white", relief="flat", bd=0,
            padx=14, pady=7, cursor="hand2",
            font=("Segoe UI", 11, "bold"), command=self.parar)
        self.botao_parar.pack(anchor="w", padx=14, pady=8)
        self.status_var = tk.StringVar(value="Comecando...")
        tk.Label(self, textvariable=self.status_var, bg="#0d1117",
                 fg="#7ee787", justify="left", wraplength=640,
                 font=("Segoe UI", 10, "bold")).pack(
                     anchor="w", padx=14, pady=6)
        self.texto = tk.Text(self, bg="#161b22", fg="#c9d1d9",
                             font=("Consolas", 9), height=18,
                             state="disabled")
        self.texto.pack(fill="both", expand=True, padx=14,
                        pady=(0, 14))
        self.protocol("WM_DELETE_WINDOW", self.fechar)
        self.log("Teste de um clique iniciado. Nada para "
                 "configurar na mao.")
        threading.Thread(target=self._correr, daemon=True).start()

    # ---------- log e status ----------
    def log(self, linha):
        texto = time.strftime("[%H:%M:%S] ") + linha
        try:
            self._log_fh.write(texto + "\n")
            self._log_fh.flush()
        except (OSError, ValueError):
            pass
        try:
            self.after(0, self._log_ui, texto)
        except Exception:
            pass

    def _log_ui(self, texto):
        self.texto.configure(state="normal")
        self.texto.insert("end", texto + "\n")
        self.texto.see("end")
        self.texto.configure(state="disabled")

    def status(self, texto):
        try:
            self.after(0, self.status_var.set, texto)
        except Exception:
            pass

    def veredito(self, nome, passou, detalhe):
        self._resultados.append((nome, passou))
        self.log(f"VEREDITO {nome}: "
                 f"{'PASSOU' if passou else 'NÃO PASSOU'} - "
                 f"{detalhe}")
        return passou

    def dormir(self, segundos):
        fim = time.time() + segundos
        while time.time() < fim and not self._cancelar.is_set():
            time.sleep(min(0.25, max(0.0, fim - time.time())))

    # ---------- canal com o aplicativo ----------
    def comando(self, acao, extra=None, timeout=15):
        if not DATA_REAL:
            return None
        nonce = uuid.uuid4().hex
        dados = {"magia": mf.TESTE_VALVULA_MAGIA, "acao": acao,
                 "nonce": nonce, "quando": time.time(),
                 "um_clique": True}
        if extra:
            dados.update(extra)
        destino = os.path.join(DATA_REAL, mf.TESTE_VALVULA_COMANDO)
        resposta_path = os.path.join(
            DATA_REAL, mf.TESTE_VALVULA_RESPOSTA)
        try:
            os.makedirs(DATA_REAL, exist_ok=True)
            with open(destino + ".tmp", "w", encoding="utf-8") as fh:
                json.dump(dados, fh)
            os.replace(destino + ".tmp", destino)
        except OSError:
            return None
        fim = time.time() + timeout
        while time.time() < fim:
            try:
                with open(resposta_path, encoding="utf-8") as fh:
                    resposta = json.load(fh)
                if resposta.get("nonce") == nonce:
                    return resposta
            except (OSError, ValueError):
                pass
            time.sleep(0.2)
        return None

    def estado(self, timeout=15):
        resposta = self.comando("estado", timeout=timeout)
        return resposta.get("estado") if resposta else None

    def esperar_estado(self, condicao, timeout, descricao,
                       processo=None):
        inicio = time.time()
        fim = inicio + timeout
        estado = None
        ultimo_aviso = inicio
        while time.time() < fim and not self._cancelar.is_set():
            estado = self.estado(timeout=5)
            if estado and condicao(estado):
                return estado
            if processo is not None and processo.poll() is not None:
                self.log(
                    f"Esperando {descricao}: o processo que o "
                    f"teste abriu encerrou (codigo "
                    f"{processo.returncode}) antes de responder "
                    "pelo gancho.")
                return None
            agora = time.time()
            if agora - ultimo_aviso >= 10:
                ultimo_aviso = agora
                vivo = ("processo aberto"
                        if processo is not None
                        and processo.poll() is None
                        else "sem processo filho")
                self.log(
                    f"Ainda esperando {descricao} "
                    f"({int(agora - inicio)}s, {vivo}). "
                    f"Ultimo estado: {json.dumps(estado)}")
                self.status(
                    f"Esperando {descricao} "
                    f"({int(agora - inicio)}s)...")
            self.dormir(1)
        self.log(f"Esperando {descricao}: nao veio a tempo "
                 f"em {timeout}s. Ultimo estado: "
                 f"{json.dumps(estado)}")
        return None

    # ---------- abertura do aplicativo ----------
    def garantir_aplicativo(self):
        estado = self.estado(timeout=4)
        if estado is not None:
            if "teste_um_clique_ativo" not in estado:
                self.log(
                    "O Modo Foco aberto e uma copia antiga, sem "
                    "o teste de um clique. Feche ele e clique "
                    "neste teste de novo: ele abre a copia "
                    "desta pasta sozinho.")
                return None
            self.log(
                "Modo Foco ja aberto e respondendo; assistente "
                "e cartoes de abertura adiados pelo teste, sem "
                "gravar versao apresentada.")
            return estado
        self.status("Abrindo o Modo Foco desta pasta...")
        self.log("Modo Foco fechado: abrindo a copia desta "
                 "pasta sozinho, com assistente e cartoes de "
                 "abertura adiados nesta abertura.")
        executavel = sys.executable or "pythonw.exe"
        pythonw = os.path.join(os.path.dirname(executavel),
                               "pythonw.exe")
        if os.path.exists(pythonw):
            executavel = pythonw
        # Este teste troca o APPDATA do proprio processo para
        # uma pasta simulada ao carregar o modulo. O aplicativo
        # filho NAO pode herdar isso: ele precisa do APPDATA
        # real, onde o gancho le o comando, senao abre como
        # instalacao nova simulada, para no assistente e nunca
        # responde (foi o defeito visto na Jolyne).
        ambiente = dict(os.environ)
        if _APPDATA_REAL:
            ambiente["APPDATA"] = _APPDATA_REAL
        ambiente[mf.TESTE_UM_CLIQUE_AMBIENTE] = "1"
        try:
            processo = subprocess.Popen(
                [executavel, os.path.join(BASE, "modo_foco.pyw")],
                cwd=BASE, env=ambiente)
        except OSError as erro:
            self.log(f"Nao consegui abrir o modo_foco.pyw: {erro}")
            return None
        estado = self.esperar_estado(
            lambda e: "teste_um_clique_ativo" in e, 120,
            "o Modo Foco abrir, adiar o assistente e "
            "responder pelo gancho",
            processo=processo)
        if estado is None:
            if processo.poll() is None:
                self.log(
                    "O Modo Foco continua aberto, mas nao "
                    "respondeu pelo gancho em 120s. Nada foi "
                    "mexido; feche ele e clique neste teste de "
                    "novo.")
            else:
                self.log(
                    "O Modo Foco nao respondeu. Se o executavel "
                    "instalado antigo estiver aberto, feche ele "
                    "e clique neste teste de novo: ele abre a "
                    "copia desta pasta sozinho. Nada foi mexido.")
        else:
            self.log(
                "Modo Foco respondeu pelo gancho; assistente "
                "adiado sem gravar versao apresentada.")
        return estado

    def restaurar_pendente_antigo(self):
        if not MARCADOR or not os.path.exists(MARCADOR):
            return
        try:
            with open(MARCADOR, encoding="utf-8") as fh:
                snapshot = json.load(fh)
        except (OSError, ValueError):
            snapshot = None
        if snapshot:
            self.log("Achei restauracao pendente de um teste "
                     "anterior interrompido: restaurando antes "
                     "de comecar.")
            resposta = self.comando("restaurar_tudo",
                                    extra=snapshot)
            self.log("Restauracao pendente: "
                     + ("feita" if resposta
                        and not resposta.get("erro")
                        else "NAO feita, confira as configuracoes"))
        try:
            os.remove(MARCADOR)
        except OSError:
            pass

    # ---------- itens ----------
    def provocar_10_vezes(self, chave, nome, acao_final,
                          desligou_no_fim):
        for vez in range(1, 11):
            if self._cancelar.is_set():
                return self.veredito(nome, False,
                                     "parado por voce")
            self.status(
                f"{nome}: provocacao {vez} de 10"
                + (" (ignorando, nada desliga)" if vez < 10
                   else " (agora desliga a parte com problema)"))
            resposta = self.comando(chave)
            if not resposta:
                return self.veredito(
                    nome, False,
                    f"aplicativo nao respondeu na vez {vez}")
            evento = resposta.get("evento") or {}
            estado = resposta.get("estado") or {}
            self.log(
                f"  vez {vez}/10: acao={evento.get('acao')} "
                f"ignorado={evento.get('ignorado')} "
                f"vezes={evento.get('vezes')} "
                f"foco={estado.get('foco_ativo')} "
                f"limitador={estado.get('limitador_cpu_ligado')} "
                f"pendentes={estado.get('pendentes_total')}")
            if vez < 10:
                ok = (evento.get("ignorado") is True
                      and evento.get("acao") == "ignorar"
                      and evento.get("vezes") == vez
                      and estado.get("foco_ativo") is True
                      and estado.get("limitador_cpu_ligado")
                      is True
                      and estado.get("pendentes_total", 0) > 0)
                if not ok:
                    return self.veredito(
                        nome, False,
                        f"na vez {vez} devia ignorar sem "
                        f"desligar nada: evento={evento} "
                        f"estado={estado} "
                        f"erro={resposta.get('erro')}")
            else:
                estado = self.esperar_estado(
                    desligou_no_fim, 30,
                    "a parte com problema desligar") or estado
                self.log("Depois da 10a, estado real: "
                         + json.dumps(estado,
                                      ensure_ascii=False))
                ok = (evento.get("ignorado") is False
                      and evento.get("acao") == acao_final
                      and evento.get("vezes") == 10
                      and desligou_no_fim(estado))
                return self.veredito(
                    nome, ok,
                    "ignorou 9 vezes sem desligar nada, aviso "
                    "esperando na telinha, e na 10a desligou a "
                    "parte com problema, sozinho"
                    if ok else
                    f"na 10a devia desligar: evento={evento} "
                    f"estado={estado} "
                    f"erro={resposta.get('erro')}")

    def religar(self):
        """Religa limitador e foco entre itens, sem clique."""
        if self._cancelar.is_set():
            return False
        self.status("Religando sozinho para o proximo item...")
        resposta = self.comando("religar_teste")
        if not resposta or resposta.get("erro"):
            self.log("Religar falhou: "
                     + str((resposta or {}).get("erro")
                           or "sem resposta"))
            return False
        estado = self.esperar_estado(
            lambda e: e.get("foco_ativo") is True
            and e.get("limitador_cpu_ligado") is True,
            40, "foco e limitador religados")
        if estado:
            self.log("Religado sozinho. Estado real: "
                     + json.dumps(estado, ensure_ascii=False))
        return estado is not None

    def item_cpu_propria(self):
        nome = "peso proprio: janela 10 de 30 desliga na hora"
        self.status("Peso proprio: janela de verificacao "
                    "provocada, deve desligar na hora...")
        resposta = self.comando("cpu_propria")
        if not resposta:
            return self.veredito(nome, False,
                                 "aplicativo nao respondeu")
        evento = resposta.get("evento") or {}
        estado = self.esperar_estado(
            lambda e: e.get("foco_ativo") is False, 30,
            "o foco desligar na hora") or \
            (resposta.get("estado") or {})
        self.log("Depois da janela, estado real: "
                 + json.dumps(estado, ensure_ascii=False))
        ok = (evento.get("acao") == "foco"
              and evento.get("grave") is True
              and evento.get("ignorado") is False
              and evento.get("vezes") == 10
              and estado.get("foco_ativo") is False)
        return self.veredito(
            nome, ok,
            "janela bateu 10 de 30 acima do limite e desligou "
            "o foco na hora, com aviso, sem ignorar antes"
            if ok else
            f"devia desligar na hora: evento={evento} "
            f"estado={estado} erro={resposta.get('erro')}")

    def item_disco(self):
        nome = "disco 2 para 1 para 2 sozinho"
        node = shutil.which("node") or \
            r"C:\Program Files\nodejs\node.exe"
        if not os.path.exists(node):
            return self.veredito(
                nome, False,
                "node.exe nao encontrado; item nao provocado, "
                "sem simular fingindo")
        pasta = tempfile.mkdtemp(prefix="modo-foco-disco-1clique-")
        alvo = os.path.join(pasta, "descartavel.bin")
        batimento = os.path.join(pasta, "batimento.txt")
        script = os.path.join(pasta, "escreve.js")
        with open(script, "w", encoding="utf-8") as fh:
            fh.write(CODIGO_NODE)
        try:
            self._io_proprio_original = \
                mf.prioridade_disco_atual(os.getpid())
            mf.definir_prioridade_disco(os.getpid(), 2)
            self._filho = subprocess.Popen(
                [node, script, alvo, batimento])
            self.dormir(0.5)
            if self._filho.poll() is not None:
                return self.veredito(nome, False,
                                     "descartavel morreu ao nascer")
            nasceu = mf.prioridade_disco_atual(self._filho.pid)
            if nasceu == 1:
                mf.definir_prioridade_disco(self._filho.pid, 2)
                nasceu = mf.prioridade_disco_atual(self._filho.pid)
            self.log(f"Descartavel node.exe pid={self._filho.pid} "
                     f"nasceu com prioridade de disco = {nasceu} "
                     "(2 e normal, 1 e baixa)")
            if nasceu != 2:
                return self.veredito(
                    nome, False,
                    f"nasceu em {nasceu}, nao em 2; queda nao "
                    "provada, sem fingir")
            self.status("Disco: esperando cair para 1 durante "
                        "o foco...")
            durante = None
            fim = time.time() + 20
            while time.time() < fim \
                    and not self._cancelar.is_set():
                durante = mf.prioridade_disco_atual(
                    self._filho.pid)
                self.log(f"  durante o foco: prioridade={durante}")
                if durante == 1:
                    break
                self.dormir(0.5)
            if durante != 1:
                return self.veredito(
                    nome, False,
                    f"nao caiu para 1 durante o foco "
                    f"(ficou {durante})")
            self.status("Disco caiu para 1. Desativando sozinho "
                        "para voltar para 2...")
            resposta = self.comando("desativar_teste")
            if not resposta:
                return self.veredito(
                    nome, False, "desativar nao respondeu")
            depois = None
            fim = time.time() + 20
            while time.time() < fim \
                    and not self._cancelar.is_set():
                depois = mf.prioridade_disco_atual(
                    self._filho.pid)
                self.log(f"  depois de desativar: "
                         f"prioridade={depois}")
                if depois == 2:
                    break
                self.dormir(0.5)
            passou = depois == 2 and self._filho.poll() is None
            return self.veredito(
                nome, passou,
                "2 ao nascer, 1 durante o foco, 2 depois de "
                "desativar sozinho, lido de verdade"
                if passou else
                f"depois ficou {depois}, esperado 2")
        finally:
            self.matar_filho()
            if self._io_proprio_original is not None:
                mf.definir_prioridade_disco(
                    os.getpid(), self._io_proprio_original)
                self._io_proprio_original = None
            shutil.rmtree(pasta, ignore_errors=True)

    # ---------- corrida inteira ----------
    def _correr(self):
        try:
            estado = self.garantir_aplicativo()
            if estado is None:
                self.veredito("abrir o Modo Foco", False,
                              "veja a instrucao no log acima; "
                              "nada foi mexido")
                return
            self.restaurar_pendente_antigo()
            estado = self.estado()
            self.log("Estado antes de tudo: "
                     + json.dumps(estado, ensure_ascii=False))
            if estado and estado.get("foco_ativo"):
                self.veredito(
                    "preparar", False,
                    "foco ja estava ativo: desative o foco e "
                    "clique neste teste de novo, para ele nao "
                    "mexer na sua sessao. Nada foi mexido.")
                self.status("Foco ja ativo: desative e clique "
                            "de novo. Nada foi mexido.")
                return
            self.status("Guardando suas configuracoes e "
                        "aplicando a combinacao de teste...")
            resposta = self.comando("preparar_teste", timeout=30)
            if not resposta or resposta.get("erro"):
                self.veredito(
                    "preparar", False,
                    str((resposta or {}).get("erro")
                        or "sem resposta do aplicativo"))
                return
            self._snapshot = (resposta.get("evento") or {}) \
                .get("snapshot")
            if not self._snapshot:
                self.veredito("preparar", False,
                              "snapshot nao voltou; parando "
                              "sem provocar nada")
                return
            self.log("Configuracoes de antes guardadas: "
                     + json.dumps(
                         self._snapshot.get("config_antes"),
                         ensure_ascii=False))
            if MARCADOR:
                try:
                    with open(MARCADOR, "w",
                              encoding="utf-8") as fh:
                        json.dump(self._snapshot, fh,
                                  ensure_ascii=False)
                except OSError:
                    pass
            estado = self.esperar_estado(
                lambda e: e.get("foco_ativo") is True
                and e.get("limitador_cpu_ligado") is True
                and e.get("afinidade_ligada") is True
                and e.get("prioridade_disco_ligada") is True
                and e.get("valvula_escape_ligada") is True,
                40, "foco ativo com a combinacao de teste")
            if estado is None:
                self.veredito("preparar", False,
                              "combinacao de teste nao ficou "
                              "pronta")
                return
            self.log("Combinacao de teste ativa. Estado real: "
                     + json.dumps(estado, ensure_ascii=False))
            itens = [
                lambda: self.provocar_10_vezes(
                    "erro_limitador",
                    "erro no limitador: ignora 9, na 10a "
                    "desliga so ele", "limitador",
                    lambda e: e.get(
                        "limitador_cpu_ligado") is False
                    and e.get("foco_ativo") is True),
                lambda: self.provocar_10_vezes(
                    "erro_vigilancia",
                    "erro na vigilancia: ignora 9, na 10a "
                    "desliga o foco", "foco",
                    lambda e: e.get("foco_ativo") is False),
                lambda: self.provocar_10_vezes(
                    "fechamento_fora",
                    "fechamento fora da lista: ignora 9, na "
                    "10a desliga tudo", "tudo",
                    lambda e: e.get("foco_ativo") is False),
                self.item_cpu_propria,
                self.item_disco,
            ]
            for indice, item in enumerate(itens):
                if self._cancelar.is_set():
                    self.log("Parado por voce; restaurando.")
                    break
                item()
                if indice < len(itens) - 1 \
                        and not self._cancelar.is_set():
                    if not self.religar():
                        self.veredito(
                            "religar entre itens", False,
                            "nao religou sozinho; parando e "
                            "restaurando")
                        break
        except Exception as erro:
            self.log(f"ERRO DO TESTE: {type(erro).__name__}: "
                     f"{erro}")
            self._resultados.append(("teste inteiro", False))
        finally:
            self.matar_filho()
            self.restaurar_final()
            self.encerrar()

    def restaurar_final(self):
        if not self._snapshot:
            return
        self.status("Restaurando suas configuracoes...")
        extra = dict(self._snapshot)
        extra["liberar_abertura"] = True
        resposta = self.comando("restaurar_tudo",
                                extra=extra, timeout=30)
        if resposta and not resposta.get("erro"):
            estado = resposta.get("estado") or {}
            antes = self._snapshot.get("config_antes") or {}
            confere = (
                estado.get("foco_ativo") is False
                and estado.get("limitador_cpu_ligado")
                == bool(antes.get("limitador_cpu_ligado"))
                and estado.get("prioridade_disco_ligada")
                == bool(antes.get("prioridade_disco_ligada"))
                and estado.get("valvula_escape_ligada")
                == bool(antes.get(
                    "valvula_escape_ligada", True))
                and estado.get("perfil_atual")
                == self._snapshot.get("perfil_antes"))
            self.log("Configuracoes restauradas. Estado real: "
                     + json.dumps(estado, ensure_ascii=False))
            self.veredito(
                "restaurar configuracoes de antes", confere,
                "tudo de volta como estava, perfil temporario "
                "removido" if confere else
                "estado final nao bate com o de antes; "
                "confira no log")
            if MARCADOR:
                try:
                    os.remove(MARCADOR)
                except OSError:
                    pass
        else:
            self.log("NAO consegui restaurar pelo gancho. "
                     "Marcador pendente guardado: a proxima "
                     "abertura deste teste restaura antes de "
                     "comecar. Configuracoes de antes: "
                     + json.dumps(
                         self._snapshot.get("config_antes"),
                         ensure_ascii=False))
            self.veredito("restaurar configuracoes de antes",
                          False, "restauracao pendente guardada")
        self._snapshot = None

    def matar_filho(self):
        if self._filho is not None:
            try:
                if self._filho.poll() is None:
                    self._filho.kill()
                    self._filho.wait(timeout=5)
            except Exception:
                pass
            self._filho = None

    def parar(self):
        self._cancelar.set()
        self.status("Parando e restaurando suas "
                    "configuracoes...")

    def fechar(self):
        if not self._terminou.is_set():
            # Fechar no meio nao deixa configuracao de teste
            # salva: cancela, a corrida restaura e so entao a
            # janela fecha de verdade.
            self.parar()
            self.after(500, self._fechar_quando_terminar)
            return
        self.destroy()

    def _fechar_quando_terminar(self):
        if self._terminou.is_set():
            self.destroy()
        else:
            self.after(500, self._fechar_quando_terminar)

    def encerrar(self):
        passaram = sum(1 for _n, ok in self._resultados if ok)
        self.log(f"RESUMO: {passaram} de "
                 f"{len(self._resultados)} itens PASSOU")
        for item, ok in self._resultados:
            self.log(f"  {'PASSOU' if ok else 'NÃO PASSOU'} "
                     f"- {item}")
        self.status(
            f"Terminou: {passaram} de {len(self._resultados)} "
            "itens PASSOU. Log aberto ao lado.")
        try:
            self.after(0, lambda: self.botao_parar.configure(
                text="Fechar", command=self.destroy))
        except Exception:
            pass
        try:
            self._log_fh.close()
        except Exception:
            pass
        try:
            os.startfile(LOG_TXT)
        except Exception:
            pass
        shutil.rmtree(_PASTA_SIMULADA, ignore_errors=True)
        self._terminou.set()


if __name__ == "__main__":
    TesteUmClique().mainloop()
