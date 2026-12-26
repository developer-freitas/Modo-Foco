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
tk.simpledialog = types.ModuleType("simpledialog")
sys.modules.setdefault("tkinter", tk)
sys.modules.setdefault("tkinter.messagebox", tk.messagebox)
sys.modules.setdefault("tkinter.ttk", tk.ttk)
sys.modules.setdefault("tkinter.simpledialog", tk.simpledialog)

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


class TestSilencioAtualizacao(unittest.TestCase):
    def test_sem_escolha_pergunta(self):
        self.assertFalse(mf.update_silenced({}, "1.6.0.27"))

    def test_escolha_persiste_na_mesma_versao(self):
        config = {"atualizacao_silenciada_ate": "1.6.0.27"}
        self.assertTrue(mf.update_silenced(config, "1.6.0.27"))

    def test_versao_mais_nova_volta_a_perguntar(self):
        config = {"atualizacao_silenciada_ate": "1.6.0.27"}
        self.assertFalse(mf.update_silenced(config, "1.6.1.28"))


class TestIntervaloAtualizacao(unittest.TestCase):
    def test_padrao_30(self):
        self.assertEqual(mf.update_interval_minutes({}), 30)

    def test_escolha_valida_e_invalida(self):
        self.assertEqual(mf.update_interval_minutes(
            {"intervalo_atualizacao_minutos": 5}), 5)
        self.assertEqual(mf.update_interval_minutes(
            {"intervalo_atualizacao_minutos": 7}), 7)  # personalizado
        self.assertEqual(mf.update_interval_minutes(
            {"intervalo_atualizacao_minutos": 99999}), 1440)
        self.assertEqual(mf.update_interval_minutes(
            {"intervalo_atualizacao_minutos": 0}), 1)
        self.assertEqual(mf.update_interval_minutes(
            {"intervalo_atualizacao_minutos": "abc"}), 30)

    def test_vencimento(self):
        self.assertFalse(mf.update_due(1000, 1000 + 4 * 60, 5))
        self.assertTrue(mf.update_due(1000, 1000 + 5 * 60, 5))


class TestEstimativaEDeteccao(unittest.TestCase):
    def test_ram_que_ativar_libera(self):
        groups = [{"lower": "chrome.exe", "memory": 500 * 1024 * 1024},
                  {"lower": "bf4.exe", "memory": 2000 * 1024 * 1024},
                  {"lower": "spotify.exe", "memory": 300 * 1024 * 1024}]
        self.assertEqual(mf.reclaimable_mb(groups, {"bf4.exe"}), 800)

    def test_jogo_que_acabou_de_abrir(self):
        self.assertEqual(
            mf.newly_started_games(set(), {"bf4.exe", "chrome.exe"}),
            {"bf4.exe"})
        self.assertEqual(
            mf.newly_started_games({"bf4.exe"}, {"bf4.exe"}), set())


class TestLimitador(unittest.TestCase):
    def test_desligado_fecha_qualquer_um(self):
        self.assertTrue(mf.over_ram_limit(10, 0))

    def test_so_fecha_acima_do_limite(self):
        self.assertFalse(mf.over_ram_limit(400, 500))
        self.assertTrue(mf.over_ram_limit(600, 500))

    def test_tentativas_com_limite_e_indefinido(self):
        self.assertFalse(mf.attempts_exhausted(2, 3))
        self.assertTrue(mf.attempts_exhausted(3, 3))
        self.assertFalse(mf.attempts_exhausted(999, -1))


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


class TestDependencias(unittest.TestCase):
    def test_bf4_marca_ea_e_steam(self):
        deps = mf.with_dependencies(["bf4.exe"])
        self.assertIn("eadesktop.exe", deps)
        self.assertIn("steam.exe", deps)
        self.assertIn("steamwebhelper.exe", deps)

    def test_sem_dependencia_fica_so_ele(self):
        self.assertEqual(mf.with_dependencies(["msedge.exe"]), {"msedge.exe"})


class TestFamiliaAutomatica(unittest.TestCase):
    def grupos(self):
        return [
            {"lower": "jogo.exe", "pids": [10], "parents": [20],
             "path": r"C:\Jogos\MeuJogo\jogo.exe"},
            {"lower": "launcher.exe", "pids": [20], "parents": [1],
             "path": r"C:\Outro\launcher.exe"},
            {"lower": "ajudante.exe", "pids": [30], "parents": [10],
             "path": r"C:\Outro\ajudante.exe"},
            {"lower": "vizinho.exe", "pids": [40], "parents": [1],
             "path": r"C:\Jogos\MeuJogo\vizinho.exe"},
            {"lower": "estranho.exe", "pids": [50], "parents": [1],
             "path": r"C:\Windows\System32\estranho.exe"},
        ]

    def test_descobre_pai_filho_e_mesma_pasta(self):
        familia = mf.related_apps("jogo.exe", self.grupos())
        self.assertEqual(familia,
                         {"launcher.exe", "ajudante.exe", "vizinho.exe"})


class TestPerfisPrioridade(unittest.TestCase):
    def test_formato_antigo_vira_padrao(self):
        data = mf.migrate_priority_data({"bf4.exe": "Alta"})
        self.assertEqual(data["profiles"]["Padrao"], {"bf4.exe": "Alta"})

    def test_vinculo_muitos_para_muitos(self):
        data = {"profiles": {"Jogo": {"bf4.exe": "Alta"},
                             "Chat": {"discord.exe": "Normal"},
                             "Padrao": {}},
                "links": {"Battlefield solo": ["Jogo", "Chat"],
                          "Estudo": ["Chat"]},
                "selected": "Padrao"}
        self.assertEqual(set(mf.linked_levels(data, "Battlefield solo")),
                         {"bf4.exe", "discord.exe"})
        self.assertEqual(set(mf.linked_levels(data, "Estudo")),
                         {"discord.exe"})
