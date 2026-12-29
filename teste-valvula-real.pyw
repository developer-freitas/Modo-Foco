#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Teste REAL da válvula de escape, no Modo Foco aberto.

Duplo clique para abrir. Diferente do teste-valvula-e-disco.pyw,
este aqui provoca defeito de verdade, controlado, no Modo Foco
que estiver aberto nesta máquina, para você ver o desenho novo
funcionando: a válvula IGNORA o problema, continua rodando e
deixa o aviso esperando na telinha de registro da aba Foco,
sem desligar nada. Só na DÉCIMA vez do mesmo problema ela
desliga a parte com problema, na sua frente. Nada é simulado
isolado: quem ignora e quem desliga é a válvula do aplicativo
aberto.

Como funciona, sem mistério: o modo_foco.pyw tem um gancho de
teste que só acorda se ESTE arquivo estiver na mesma pasta
dele. Instalação comum não tem este arquivo, então usuário
comum nunca alcança o gancho. Este teste manda um comando de
uso único pela pasta de dados, o aplicativo aberto executa a
provocação na válvula de verdade e responde com o estado real
(foco ligado ou não, limitador ligado ou não). Apagar este
arquivo desliga o gancho na hora.

Antes de cada item, este teste mostra o que vai fazer e pede
sua confirmação. Nada acontece sem você aceitar aquele item.

Configuração exata antes de começar:
  1. Abra o modo_foco.pyw desta pasta (não o executável
     instalado antigo, que ainda não tem a válvula).
  2. Aba Válvula de escape: "Ligar a válvula de escape" marcado.
  3. Aba Limitador de CPU: limitador ligado, limite 6,2%,
     esperar antes de limitar 0, e "Baixar a prioridade de
     disco do fundo" marcado.
  4. Aba Foco: perfil que permita o que você quer manter
     aberto (ativar o foco fecha aplicativo conhecido fora do
     perfil, como sempre) e clique em ATIVAR.

Ordem dos itens (botões numerados nesta janela). Cada item
provoca o mesmo problema 10 vezes seguidas, uma por vez,
conferindo o estado real depois de cada uma:
  1. Erro no limitador: nas 9 primeiras, ignorado, limitador
     e foco continuam ligados e o aviso espera na telinha. Na
     décima, desliga SÓ o limitador. O foco continua.
  2. Erro na vigilância: religue o limitador e confirme o
     foco ativo; nas 9 primeiras, ignorado e nada desliga. Na
     décima, desliga o FOCO INTEIRO e o aviso aparece ao
     desativar, sem pop-up roubando a tela.
  3. Fechamento fora da lista: ative o foco de novo; a
     conferência barra antes de fechar e mostra o processo
     (jogo-desconhecido-teste.exe, nome de teste, nenhum
     processo real é fechado). Nas 9 primeiras, ignorado e o
     foco continua. Na décima, desliga tudo e avisa depois.
  4. Disco 2 para 1 para 2: ative o foco com a prioridade de
     disco ligada; um processo descartável (node.exe) nasce
     em prioridade normal (2), o fundo baixa para 1 durante
     o foco, você clica em DESATIVAR no Modo Foco e ele volta
     para 2. Lido de verdade a cada meio segundo.
  5. Peso do próprio Modo Foco: ative o foco de novo. A
     janela de verificação é provocada na válvula de verdade
     (espera de 1 minuto já vencida e 10 verificações acima
     do limite, uma por segundo): ela deve desligar o FOCO
     NA HORA e avisar, sem ignorar 9 vezes antes. O peso é
     injetado pelo gancho; quem conta, decide e desliga é o
     produto aberto.

No fim, "Restaurar e encerrar" devolve limitador, disco,
válvula, registro e avisos pendentes ao estado de antes do
teste, pelo mesmo gancho, e declara no log. Perfil nenhum é
tocado. O processo descartável morre no fim, em erro ou ao
fechar esta janela. Log em teste-valvula-real.txt, abre
sozinho no fim. Pode apagar os dois arquivos depois; eles
não fazem parte da instalação.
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
from tkinter import messagebox

