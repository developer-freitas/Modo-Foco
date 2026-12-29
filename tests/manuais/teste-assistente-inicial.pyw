#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Teste do assistente inicial novo do Modo Foco.

Duplo clique para abrir. Ele mostra uma janela simulada, com as
mesmas abas do Modo Foco e o cartão do assistente dentro dela,
igual ao aplicativo de verdade, para você percorrer com calma:

  - Continuar: explica a próxima coisa da MESMA aba, um item
    por vez, até acabar a aba.
  - Pular etapa: pula a explicação da aba INTEIRA e vai para a
    próxima aba.
  - Pular assistente: encerra tudo na hora.
  - Reapresentar tudo: começa a voltinha de novo do início.
  - Simular atualização: mostra só o que é novo (vínculo de
    aplicativo, válvula de escape, núcleos e disco), como quem
    já usava a versão anterior.

Embaixo fica o registro do caminho: cada item mostrado e cada
pulo, para conferir que pular etapa saltou a aba inteira mesmo.

Nada aqui mexe nos seus perfis e configurações reais: os dados
são simulados numa pasta temporária que some ao fechar, e o
assistente mostrado usa os textos e a navegação de verdade do
modo_foco.pyw que está nesta mesma pasta. Pode apagar este
arquivo depois de testar; ele não faz parte da instalação.
"""

import importlib.util
import os
import shutil
import sys
import tempfile
import tkinter as tk
from importlib.machinery import SourceFileLoader
from tkinter import ttk

BASE = os.path.dirname(os.path.abspath(__file__))

# Dados simulados: APPDATA apontando para pasta temporaria ANTES
# de carregar o modo_foco.pyw, para nenhum perfil ou configuracao
# real ser lido como dado do teste nem escrito por ele.
_PASTA_SIMULADA = tempfile.mkdtemp(prefix="modo-foco-teste-assistente-")
os.environ["APPDATA"] = _PASTA_SIMULADA


def carregar_modo_foco():
    caminho = os.path.join(BASE, "modo_foco.pyw")
    if not os.path.exists(caminho):
        raise SystemExit(
            "Não achei o modo_foco.pyw nesta pasta. Este teste "
            "precisa ficar na mesma pasta dele.")
    spec = importlib.util.spec_from_loader(
        "modo_foco_teste_assistente",
        SourceFileLoader("modo_foco_teste_assistente", caminho))
    modulo = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(modulo)
    return modulo


mf = carregar_modo_foco()
ABAS = ("Foco", "Prioridade", "Limitador de CPU",
        "Válvula de escape", "Configurações", "Novidades", "Ajuda")


class TesteAssistente(tk.Tk):
    def __init__(self):
        super().__init__()
        self.title("Teste do assistente inicial - Modo Foco")
        self.geometry("640x720")
        self.minsize(520, 560)
        self.configure(bg="#0d1117")
        try:
            ttk.Style(self).theme_use("clam")
        except Exception:
            pass
        topo = tk.Frame(self, bg="#0d1117")
        topo.pack(fill="x", padx=12, pady=(10, 4))
        tk.Label(topo, text="TESTE DO ASSISTENTE", bg="#0d1117",
                 fg="#e6edf3",
                 font=("Segoe UI", 16, "bold")).pack(side="left")
        tk.Label(topo, text="  janela simulada, dado real intacto",
                 bg="#0d1117", fg="#8b949e",
                 font=("Segoe UI", 10)).pack(side="left")
        controles = tk.Frame(self, bg="#0d1117")
        controles.pack(fill="x", padx=12, pady=4)
        for texto, comando in (
                ("Simular instalação pura", self.instalacao_pura),
                ("Simular atualização", self.atualizacao),
                ("Reapresentar tudo", self.instalacao_pura)):
            tk.Button(controles, text=texto, command=comando,
                      bg="#21262d", fg="#e6edf3", relief="flat",
                      bd=0, padx=10, pady=5,
                      cursor="hand2").pack(side="left", padx=(0, 6))
        self.notebook = ttk.Notebook(self)
        self.notebook.pack(fill="both", expand=True, padx=8, pady=4)
        self._abas = {}
        for nome in ABAS:
            aba = tk.Frame(self.notebook, bg="#0d1117")
            tk.Label(
                aba, bg="#0d1117", fg="#8b949e", justify="left",
                font=("Segoe UI", 11),
                text=f"Aba {nome} (simulação)\n\n"
                     "No aplicativo de verdade, os controles desta "
                     "aba ficam aqui atrás do cartão, e o assistente "
                     "explica um por um.").pack(
                         anchor="w", padx=16, pady=16)
            self.notebook.add(aba, text=nome)
            self._abas[nome] = aba
        registro_frame = tk.Frame(self, bg="#0d1117")
        registro_frame.pack(fill="x", padx=8, pady=(0, 8))
        tk.Label(registro_frame, text="Caminho percorrido:",
                 bg="#0d1117", fg="#8b949e",
                 font=("Segoe UI", 9, "bold")).pack(anchor="w")
        self.registro = tk.Text(
            registro_frame, height=6, state="disabled", wrap="word",
            bg="#161b22", fg="#c9d1d9", font=("Consolas", 9),
            borderwidth=0, padx=8, pady=6)
        self.registro.pack(fill="x")
        self._painel = None
        self.protocol("WM_DELETE_WINDOW", self.fechar)
        self.after(300, self.instalacao_pura)

    def registrar(self, linha):
        self.registro.configure(state="normal")
        self.registro.insert("end", linha + "\n")
        self.registro.see("end")
        self.registro.configure(state="disabled")

    def instalacao_pura(self):
        self.registrar("--- Simulação: instalação pura "
                       "(apresenta tudo) ---")
        self.abrir(mf.etapas_assistente(None, instalacao_pura=True))

    def atualizacao(self):
        self.registrar("--- Simulação: atualização de quem já "
                       "usava a versão anterior (só o novo) ---")
        self.abrir(mf.etapas_assistente("1.13.0.0"))

    def abrir(self, etapas):
        if self._painel is not None:
            self._painel.destroy()
            self._painel = None
        if not etapas:
            self.registrar("Nada novo para apresentar.")
            return
        fundo = "#161b22"
        painel = tk.Frame(self, bg=fundo, bd=0,
                          highlightthickness=2,
                          highlightbackground="#58a6ff",
                          highlightcolor="#58a6ff")
        self._painel = painel
        painel.place(relx=0.5, rely=0.985, anchor="s",
                     relwidth=0.9)
        painel.lift()
        estado = {"indice": 0, "encerrado": False}
        passo_var = tk.StringVar(value="")
        titulo_var = tk.StringVar(value="")
        texto_var = tk.StringVar(value="")
        pontos_var = tk.StringVar(value="")
        saudacao = ("Que bom te ver por aqui!"
                    if etapas[0].get("chave") == "bem_vindo"
                    else "Olha o que chegou de novo!")
        topo = tk.Frame(painel, bg=fundo)
        topo.pack(fill="x", padx=18, pady=(12, 0))
        tk.Label(topo, text=saudacao, bg=fundo, fg="#58a6ff",
                 font=("Segoe UI", 10, "bold")).pack(side="left")
        tk.Label(topo, textvariable=pontos_var, bg=fundo,
                 fg="#58a6ff",
                 font=("Segoe UI", 9)).pack(side="left",
                                              padx=(12, 0))
        tk.Label(topo, textvariable=passo_var, bg=fundo,
                 fg="#8b949e",
                 font=("Segoe UI", 9)).pack(side="right")
        tk.Label(painel, textvariable=titulo_var, bg=fundo,
                 fg="#e6edf3", justify="left",
                 font=("Segoe UI", 14, "bold")).pack(
                     anchor="w", padx=18, pady=(4, 0))
        corpo = tk.Label(painel, textvariable=texto_var, bg=fundo,
                         fg="#c9d1d9", justify="left",
                         wraplength=420, font=("Segoe UI", 10))
        corpo.pack(anchor="w", fill="x", padx=18, pady=(3, 0))

        def ajustar_texto(event=None):
            largura = painel.winfo_width()
            if largura > 80:
                corpo.configure(wraplength=largura - 36)

        painel.bind("<Configure>", ajustar_texto)

        def mostrar():
            etapa = etapas[estado["indice"]]
            posicao, total_aba = mf.posicao_na_aba_assistente(
                etapas, estado["indice"])
            passo_var.set(f"Aba {etapa['aba']} · item {posicao} "
                          f"de {total_aba} nesta aba")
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
            aba = self._abas.get(etapa["aba"])
            if aba is not None:
                self.notebook.select(aba)
            painel.lift()
            ajustar_texto()
            continuar.configure(
                text="Concluir"
                if estado["indice"] == len(etapas) - 1
                else "Continuar")
            self.registrar(
                f"Mostrou: aba {etapa['aba']}, item {posicao}/"
                f"{total_aba} - {etapa['titulo']}")

        def encerrar(motivo):
            if estado["encerrado"]:
                return
            estado["encerrado"] = True
            self.registrar(f"Assistente encerrado: {motivo}. "
                           "Use Reapresentar tudo para rever.")
            painel.destroy()
            if self._painel is painel:
                self._painel = None

        def avancar():
            destino = mf.proximo_item_assistente(
                etapas, estado["indice"])
            if destino is None:
                encerrar("chegou ao fim, Concluir")
            else:
                estado["indice"] = destino
                mostrar()

        def pular_aba():
            aba_atual = etapas[estado["indice"]]["aba"]
            destino = mf.pular_aba_assistente(
                etapas, estado["indice"])
            if destino is None:
                self.registrar(
                    f"Pular etapa na última aba ({aba_atual}): "
                    "encerra.")
                encerrar("pular etapa na última aba")
            else:
                self.registrar(
                    f"Pular etapa: saltou o resto da aba "
                    f"{aba_atual} inteira, foi para "
                    f"{etapas[destino]['aba']}.")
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
                font=("Segoe UI", 10,
                      "bold" if destaque else "normal"),
                relief="flat", bd=0, padx=12, pady=6,
                cursor="hand2")

        botao("Pular assistente",
              lambda: encerrar("Pular assistente")).pack(
                  side="left", padx=(0, 6))
        botao("Pular etapa", pular_aba).pack(side="left", padx=6)
        continuar = botao("Continuar", avancar, destaque=True)
        continuar.pack(side="right", padx=(6, 0))
        painel.bind("<Escape>",
                    lambda _e: encerrar("Esc, igual Pular "
                                        "assistente"))
        mostrar()
        continuar.focus_set()

    def fechar(self):
        shutil.rmtree(_PASTA_SIMULADA, ignore_errors=True)
        self.destroy()


if __name__ == "__main__":
    TesteAssistente().mainloop()
