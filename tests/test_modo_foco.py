"""Testes automatizados do Modo Foco.

Rodam sem Windows e sem abrir janela: importam o modo_foco.pyw com o
tkinter fingido e testam as regras que nao podem quebrar.

    python -m unittest discover -s tests -v
"""
import importlib.util
import os
import sys
import types
import unittest

# tkinter fingido: o teste nao abre janela nenhuma.
tk = types.ModuleType("tkinter")
tk.Tk = object
tk.Toplevel = object
tk.StringVar = object
tk.BooleanVar = object
tk.messagebox = types.ModuleType("messagebox")
tk.ttk = types.ModuleType("ttk")
sys.modules.setdefault("tkinter", tk)
sys.modules.setdefault("tkinter.messagebox", tk.messagebox)
sys.modules.setdefault("tkinter.ttk", tk.ttk)

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
from importlib.machinery import SourceFileLoader
spec = importlib.util.spec_from_loader(
    "modo_foco",
    SourceFileLoader("modo_foco", os.path.join(ROOT, "modo_foco.pyw")))
mf = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mf)


def proc(name, pid=999999, memory=100, path="C:/apps/" + "x.exe"):
    return {"pid": pid, "name": name, "lower": name.lower(),
            "path": path, "memory": memory}


class TestListaFechada(unittest.TestCase):
    """A regra de ouro: so fecha aplicativo conhecido."""

    def test_aplicativo_conhecido_fecha(self):
        self.assertTrue(mf.is_closeable(proc("chrome.exe")))
        self.assertTrue(mf.is_closeable(proc("Code.exe")))
        self.assertTrue(mf.is_closeable(proc("muse.exe")))

    def test_desconhecido_nunca_fecha(self):
        # Servico Acer, licenca, driver, ferramenta de fabrica:
        # o susto de 25/12 nao pode voltar.
        for name in ("AcerSysHardwareService.exe", "CodeMeter.exe",
                     "qualquercoisa.exe", "node.exe", "cmd.exe"):
            self.assertFalse(mf.is_closeable(proc(name)), name)

    def test_protegido_nunca_fecha(self):
        for name in ("explorer.exe", "svchost.exe", "dwm.exe",
                     "audiodg.exe", "MsMpEng.exe", "pythonw.exe"):
            self.assertFalse(mf.is_closeable(proc(name)), name)

    def test_listas_nao_se_cruzam(self):
        self.assertEqual(mf.CLOSEABLE & mf.PROTECTED, set())

    def test_que_reabrem_sozinhos_fora_da_lista(self):
        # Saíram na 1.5.2: o Windows reabre, fechar era trabalho a toa.
        for name in ("textinputhost.exe", "msedgewebview2.exe",
                     "searchprotocolhost.exe", "searchfilterhost.exe"):
            self.assertNotIn(name, mf.CLOSEABLE)

    def test_nao_fecha_a_si_mesmo(self):
        self.assertFalse(mf.is_closeable(proc("chrome.exe", pid=os.getpid())))

    def test_perfis_padrao_so_com_conhecidos(self):
        for profile, apps in mf.DEFAULT_PROFILES.items():
            for app in apps:
                self.assertIn(app, mf.CLOSEABLE, f"{profile}: {app}")


class TestAgrupamento(unittest.TestCase):
    def test_soma_memoria_e_processos(self):
        groups = mf.group_apps(
            [proc("chrome.exe", pid=1, memory=300),
             proc("chrome.exe", pid=2, memory=200),
             proc("Code.exe", pid=3, memory=100)],
            windows={2: [123]})
        self.assertEqual([g["lower"] for g in groups],
                         ["chrome.exe", "code.exe"])  # maior memoria primeiro
        chrome = groups[0]
        self.assertEqual(chrome["memory"], 500)
        self.assertEqual(chrome["pids"], [1, 2])
        self.assertTrue(chrome["has_window"])
        self.assertFalse(groups[1]["has_window"])

    def test_desconhecido_e_protegido_fora_do_grupo(self):
        groups = mf.group_apps(
            [proc("explorer.exe", pid=1), proc("misterio.exe", pid=2),
             proc("spotify.exe", pid=3)],
            windows={})
        self.assertEqual([g["lower"] for g in groups], ["spotify.exe"])

    def test_caminho_vazio_completa_do_proximo(self):
        groups = mf.group_apps(
            [proc("chrome.exe", pid=1, path=""),
             proc("chrome.exe", pid=2, path="C:/chrome.exe")],
            windows={})
        self.assertEqual(groups[0]["path"], "C:/chrome.exe")


class TestVersao(unittest.TestCase):
    def test_compara_os_quatro_numeros(self):
        self.assertEqual(mf.version_parts("v1.5.2.25"), (1, 5, 2, 25))
        self.assertGreater(mf.version_parts("1.5.2.25"),
                           mf.version_parts("1.5.2.24"))
        self.assertGreater(mf.version_parts("1.5.3.0"),
                           mf.version_parts("1.5.2.99"))
        self.assertLess(mf.version_parts("1.4.9.99"),
                        mf.version_parts("1.5.0.0"))

    def test_versao_atual_tem_quatro_numeros(self):
        self.assertEqual(len(mf.version_parts(mf.VERSION)), 4)


class TestPrioridade(unittest.TestCase):
    def test_niveis_iguais_ao_gerenciador_de_tarefas(self):
        self.assertEqual(mf.PRIORITY_LEVELS, {
            "Tempo real": 0x00000100,
            "Alta": 0x00000080,
            "Acima do normal": 0x00008000,
            "Normal": 0x00000020,
            "Abaixo do normal": 0x00004000,
            "Baixa": 0x00000040,
        })


if __name__ == "__main__":
    unittest.main()