BASE = os.path.dirname(os.path.abspath(__file__))
LOG_TXT = os.path.join(BASE, "teste-valvula-real.txt")
# Pasta de dados REAL do Modo Foco aberto (antes de simular
# APPDATA para importar as funções de disco sem tocar em nada).
_APPDATA_REAL = os.environ.get("APPDATA", "")
DATA_REAL = os.path.join(_APPDATA_REAL, "ModoFoco") \
    if _APPDATA_REAL else ""
_PASTA_SIMULADA = tempfile.mkdtemp(prefix="modo-foco-teste-real-")
os.environ["APPDATA"] = _PASTA_SIMULADA


def carregar_modo_foco():
    caminho = os.path.join(BASE, "modo_foco.pyw")
    if not os.path.exists(caminho):
        raise SystemExit(
            "Não achei o modo_foco.pyw nesta pasta. Este teste "
            "precisa ficar na mesma pasta dele.")
    spec = importlib.util.spec_from_loader(
        "modo_foco_teste_real",
        SourceFileLoader("modo_foco_teste_real", caminho))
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

CONFIRMACOES = {
    "erro_limitador": (
        "Item 1, erro no limitador",
        "Vou provocar o mesmo problema no limitador do Modo "
        "Foco ABERTO 10 vezes seguidas. Nas 9 primeiras, a "
        "válvula deve IGNORAR: limitador e foco continuam "
        "ligados e o aviso fica esperando na telinha da aba "
        "Foco. Na décima, deve desligar SÓ o limitador de CPU "
        "na sua frente; o foco continua ativo.\n\n"
        "Antes: foco ATIVO, limitador LIGADO, válvula LIGADA.\n"
        "Posso provocar?"),
    "erro_vigilancia": (
        "Item 2, erro na vigilância",
        "Vou provocar o mesmo problema na vigilância do Modo "
        "Foco ABERTO 10 vezes seguidas. Nas 9 primeiras, a "
        "válvula deve IGNORAR e nada desliga. Na décima, deve "
        "desligar o FOCO INTEIRO e o aviso aparece ao "
        "desativar, sem pop-up roubando a tela. Ao desativar, "
        "os aplicativos fechados na ativação podem reabrir, "
        "como sempre.\n\n"
        "Antes: foco ATIVO, limitador RELIGADO, válvula LIGADA.\n"
        "Posso provocar?"),
    "fechamento_fora": (
        "Item 3, fechamento fora da lista",
        "Vou pedir ao Modo Foco ABERTO a conferência de "
        "fechamento de jogo-desconhecido-teste.exe (nome de "
        "teste; nenhum processo real será fechado) 10 vezes "
        "seguidas. A válvula deve barrar ANTES todas as vezes "
        "e mostrar esse nome no aviso esperando na telinha. "
        "Nas 9 primeiras, ignora e o foco continua. Na "
        "décima, desliga o foco inteiro e avisa depois.\n\n"
        "Antes: foco ATIVO de novo, válvula LIGADA.\n"
        "Posso provocar?"),
    "cpu_propria": (
        "Item 5, peso do próprio Modo Foco",
        "Vou provocar a janela de verificação de CPU própria "
        "na válvula do Modo Foco ABERTO: espera de 1 minuto "
        "já vencida e 10 verificações acima do limite "
        "escolhido, uma por segundo. Ela deve desligar o "
        "FOCO INTEIRO NA HORA e avisar, sem ignorar 9 vezes "
        "antes, porque peso atrapalha na hora. O peso é "
        "injetado pelo gancho de teste; quem conta, decide e "
        "desliga é o produto. Ao desativar, os aplicativos "
        "fechados na ativação podem reabrir, como sempre.\n\n"
        "Antes: foco ATIVO de novo, válvula LIGADA.\n"
        "Posso provocar?"),
    "disco": (
        "Item 4, disco 2 para 1 para 2",
        "Vou abrir um processo descartável (node.exe) escrevendo "
        "em arquivo temporário, em prioridade de disco normal "
        "(2). Com o foco ativo e a prioridade de disco ligada, "
        "o Modo Foco deve baixar para 1. Aí você clica em "
        "DESATIVAR no Modo Foco e ele deve voltar para 2.\n\n"
        "Antes: foco ATIVO, prioridade de disco LIGADA.\n"
        "Posso começar?"),
}


class TesteValvulaReal(tk.Tk):
    def __init__(self):
        super().__init__()
        self.title("Teste REAL da válvula de escape")
        self.geometry("680x680")
        self.minsize(540, 560)
        self.configure(bg="#0d1117")
        self._rodando = False
        self._snapshot = None
        self._resultados = []
        self._filho = None
        self._io_proprio_original = None
        self._espera_evento = threading.Event()
        self._log_fh = open(LOG_TXT, "w", encoding="utf-8")
        tk.Label(self, text="TESTE REAL DA VÁLVULA DE ESCAPE",
                 bg="#0d1117", fg="#e6edf3",
                 font=("Segoe UI", 16, "bold")).pack(
                     anchor="w", padx=14, pady=(12, 2))
        tk.Label(
            self, bg="#0d1117", fg="#c9d1d9", justify="left",
            wraplength=640, font=("Segoe UI", 10),
            text="Provoca defeito de verdade, controlado, no Modo "
                 "Foco ABERTO, um item por vez, sempre pedindo "
                 "sua confirmação antes. Antes: abra o "
                 "modo_foco.pyw desta pasta, válvula ligada, "
                 "limitador ligado (6,2%, espera 0), prioridade "
                 "de disco ligada e foco ATIVADO num perfil que "
                 "permita o que você quer manter aberto.").pack(
                     anchor="w", padx=14)
        self.botoes = []
        itens = [
            ("1. Erro no limitador (ignora 9, na 10ª desliga só ele)",
             "erro_limitador"),
            ("2. Erro na vigilância (ignora 9, na 10ª desliga o foco)",
             "erro_vigilancia"),
            ("3. Fechamento fora da lista (ignora 9, na 10ª desliga tudo)",
             "fechamento_fora"),
            ("4. Disco 2 para 1 para 2 (você desativa no meio)",
             "disco"),
            ("5. Peso próprio: janela bate 10 de 30, desliga na hora",
             "cpu_propria"),
        ]
        for texto, chave in itens:
            botao = tk.Button(
                self, text=texto, bg="#1f6feb", fg="white",
                relief="flat", bd=0, padx=14, pady=7,
                cursor="hand2", font=("Segoe UI", 11, "bold"),
                command=lambda c=chave: self.confirmar(c))
            botao.pack(anchor="w", padx=14, pady=4)
            self.botoes.append(botao)
        self.botao_continuar = tk.Button(
            self, text="Já liguei, continuar", bg="#238636",
            fg="white", relief="flat", bd=0, padx=14, pady=7,
            cursor="hand2", font=("Segoe UI", 11, "bold"),
            state="disabled", command=self._continuar)
        self.botao_continuar.pack(anchor="w", padx=14, pady=4)
        self.botao_restaurar = tk.Button(
            self, text="Restaurar configuração de antes e encerrar",
            bg="#b62324", fg="white", relief="flat", bd=0,
            padx=14, pady=7, cursor="hand2",
            font=("Segoe UI", 11, "bold"),
            command=self.restaurar_e_encerrar)
        self.botao_restaurar.pack(anchor="w", padx=14, pady=4)
        self.status_var = tk.StringVar(
            value="Escolha o item 1 quando a configuração acima "
                  "estiver pronta.")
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
        self.log("Teste REAL da válvula de escape no Modo Foco "
                 "aberto. Cada item pede confirmação antes; "
                 "estado lido do aplicativo de verdade pelo "
                 "gancho de teste.")

    # ---------- log e status ----------
    def log(self, linha):
        carimbo = time.strftime("[%H:%M:%S] ")
        texto = carimbo + linha
        try:
            self._log_fh.write(texto + "\n")
            self._log_fh.flush()
        except (OSError, ValueError):
            pass
        self.after(0, self._log_ui, texto)

    def _log_ui(self, texto):
        self.texto.configure(state="normal")
        self.texto.insert("end", texto + "\n")
        self.texto.see("end")
        self.texto.configure(state="disabled")

    def status(self, texto):
        self.after(0, self.status_var.set, texto)

    def veredito(self, nome, passou, detalhe):
        self._resultados.append((nome, passou))
        self.log(f"VEREDITO {nome}: "
                 f"{'PASSOU' if passou else 'NÃO PASSOU'} - "
                 f"{detalhe}")
        return passou

    # ---------- canal com o aplicativo aberto ----------
    def comando(self, acao, extra=None, timeout=15):
        """Manda comando de uso unico ao Modo Foco aberto e
        espera a resposta com o mesmo nonce. None = sem
        resposta (aplicativo fechado ou sem o gancho)."""
        if not DATA_REAL:
            return None
        nonce = uuid.uuid4().hex
        dados = {"magia": mf.TESTE_VALVULA_MAGIA, "acao": acao,
                 "nonce": nonce, "quando": time.time()}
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

    def estado(self):
        resposta = self.comando("estado")
        return resposta.get("estado") if resposta else None

    def garantir_snapshot(self):
        if self._snapshot is not None:
            return True
        caminho = os.path.join(DATA_REAL, "configuracoes.json")
        try:
            with open(caminho, encoding="utf-8") as fh:
                config = json.load(fh)
        except (OSError, ValueError):
            config = {}
        self._snapshot = {
            "config_restaurar": {
                "limitador_cpu_ligado": bool(
                    config.get("limitador_cpu_ligado", False)),
                "prioridade_disco_ligada": bool(
                    config.get("prioridade_disco_ligada", False)),
                "valvula_escape_ligada": mf.valvula_ligada(config),
            },
            "registro_antes": list(
                config.get("valvula_registro") or [])[-50:],
            "pendentes_antes": list(
                config.get("valvula_pendentes") or [])[-10:],
        }
        self.log("Configuração de antes guardada para restaurar "
                 "no fim: "
                 + json.dumps(self._snapshot["config_restaurar"]))
        return True

    def esperar_usuario(self, instrucao):
        self.status(instrucao + " Depois clique em "
                    "\"Já liguei, continuar\" aqui no teste.")
        self.log("Esperando você: " + instrucao)
        self._espera_evento.clear()
        self.after(0, lambda: self.botao_continuar.configure(
            state="normal"))
        ok = self._espera_evento.wait(timeout=900)
        self.after(0, lambda: self.botao_continuar.configure(
            state="disabled"))
        return ok

    def _continuar(self):
        self._espera_evento.set()

    def exigir_estado(self, requisitos, instrucao):
        """Confere o estado real; se faltar algo, pede para
        ligar e confere de novo. None = nao deu."""
        for _ in range(6):
            estado = self.estado()
            if estado is None:
                self.log("Sem resposta do Modo Foco aberto. Abra "
                         "o modo_foco.pyw DESTA pasta (não o "
                         "executável antigo) e tente de novo.")
                if not self.esperar_usuario(
                        "Abra o modo_foco.pyw desta pasta."):
                    return None
                continue
            faltando = [nome for chave, nome in requisitos
                        if not estado.get(chave)]
            self.log("Estado real lido do aplicativo: "
                     + json.dumps(estado, ensure_ascii=False))
            if not faltando:
                return estado
            if not self.esperar_usuario(
                    instrucao + " Falta: "
                    + ", ".join(faltando) + "."):
                return None
        return None

    # ---------- itens ----------
    def confirmar(self, chave):
        if self._rodando:
            return
        titulo, texto = CONFIRMACOES[chave]
        if not messagebox.askokcancel(titulo, texto):
            self.log(f"Item {chave} cancelado por você antes de "
                     "qualquer provocação. Nada foi feito.")
            return
        self._rodando = True
        for botao in self.botoes:
            botao.configure(state="disabled")
        threading.Thread(target=self._correr_item, args=(chave,),
                         daemon=True).start()

    def _correr_item(self, chave):
        try:
            self.garantir_snapshot()
            getattr(self, "item_" + chave)()
        except Exception as erro:
            self.log(f"ERRO DO TESTE no item {chave}: "
                     f"{type(erro).__name__}: {erro}")
            self._resultados.append((chave, False))
        finally:
            self.matar_filho()
            self._rodando = False
            self.after(0, self._liberar_botoes)

    def _liberar_botoes(self):
        for botao in self.botoes:
            botao.configure(state="normal")

    def _provocar_10_vezes(self, chave, nome, requisitos,
                           instrucao, acao_final,
                           desligou_no_fim):
        """Provoca o mesmo problema 10 vezes no aplicativo
        aberto, conferindo o estado real depois de cada uma:
        1 a 9 ignorado sem desligar nada e aviso esperando
        (pendentes crescendo); a 10a desliga a parte com
        problema. desligou_no_fim(estado) confere o fim."""
        antes = self.exigir_estado(requisitos, instrucao)
        if antes is None:
            return self.veredito(nome, False,
                                 "configuração não ficou pronta")
        registro_antes = antes.get("registro_total", 0)
        for vez in range(1, 11):
            self.status(
                f"Provocação {vez} de 10 no aplicativo aberto... "
                + ("olhe a telinha da aba Foco: aviso esperando, "
                   "nada desligado." if vez < 10 else
                   "agora ela deve desligar a parte com problema."))
            resposta = self.comando(chave)
            if not resposta:
                return self.veredito(
                    nome, False,
                    f"aplicativo não respondeu na vez {vez}")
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
                      and estado.get("pendentes_total", 0) > 0
                      and estado.get("registro_total", 0)
                      > registro_antes)
                if not ok:
                    return self.veredito(
                        nome, False,
                        f"na vez {vez} devia ignorar sem "
                        f"desligar nada: evento={evento} "
                        f"estado={estado} "
                        f"erro={resposta.get('erro')}")
            else:
                # Foco desligado pode levar um instante para o
                # estado refletir; confere de novo se precisar.
                fim = time.time() + 30
                while not desligou_no_fim(estado) \
                        and time.time() < fim:
                    time.sleep(1)
                    estado = self.estado() or estado
                self.log("Depois da 10ª, estado real: "
                         + json.dumps(estado,
                                      ensure_ascii=False))
                ok = (evento.get("ignorado") is False
                      and evento.get("acao") == acao_final
                      and evento.get("vezes") == 10
                      and desligou_no_fim(estado))
                return self.veredito(
                    nome, ok,
                    "ignorou 9 vezes sem desligar nada, aviso "
                    "esperando na telinha, e na 10ª desligou a "
                    "parte com problema, na sua frente"
                    if ok else
                    f"na 10ª devia desligar: evento={evento} "
                    f"estado={estado} "
                    f"erro={resposta.get('erro')}")

    def item_erro_limitador(self):
        return self._provocar_10_vezes(
            "erro_limitador",
            "erro no limitador: ignora 9, na 10ª desliga só ele",
            [("foco_ativo", "foco ativo"),
             ("limitador_cpu_ligado", "limitador ligado"),
             ("valvula_escape_ligada", "válvula ligada")],
            "Ative o foco e ligue o limitador e a válvula.",
            "limitador",
            lambda e: e.get("limitador_cpu_ligado") is False
            and e.get("foco_ativo") is True)

    def item_erro_vigilancia(self):
        return self._provocar_10_vezes(
            "erro_vigilancia",
            "erro na vigilância: ignora 9, na 10ª desliga o foco",
            [("foco_ativo", "foco ativo"),
             ("limitador_cpu_ligado", "limitador religado"),
             ("valvula_escape_ligada", "válvula ligada")],
            "Religue o limitador e confirme o foco ativo.",
            "foco",
            lambda e: e.get("foco_ativo") is False)

    def item_fechamento_fora(self):
        return self._provocar_10_vezes(
            "fechamento_fora",
            "fechamento fora da lista: ignora 9, na 10ª desliga tudo",
            [("foco_ativo", "foco ativo"),
             ("limitador_cpu_ligado", "limitador ligado"),
             ("valvula_escape_ligada", "válvula ligada")],
            "Ative o foco de novo, religue o limitador e "
            "confirme a válvula ligada.",
            "tudo",
            lambda e: e.get("foco_ativo") is False)

    def item_cpu_propria(self):
        nome = ("peso próprio: janela 10 de 30 desliga o foco "
                "na hora")
        antes = self.exigir_estado(
            [("foco_ativo", "foco ativo"),
             ("valvula_escape_ligada", "válvula ligada")],
            "Ative o foco de novo e confirme a válvula ligada.")
        if antes is None:
            return self.veredito(nome, False,
                                 "configuração não ficou pronta")
        self.status("Provocando a janela de verificação no "
                    "aplicativo aberto: deve desligar o foco "
                    "na hora e avisar...")
        resposta = self.comando("cpu_propria")
        if not resposta:
            return self.veredito(
                nome, False, "aplicativo não respondeu")
        evento = resposta.get("evento") or {}
        estado = resposta.get("estado") or {}
        fim = time.time() + 30
        while estado.get("foco_ativo") is not False \
                and time.time() < fim:
            time.sleep(1)
            estado = self.estado() or estado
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
        nome = "disco 2 para 1 para 2 no foco de verdade"
        antes = self.exigir_estado(
            [("foco_ativo", "foco ativo"),
             ("prioridade_disco_ligada",
              "prioridade de disco ligada"),
             ("valvula_escape_ligada", "válvula ligada")],
            "Ative o foco e ligue a prioridade de disco.")
        if antes is None:
            return self.veredito(nome, False,
                                 "configuração não ficou pronta")
        node = shutil.which("node") or \
            r"C:\Program Files\nodejs\node.exe"
        if not os.path.exists(node):
            return self.veredito(
                nome, False,
                "node.exe não encontrado; item não provocado, "
                "sem simular fingindo")
        pasta = tempfile.mkdtemp(prefix="modo-foco-disco-real-")
        alvo = os.path.join(pasta, "descartavel.bin")
        batimento = os.path.join(pasta, "batimento.txt")
        script = os.path.join(pasta, "escreve.js")
        with open(script, "w", encoding="utf-8") as fh:
            fh.write(CODIGO_NODE)
        try:
            # Nasce em normal: este teste sobe a propria
            # prioridade de disco para 2 (o filho herda) e
            # restaura a sua no fim.
            self._io_proprio_original = \
                mf.prioridade_disco_atual(os.getpid())
            mf.definir_prioridade_disco(os.getpid(), 2)
            self._filho = subprocess.Popen(
                [node, script, alvo, batimento])
            time.sleep(0.5)
            if self._filho.poll() is not None:
                return self.veredito(nome, False,
                                     "descartável morreu ao nascer")
            nasceu = mf.prioridade_disco_atual(self._filho.pid)
            if nasceu == 1:
                mf.definir_prioridade_disco(self._filho.pid, 2)
                nasceu = mf.prioridade_disco_atual(self._filho.pid)
            self.log(f"Descartável node.exe pid={self._filho.pid} "
                     f"nasceu com prioridade de disco = {nasceu} "
                     "(2 é normal, 1 é baixa)")
            if nasceu != 2:
                return self.veredito(
                    nome, False,
                    f"nasceu em {nasceu}, não em 2; queda não "
                    "provada, sem fingir")
            self.status("Descartável em 2. Esperando o Modo Foco "
                        "baixar para 1 durante o foco...")
            durante = None
            fim = time.time() + 15
            while time.time() < fim:
                durante = mf.prioridade_disco_atual(
                    self._filho.pid)
                self.log(f"  durante o foco: prioridade="
                         f"{durante}, vivo="
                         f"{'sim' if self._filho.poll() is None else 'NÃO'}")
                if durante == 1:
                    break
                time.sleep(0.5)
            if durante != 1:
                return self.veredito(
                    nome, False,
                    f"não caiu para 1 durante o foco "
                    f"(ficou {durante}); confira a opção de "
                    "disco ligada e o foco ativo")
            self.status("Caiu para 1. Agora clique em DESATIVAR "
                        "no Modo Foco e observe voltar para 2.")
            self.log("Esperando você clicar em DESATIVAR no "
                     "Modo Foco...")
            fim = time.time() + 300
            desativou = False
            while time.time() < fim:
                estado = self.estado()
                if estado and estado.get("foco_ativo") is False:
                    desativou = True
                    break
                time.sleep(1)
            if not desativou:
                return self.veredito(
                    nome, False,
                    "foco não foi desativado a tempo; restauração "
                    "não provada")
            depois = None
            fim = time.time() + 15
            while time.time() < fim:
                depois = mf.prioridade_disco_atual(
                    self._filho.pid)
                self.log(f"  depois de desativar: prioridade="
                         f"{depois}")
                if depois == 2:
                    break
                time.sleep(0.5)
            passou = depois == 2 and self._filho.poll() is None
            return self.veredito(
                nome, passou,
                "2 ao nascer, 1 durante o foco, 2 depois de "
                "você desativar, lido de verdade"
                if passou else
                f"depois ficou {depois}, esperado 2")
        finally:
            self.matar_filho()
            if self._io_proprio_original is not None:
                mf.definir_prioridade_disco(
                    os.getpid(), self._io_proprio_original)
                self._io_proprio_original = None
            shutil.rmtree(pasta, ignore_errors=True)

    # ---------- fim ----------
    def matar_filho(self):
        if self._filho is not None:
            try:
                if self._filho.poll() is None:
                    self._filho.kill()
                    self._filho.wait(timeout=5)
            except Exception:
                pass
            self._filho = None

    def restaurar_e_encerrar(self):
        if self._rodando:
            messagebox.showinfo(
                "Teste em andamento",
                "Espere o item atual terminar antes de restaurar.")
            return
        if self._snapshot is not None:
            if not messagebox.askokcancel(
                    "Restaurar e encerrar",
                    "Vou devolver limitador, prioridade de disco, "
                    "válvula, registro e avisos pendentes ao "
                    "estado de antes do teste, pelo gancho, e "
                    "encerrar abrindo o log. Continuar?"):
                return
            resposta = self.comando(
                "restaurar_config", extra=self._snapshot)
            if resposta and not resposta.get("erro"):
                self.log("Configuração de antes restaurada. "
                         "Estado real: " + json.dumps(
                             resposta.get("estado"),
                             ensure_ascii=False))
            else:
                self.log("NÃO consegui restaurar pelo gancho "
                         "(Modo Foco fechado?). Confira na mão: "
                         + json.dumps(
                             self._snapshot["config_restaurar"]))
        self.encerrar()

    def encerrar(self):
        self.matar_filho()
        if self._io_proprio_original is not None:
            mf.definir_prioridade_disco(
                os.getpid(), self._io_proprio_original)
        passaram = sum(1 for _n, ok in self._resultados if ok)
        self.log(f"RESUMO: {passaram} de {len(self._resultados)} "
                 "itens PASSOU")
        for item, ok in self._resultados:
            self.log(f"  {'PASSOU' if ok else 'NÃO PASSOU'} - {item}")
        try:
            self._log_fh.close()
        except Exception:
            pass
        try:
            os.startfile(LOG_TXT)
        except Exception:
            pass
        shutil.rmtree(_PASTA_SIMULADA, ignore_errors=True)
        self.destroy()

    def fechar(self):
        if self._snapshot is not None and self._resultados:
            if messagebox.askyesno(
                    "Restaurar antes de fechar?",
                    "Restaurar a configuração de antes do teste "
                    "antes de fechar?"):
                resposta = self.comando(
                    "restaurar_config", extra=self._snapshot)
                self.log("Restauração ao fechar: "
                         + ("feita" if resposta
                            and not resposta.get("erro")
                            else "NÃO feita, confira na mão"))
        self.encerrar()


if __name__ == "__main__":
    TesteValvulaReal().mainloop()
