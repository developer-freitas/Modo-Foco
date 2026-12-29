"""Testes automatizados do Modo Foco.

Rodam sem Windows e sem abrir janela: importam o modo_foco.pyw com o
tkinter fingido e testam as regras que nao podem quebrar.

    python -m unittest discover -s tests -v
"""
import importlib.util
import json
import os
import pathlib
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


def proc(name, pid=999999, memory=100, path="C:/apps/" + "x.exe",
         parent=0, session=1, is_system=False, command_line=""):
    return {"pid": pid, "name": name, "lower": name.lower(),
            "path": path, "memory": memory, "parent": parent,
            "session": session, "is_system": is_system,
            "command_line": command_line}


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
    def test_desligado_nao_fecha_ninguem_de_novo(self):
        # Sem a opcao de numero maximo, a memoria e o
        # liga/desliga: desligada, ninguem e fechado de novo.
        self.assertFalse(mf.over_ram_limit(10, 0))
        self.assertFalse(mf.over_ram_limit(99999, 0))
        self.assertFalse(mf.over_ram_limit(99999, None))
        self.assertFalse(mf.over_ram_limit(99999, "quebrado"))

    def test_so_fecha_acima_do_limite(self):
        self.assertFalse(mf.over_ram_limit(400, 500))
        self.assertFalse(mf.over_ram_limit(500, 500))
        self.assertTrue(mf.over_ram_limit(600, 500))

    def test_migrar_config_sem_numero_maximo(self):
        # Padrao antigo (maximo desligado): comportamento igual,
        # memoria desliga junto e a chave antiga sai.
        migrada = mf.migrar_config(
            {"limite_fechamentos": 0, "limitador_ram_mb": 500,
             "outra": 1})
        self.assertEqual(migrada, {"limitador_ram_mb": 0,
                                   "outra": 1})
        # Tinha numero/Indefinidamente: continua fechando acima
        # da memoria escolhida.
        self.assertEqual(
            mf.migrar_config({"limite_fechamentos": -1,
                              "limitador_ram_mb": 500}),
            {"limitador_ram_mb": 500})
        # Memoria desligada ali era "qualquer tamanho": vira 1 MB.
        self.assertEqual(
            mf.migrar_config({"limite_fechamentos": 5,
                              "limitador_ram_mb": 0}),
            {"limitador_ram_mb": 1})
        # Config nova, sem a chave antiga: intocada. Quebrada: {}.
        self.assertEqual(mf.migrar_config({"limitador_ram_mb": 250}),
                         {"limitador_ram_mb": 250})
        self.assertEqual(mf.migrar_config(None), {})
        self.assertEqual(
            mf.migrar_config({"limite_fechamentos": "x",
                              "limitador_ram_mb": 500}),
            {"limitador_ram_mb": 0})

    def test_ajudante_travado_com_pai_marcado(self):
        groups = [{"lower": n} for n in (
            "bf4.exe", "steam.exe", "steamwebhelper.exe",
            "chrome.exe")]
        # Pai marcado: ajudante direto e o ajudante dele travam;
        # o pai e quem nao tem relacao ficam livres.
        self.assertEqual(
            mf.ajudantes_travados(groups, {"bf4.exe"}),
            {"steam.exe", "steamwebhelper.exe"})
        # So o ajudante marcado: nada trava, ele desmarca livre.
        self.assertEqual(
            mf.ajudantes_travados(groups, {"steamwebhelper.exe"}),
            set())
        # Steam marcado: webhelper trava, steam continua livre
        # para desmarcar e soltar os dois.
        self.assertEqual(
            mf.ajudantes_travados(groups, {"steam.exe"}),
            {"steamwebhelper.exe"})
        # WebView2 de dono marcado trava junto.
        groups.append({"lower": "webview2:discord.exe",
                       "is_webview": True, "orphan": False,
                       "owner": "discord.exe"})
        groups.append({"lower": "discord.exe"})
        self.assertIn("webview2:discord.exe",
                      mf.ajudantes_travados(groups, {"discord.exe"}))
        self.assertEqual(mf.ajudantes_travados(groups, set()), set())

    def test_desativar_ao_fechar_qualquer_vinculado(self):
        vinculos = {"jogo-novo.exe": "Battlefield solo",
                    "code.exe": "Estudo",
                    "bf4.exe": "Battlefield solo"}
        # Qualquer vinculado ao perfil em uso, nao so jogo
        # conhecido; vinculado a outro perfil nao desativa.
        self.assertEqual(
            mf.aplicativos_para_desativar_ao_fechar(
                vinculos, "Battlefield solo"),
            {"jogo-novo.exe", "bf4.exe"})
        # Aplicativo da oferta aceita entra mesmo com outro
        # perfil escolhido na oferta.
        self.assertEqual(
            mf.aplicativos_para_desativar_ao_fechar(
                vinculos, "Estudo", "jogo-novo.exe"),
            {"code.exe", "jogo-novo.exe"})
        self.assertEqual(
            mf.aplicativos_para_desativar_ao_fechar({}, "Estudo"),
            set())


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


class TestWebView2PorDono(unittest.TestCase):
    def cenario(self):
        return [
            proc("muse.exe", pid=10, memory=200),
            proc("msedgewebview2.exe", pid=11, memory=300, parent=10),
            proc("msedgewebview2.exe", pid=12, memory=100, parent=11),
            proc("ms-teams.exe", pid=20, memory=200),
            proc("msedgewebview2.exe", pid=21, memory=50, parent=20),
        ]

    def test_agrupa_pelo_dono_e_soma_memoria(self):
        groups = {g["lower"]: g for g in mf.webview_groups(self.cenario())}
        muse = groups["webview2:muse.exe"]
        self.assertEqual(muse["name"], "WebView2 do Muse")
        self.assertEqual(muse["memory"], 400)
        self.assertEqual(sorted(muse["pids"]), [11, 12])
        self.assertFalse(muse["orphan"])
        self.assertEqual(groups["webview2:ms-teams.exe"]["name"],
                         "WebView2 do Teams")

    def test_orfao_sem_pai_vivo(self):
        groups = mf.webview_groups([
            proc("msedgewebview2.exe", pid=11, parent=999)])
        self.assertEqual(len(groups), 1)
        self.assertTrue(groups[0]["orphan"])

    def test_dono_protegido_ou_desconhecido_nao_aparece(self):
        for pai in ("explorer.exe", "widgetboard.exe", "misterio.exe"):
            groups = mf.webview_groups([
                proc(pai, pid=10),
                proc("msedgewebview2.exe", pid=11, parent=10)])
            self.assertEqual(groups, [], pai)

    def test_chrome_nao_tem_webview2(self):
        groups = mf.webview_groups([
            proc("chrome.exe", pid=10),
            proc("msedgewebview2.exe", pid=11, parent=10)])
        self.assertEqual(groups, [])

    def test_dono_declarado_na_linha_de_comando(self):
        groups = mf.webview_groups([
            proc("muse.exe", pid=10),
            proc("ajudante.exe", pid=15, parent=10),
            proc("msedgewebview2.exe", pid=11, parent=15,
                 command_line="msedgewebview2.exe "
                              "--webview-exe-name=muse.exe "
                              "--user-data-dir=C:\\Dados\\Muse")])
        self.assertEqual([g["owner"] for g in groups], ["muse.exe"])

    def test_conflito_entre_pai_e_declarado_nao_aparece(self):
        groups = mf.webview_groups([
            proc("muse.exe", pid=10),
            proc("ms-teams.exe", pid=20),
            proc("msedgewebview2.exe", pid=11, parent=10,
                 command_line="--webview-exe-name=ms-teams.exe")])
        self.assertEqual(groups, [])

    def test_pasta_de_dados_confirma_dono_rodando(self):
        groups = mf.webview_groups([
            proc("notion.exe", pid=10),
            proc("ajudante.exe", pid=15),
            proc("msedgewebview2.exe", pid=11, parent=15,
                 command_line='--user-data-dir="C:\\Users\\x\\AppData\\'
                              'Roaming\\Notion\\EBWebView"')])
        self.assertEqual([g["owner"] for g in groups], ["notion.exe"])

    def test_sem_cadeia_transitiva_entre_donos(self):
        groups = mf.webview_groups(self.cenario())
        allowed = mf.expand_webview_allowed({"muse.exe"}, groups)
        self.assertIn("webview2:muse.exe", allowed)
        self.assertNotIn("ms-teams.exe", allowed)
        self.assertNotIn("webview2:ms-teams.exe", allowed)
        # Filho puxa so o proprio pai.
        allowed = mf.expand_webview_allowed(
            {"webview2:ms-teams.exe"}, groups)
        self.assertIn("ms-teams.exe", allowed)
        self.assertNotIn("muse.exe", allowed)

    def test_entra_na_lista_geral_pelo_dono(self):
        groups = mf.group_apps(self.cenario(), windows={})
        lowers = {g["lower"] for g in groups}
        self.assertIn("webview2:muse.exe", lowers)
        self.assertNotIn("msedgewebview2.exe", lowers)


class TestLimitadorCpu(unittest.TestCase):
    def test_teto_por_nucleo(self):
        self.assertEqual(mf.cpu_cap_percent(8, 1.0), 12.5)
        self.assertEqual(mf.cpu_cap_percent(8, 0.5), 6.25)
        self.assertEqual(mf.cpu_cap_percent(8, 2.0), 25.0)
        self.assertEqual(mf.cpu_rate_value(12.5), 1250)
        self.assertEqual(mf.cpu_rate_value(100), 10000)

    def test_quem_pode_e_quem_nunca(self):
        allowed = {"bf4.exe"}
        base = dict(path=r"C:\Apps\coisa.exe")
        self.assertTrue(mf.pode_limitar(
            proc("coisa.exe", pid=50, **base), allowed))
        self.assertTrue(mf.pode_limitar(
            proc("discord.exe", pid=51, **base), allowed))
        casos = [
            proc("svchost.exe", pid=52, **base),               # protegido
            proc("coisa.exe", pid=53, session=0, **base),      # sessao 0
            proc("coisa.exe", pid=54, session=None, **base),   # duvida
            proc("coisa.exe", pid=55, is_system=True, **base),  # SYSTEM
            proc("coisa.exe", pid=56, is_system=None, **base),  # duvida
            proc("coisa.exe", pid=57,
                 path=r"C:\Windows\System32\coisa.exe"),       # Windows
            proc("coisa.exe", pid=58, path=""),                # sem caminho
            proc("bf4.exe", pid=59, **base),                   # no perfil
            proc("msedgewebview2.exe", pid=60, **base),        # nunca solto
        ]
        for caso in casos:
            self.assertFalse(mf.pode_limitar(caso, allowed), caso["name"])
        filho_servico = proc("coisa.exe", pid=61, parent=2, **base)
        by_pid = {2: proc("services.exe", pid=2)}
        self.assertFalse(mf.pode_limitar(filho_servico, allowed, by_pid))
        filho_perfil = proc("ajudante.exe", pid=62, parent=59, **base)
        by_pid = {59: proc("bf4.exe", pid=59)}
        self.assertFalse(mf.pode_limitar(filho_perfil, allowed, by_pid))

    def test_familia_conhecida_soma_filhos_e_webview(self):
        processes = [
            proc("discord.exe", pid=10, path=r"C:\Apps\discord.exe"),
            proc("discord.exe", pid=11, parent=10,
                 path=r"C:\Apps\discord.exe"),
            proc("ajudante.exe", pid=12, parent=10,
                 path=r"C:\Apps\ajudante.exe"),
            proc("msedgewebview2.exe", pid=13, parent=10,
                 path=r"C:\Apps\msedgewebview2.exe"),
        ]
        key, _name, pids = mf.cpu_family(processes[0], processes, set())
        self.assertEqual(key, "discord.exe")
        self.assertEqual(pids, [10, 11, 12, 13])
        # Filho desconhecido soma na familia do pai conhecido.
        key, _name, pids = mf.cpu_family(processes[2], processes, set())
        self.assertEqual(key, "discord.exe")
        self.assertEqual(pids, [10, 11, 12, 13])

    def test_familia_desconhecida_pela_raiz(self):
        processes = [
            proc("explorer.exe", pid=1, path=r"C:\Windows\explorer.exe"),
            proc("coisa.exe", pid=10, parent=1,
                 path=r"C:\Apps\coisa.exe"),
            proc("ajudante.exe", pid=11, parent=10,
                 path=r"C:\Apps\ajudante.exe"),
        ]
        key, name, pids = mf.cpu_family(processes[2], processes, set())
        # Desconhecido leva o pid no nome: instancia se distingue.
        self.assertEqual((key, name, pids),
                         ("pid:10", "coisa.exe (cópia 10)", [10, 11]))

    def test_dez_instancias_mesmo_nome_dez_familias(self):
        # Log real de 2026-12-28: dez node.exe filhos do mesmo
        # lancador viraram UMA familia e dividiram um teto de
        # 6,2% (depois somado 6,72% contra 62% esperados).
        # Desconhecido e por arvore, nunca pelo nome nem pelo pai
        # comum: dez instancias, dez familias, dez tetos.
        processes = [proc("pyw.exe", pid=1,
                          path=r"C:\Python\pyw.exe")]
        for i in range(10):
            processes.append(proc(
                "node.exe", pid=100 + i, parent=1,
                path=r"C:\Program Files\nodejs\node.exe"))
        familias = {}
        for node in processes[1:]:
            key, name, pids = mf.cpu_family(node, processes, set())
            familias[key] = (name, pids)
            self.assertEqual(pids, [node["pid"]])
            self.assertEqual(
                name, f"node.exe (cópia {node['pid']})")
        self.assertEqual(len(familias), 10)
        # O lancador pyw.exe e protegido, igual ao pythonw.exe:
        # nunca e limitado nem vira a familia do que lancou.
        self.assertIn("pyw.exe", mf.PROTECTED)
        self.assertIsNone(mf.cpu_family(processes[0], processes,
                                        set()))
        # Supervisor desconhecido tambem nao junta os filhos:
        # cada instancia continua familia propria, e o supervisor
        # e a familia dele, sem os filhos dentro.
        processes[0] = proc("supervisor.exe", pid=1,
                            path=r"C:\Apps\supervisor.exe")
        chaves = {mf.cpu_family(node, processes, set())[0]
                  for node in processes[1:]}
        self.assertEqual(len(chaves), 10)
        key, _name, pids = mf.cpu_family(processes[0], processes,
                                         set())
        self.assertEqual((key, pids), ("pid:1", [1]))

    def test_mesmo_nome_pai_filho_soma_na_arvore(self):
        # Filho com o mesmo nome do pai e o mesmo aplicativo:
        # soma na arvore da raiz, nao vira teto separado.
        processes = [
            proc("coisa.exe", pid=10, path=r"C:\Apps\coisa.exe"),
            proc("coisa.exe", pid=11, parent=10,
                 path=r"C:\Apps\coisa.exe"),
            proc("coisa.exe", pid=12, parent=10,
                 path=r"C:\Apps\coisa.exe"),
        ]
        for filho in processes[1:]:
            key, name, pids = mf.cpu_family(filho, processes, set())
            self.assertEqual((key, name, pids),
                             ("pid:10", "coisa.exe (cópia 10)",
                              [10, 11, 12]))

    def test_instancias_distintas_no_historico_e_desistido(self):
        # Historico e lista distinguem instancias pelo pid; o
        # renasce desiste pelo nome base, pid novo incluido.
        historico = mf.HistoricoLimitadosCpu()
        historico.registrar_limitado(
            "node.exe (cópia 100)", [100], 25.0, 6.2, agora=1000.0)
        historico.registrar_limitado(
            "node.exe (cópia 101)", [101], 24.0, 6.2, agora=1000.0)
        self.assertEqual(len(historico), 2)
        historico.atualizar(
            {"node.exe (cópia 100)": ("node.exe (cópia 100)", [100],
                                    6.1)},
            limitados=("node.exe (cópia 100)",))
        linhas = mf.linhas_status_cpu(
            {}, historico=historico.snapshot())
        self.assertEqual(len(linhas), 2)
        self.assertTrue(any("cópia 100" in linha
                            and "limitado agora" in linha
                            for linha in linhas))
        self.assertTrue(any("cópia 101" in linha
                            and "fechado" in linha
                            for linha in linhas))
        # Nome base desistido barra instancia nova com pid novo.
        familias = {"pid:200": ("node.exe (cópia 200)", [200], 25.0)}
        status, para = mf.status_cpu_ciclo(
            familias, {}, 6.2, mf.GatilhoCpu(6.2, 0), agora=0,
            desistidos={"node.exe"})
        self.assertEqual(para, [])
        self.assertIn("desistiu", status["pid:200"]["motivo"])
        self.assertEqual(mf.nome_base_cpu("node.exe (cópia 200)"),
                         "node.exe")

    def test_gatilho_de_tres_segundos(self):
        gatilho = mf.GatilhoCpu(12.5, segundos=3)
        self.assertFalse(gatilho.update("a", 30, 0))
        self.assertFalse(gatilho.update("a", 30, 2))
        self.assertTrue(gatilho.update("a", 30, 3))
        # Colado no teto e o limite segurando: continua limitado.
        self.assertTrue(gatilho.update("a", 12.5, 10))
        # Acalmou de verdade: sai depois do tempo do gatilho.
        self.assertTrue(gatilho.update("a", 2, 11))
        self.assertFalse(gatilho.update("a", 2, 14))
        # Acalmar antes do gatilho zera a contagem.
        self.assertFalse(gatilho.update("b", 30, 0))
        self.assertFalse(gatilho.update("b", 1, 1))
        self.assertFalse(gatilho.update("b", 30, 2))
        self.assertFalse(gatilho.update("b", 30, 4))
        self.assertTrue(gatilho.update("b", 30, 5))

    def test_motivo_de_nao_limitar(self):
        # Cada camada que exclui diz o motivo: lista vazia com
        # processo abusando na tela nunca mais.
        allowed = {"chrome.exe", "code.exe"}
        base = dict(path=r"C:\Apps\bf4.exe")
        self.assertIsNone(mf.motivo_nao_limitar(
            proc("bf4.exe", pid=70, **base), allowed))
        self.assertEqual(mf.motivo_nao_limitar(
            proc("bf4.exe", pid=71, **base), {"bf4.exe"}),
            "está no perfil, pode rodar")
        self.assertIn("protegido", mf.motivo_nao_limitar(
            proc("svchost.exe", pid=72, **base), allowed))
        self.assertIn("parte interna do Windows", mf.motivo_nao_limitar(
            proc("bf4.exe", pid=73, session=0, **base), allowed))
        self.assertIn("parte interna do Windows", mf.motivo_nao_limitar(
            proc("bf4.exe", pid=74, is_system=True, **base), allowed))
        self.assertIn("não deu para confirmar", mf.motivo_nao_limitar(
            proc("bf4.exe", pid=75, is_system=None, **base), allowed))
        self.assertIn("não deu para confirmar", mf.motivo_nao_limitar(
            proc("bf4.exe", pid=76, path=""), allowed))
        filho = proc("bf4.exe", pid=77, parent=78, **base)
        by_pid = {78: proc("chrome.exe", pid=78)}
        self.assertEqual(mf.motivo_nao_limitar(filho, allowed, by_pid),
                         "ajudante de aplicativo do perfil, pode rodar")

    def test_ciclo_mostra_quem_esta_acima_e_por_que_nao_limitou(self):
        # Cenario do print: BF4 a 26,9%, teto 6,25%, gatilho 1s,
        # perfil sem ele. Primeiro ciclo: aguardando gatilho, mas
        # VISIVEL. Segundo: entra para limitar.
        gatilho = mf.GatilhoCpu(6.25, segundos=1)
        familias = {"bf4.exe": ("bf4.exe", [6176], 26.9)}
        status, para = mf.status_cpu_ciclo(
            familias, {}, 6.25, gatilho, agora=100.0)
        self.assertEqual(para, [])
        self.assertIn("esperando o tempo escolhido",
                      status["bf4.exe"]["motivo"])
        status, para = mf.status_cpu_ciclo(
            familias, {}, 6.25, gatilho, agora=101.1)
        self.assertEqual(para, ["bf4.exe"])
        self.assertEqual(status["bf4.exe"]["motivo"], "")
        # Excluido acima do teto aparece com o motivo; abaixo, nao.
        excluidos = {
            "fora:bf4.exe": ("bf4.exe", [6176], 26.9,
                             "está no perfil, pode rodar"),
            "fora:coisa.exe": ("coisa.exe", [80], 2.0, "protegido"),
        }
        status, para = mf.status_cpu_ciclo(
            {}, excluidos, 6.25, mf.GatilhoCpu(6.25, 1), agora=0)
        self.assertEqual(para, [])
        self.assertEqual(status["fora:bf4.exe"]["motivo"],
                         "está no perfil, pode rodar")
        self.assertNotIn("fora:coisa.exe", status)

    def test_lista_ao_vivo_nao_mente(self):
        self.assertIn("Foco desativado", mf.linhas_status_cpu(
            {}, foco_ativo=False)[0])
        self.assertIn("Limitador desligado", mf.linhas_status_cpu(
            {}, limitador_ligado=False)[0])
        self.assertIn("encontrou um erro", mf.linhas_status_cpu(
            {}, erro="ValueError: x")[0])
        self.assertIn("parou de vigiar", mf.linhas_status_cpu(
            {}, idade_heartbeat=30)[0])
        self.assertIn("ninguém acima do limite",
                      mf.linhas_status_cpu({})[0])
        linhas = mf.linhas_status_cpu({
            "bf4.exe": {"name": "bf4.exe", "uso": 26.9, "teto": 6.25,
                        "processos": 1, "motivo": "está no perfil, pode rodar"}})
        self.assertIn("26.9%", linhas[0])
        self.assertIn("está no perfil", linhas[0])

    def test_historico_limitado_fica_apos_acalmar_e_fechar(self):
        historico = mf.HistoricoLimitadosCpu()
        historico.registrar_limitado(
            "bf4.exe", [6176], 26.9, 6.25, agora=1000.0)
        # Acalmou e saiu do teto: continua na lista, com uso atual.
        historico.atualizar(
            {"bf4.exe": ("bf4.exe", [6176], 2.0)}, limitados=())
        linhas = mf.linhas_status_cpu(
            {}, historico=historico.snapshot())
        self.assertEqual(len(linhas), 1)
        self.assertIn("já limitado nesta ativação", linhas[0])
        self.assertIn("usando 2.0% agora", linhas[0])
        self.assertIn("pico 26.9%", linhas[0])
        self.assertIn("desde", linhas[0])
        self.assertNotIn("ninguém acima do limite", linhas[0])
        # Fechou: continua listado como fechado, sem sumir.
        historico.atualizar({}, limitados=())
        linhas = mf.linhas_status_cpu(
            {}, historico=historico.snapshot())
        self.assertIn("já limitado nesta ativação; fechado",
                      linhas[0])
        self.assertIn("pico 26.9%", linhas[0])

    def test_historico_estado_atual_e_sem_duplicar_status(self):
        historico = mf.HistoricoLimitadosCpu()
        historico.registrar_limitado(
            "coisa.exe", [10, 11], 30.0, 12.5, agora=1000.0)
        historico.atualizar(
            {"coisa.exe": ("coisa.exe", [10, 11], 12.4)},
            limitados=("coisa.exe",))
        # Status atual ja mostra limitado: historico nao duplica.
        linhas = mf.linhas_status_cpu(
            {"coisa.exe": {"name": "coisa.exe", "uso": 12.4,
                           "teto": 12.5, "processos": 2,
                           "motivo": ""}},
            historico=historico.snapshot())
        self.assertEqual(len(linhas), 1)
        self.assertIn("limitado", linhas[0])
        # Sem status (ex.: erro de ciclo), historico mostra estado.
        linhas = mf.linhas_status_cpu(
            {}, erro="ValueError: x",
            historico=historico.snapshot())
        self.assertIn("encontrou um erro", linhas[0])
        self.assertIn("limitado agora", linhas[1])
        self.assertIn("usando 12.4%", linhas[1])
        # Voltou acima com motivo: motivo aparece, sem duplicar.
        historico.atualizar(
            {"coisa.exe": ("coisa.exe", [10], 40.0)},
            limitados=())
        linhas = mf.linhas_status_cpu(
            {"coisa.exe": {"name": "coisa.exe", "uso": 40.0,
                           "teto": 12.5, "processos": 1,
                           "motivo": "acima do limite, esperando o "
                                     "tempo escolhido para limitar"}},
            historico=historico.snapshot())
        self.assertEqual(len(linhas), 1)
        self.assertIn("esperando o tempo escolhido", linhas[0])

    def test_historico_limpa_e_foco_desativado_nao_mostra(self):
        historico = mf.HistoricoLimitadosCpu()
        historico.registrar_limitado(
            "coisa.exe", [10], 30.0, 12.5, agora=1000.0)
        # Desativar limpa a lista da ativacao.
        historico.limpar()
        self.assertEqual(len(historico), 0)
        linhas = mf.linhas_status_cpu(
            {}, historico=historico.snapshot())
        self.assertIn("Nada limitado nesta ativação", linhas[0])
        # Mesmo se sobrar snapshot velho, foco desativado nao
        # apresenta historico como se estivesse vigiando.
        historico.registrar_limitado(
            "coisa.exe", [10], 30.0, 12.5, agora=1000.0)
        linhas = mf.linhas_status_cpu(
            {}, foco_ativo=False, historico=historico.snapshot())
        self.assertEqual(len(linhas), 1)
        self.assertIn("Foco desativado", linhas[0])
        # Desligar o limitador no meio do foco mantem o historico.
        historico.marcar_inativos()
        linhas = mf.linhas_status_cpu(
            {}, limitador_ligado=False,
            historico=historico.snapshot())
        self.assertIn("Limitador desligado", linhas[0])
        self.assertIn("já limitado nesta ativação", linhas[1])

    def test_estado_para_retomar(self):
        # Reabrir com foco ativo religa com o perfil salvo; estado
        # sem perfil nao inventa protecao nem fechamento.
        self.assertEqual(
            mf.estado_para_retomar({"allowed": ["Chrome.exe",
                                                "code.exe"]}),
            {"chrome.exe", "code.exe"})
        self.assertEqual(mf.estado_para_retomar({"allowed": []}),
                         set())
        self.assertIsNone(mf.estado_para_retomar({}))
        self.assertIsNone(mf.estado_para_retomar(None))
        self.assertIsNone(mf.estado_para_retomar({"allowed": "bf4"}))

    def test_renasce_desiste_na_sessao(self):
        rastreador = mf.RastreadorRenasce(limite=3, janela_segundos=60)
        self.assertFalse(rastreador.registrar_volta("coisa.exe", 0))
        self.assertFalse(rastreador.registrar_volta("coisa.exe", 10))
        self.assertTrue(rastreador.registrar_volta("coisa.exe", 20))
        self.assertTrue(rastreador.registrar_volta("coisa.exe", 500))
        outro = mf.RastreadorRenasce(limite=3, janela_segundos=60)
        outro.registrar_volta("x.exe", 0)
        outro.registrar_volta("x.exe", 100)
        self.assertFalse(outro.registrar_volta("x.exe", 200))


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


class TestWebView2AtribuicaoReal(unittest.TestCase):
    """Casos da maquina real: ajudante no meio, nome declarado
    diferente do processo e pasta de dados da loja do Windows."""

    def test_dono_acima_do_ajudante(self):
        groups = mf.webview_groups([
            proc("ms-teams.exe", pid=10),
            proc("ajudante.exe", pid=15, parent=10),
            proc("msedgewebview2.exe", pid=11, parent=15)])
        self.assertEqual([g["owner"] for g in groups], ["ms-teams.exe"])

    def test_ajudante_abaixo_do_explorer_nao_aparece(self):
        groups = mf.webview_groups([
            proc("explorer.exe", pid=1),
            proc("ajudante.exe", pid=15, parent=1),
            proc("msedgewebview2.exe", pid=11, parent=15)])
        self.assertEqual(groups, [])

    def test_declarado_msteams_vira_ms_teams(self):
        groups = mf.webview_groups([
            proc("ms-teams.exe", pid=10),
            proc("ajudante.exe", pid=15),
            proc("msedgewebview2.exe", pid=11, parent=15,
                 command_line="--webview-exe-name=MSTeams.exe")])
        self.assertEqual([g["owner"] for g in groups], ["ms-teams.exe"])
        self.assertEqual(groups[0]["name"], "WebView2 do Teams")

    def test_pasta_da_loja_confirma_teams_e_whatsapp(self):
        groups = mf.webview_groups([
            proc("ms-teams.exe", pid=10),
            proc("ajudante.exe", pid=15),
            proc("msedgewebview2.exe", pid=11, parent=15,
                 command_line="--user-data-dir=C:\\Users\\x\\AppData\\"
                              "Local\\Packages\\MSTeams_8wekyb3d8bbwe\\"
                              "LocalCache\\Microsoft\\MSTeams\\EBWebView")])
        self.assertEqual([g["owner"] for g in groups], ["ms-teams.exe"])
        groups = mf.webview_groups([
            proc("whatsapp.root.exe", pid=10),
            proc("ajudante.exe", pid=15),
            proc("msedgewebview2.exe", pid=11, parent=15,
                 command_line="--user-data-dir=C:\\Users\\x\\AppData\\"
                              "Local\\Packages\\"
                              "5319275A.WhatsAppDesktop_cv1g1gvanyjgm\\"
                              "LocalCache\\EBWebView")])
        self.assertEqual([g["owner"] for g in groups],
                         ["whatsapp.root.exe"])

    def test_pasta_com_espaco_sem_aspas(self):
        groups = mf.webview_groups([
            proc("notion.exe", pid=10),
            proc("ajudante.exe", pid=15),
            proc("msedgewebview2.exe", pid=11, parent=15,
                 command_line="--user-data-dir=C:\\Users\\Meu Nome\\"
                              "AppData\\Roaming\\Notion\\EBWebView "
                              "--embedded-browser-webview=1")])
        self.assertEqual([g["owner"] for g in groups], ["notion.exe"])

    def test_outlook_novo_e_claude_sao_donos_conhecidos(self):
        for dono, rotulo in (("olk.exe", "WebView2 do Outlook"),
                             ("claude.exe", "WebView2 do Muse")):
            groups = mf.webview_groups([
                proc(dono, pid=10),
                proc("msedgewebview2.exe", pid=11, parent=10)])
            self.assertEqual([g["name"] for g in groups], [rotulo], dono)

    def test_conflito_pasta_contra_pai_nao_aparece(self):
        groups = mf.webview_groups([
            proc("muse.exe", pid=10),
            proc("notion.exe", pid=20),
            proc("msedgewebview2.exe", pid=11, parent=10,
                 command_line="--user-data-dir=C:\\Dados\\Notion\\EBWebView")])
        self.assertEqual(groups, [])

    def test_diagnostico_explica_o_escondido(self):
        diag = mf.webview_diagnostico([
            proc("widgetboard.exe", pid=10),
            proc("msedgewebview2.exe", pid=11, parent=10, memory=500),
            proc("ms-teams.exe", pid=20),
            proc("msedgewebview2.exe", pid=21, parent=20, memory=100)])
        por_pai = {d["parent_name"]: d for d in diag}
        self.assertFalse(por_pai["widgetboard.exe"]["visible"])
        self.assertIn("desconhecido", por_pai["widgetboard.exe"]["motivo"])
        self.assertTrue(por_pai["ms-teams.exe"]["visible"])
        self.assertEqual(por_pai["ms-teams.exe"]["owner"], "ms-teams.exe")


class TestNucleosFisicos(unittest.TestCase):
    def test_conta_relation_processor_core(self):
        import struct
        buffer = b""
        for rel, size in ((0, 48), (0, 48), (1, 32), (0, 48), (2, 24)):
            buffer += struct.pack("<II", rel, size) + b"\x00" * (size - 8)
        self.assertEqual(mf.contar_nucleos_fisicos_ex(buffer), 3)
        self.assertEqual(mf.contar_nucleos_fisicos_ex(b""), 0)
        self.assertEqual(mf.contar_nucleos_fisicos_ex(b"\x00\x00"), 0)

    def test_texto_um_nucleo_fisico_em_oito(self):
        texto = mf.texto_teto_cpu(1.0, fisicos=8, logicos=16)
        self.assertIn("12,5%", texto)
        self.assertIn("8 núcleos (partes do processador)", texto)
        self.assertNotIn("threads", texto)
        self.assertIn("6,2%", mf.texto_teto_cpu(0.5, 8, 16))
        self.assertIn("25,0%", mf.texto_teto_cpu(2.0, 8, 16))

    def test_texto_fallback_sem_deteccao(self):
        texto = mf.texto_teto_cpu(1.0, fisicos=None, logicos=16)
        self.assertIn("6,2%", texto)
        self.assertIn("Não deu para contar os núcleos", texto)


class TestTetoPersonalizado(unittest.TestCase):
    def test_parse_virgula_ponto_e_fracao(self):
        self.assertEqual(mf.parse_nucleos("0,5", 8), 0.5)
        self.assertEqual(mf.parse_nucleos("1,5", 8), 1.5)
        self.assertEqual(mf.parse_nucleos("1.5", 8), 1.5)
        self.assertEqual(mf.parse_nucleos(" 3 ", 8), 3.0)
        self.assertEqual(mf.parse_nucleos(2.5, 8), 2.5)

    def test_fora_da_faixa_corrige(self):
        # Minimo meio nucleo, maximo os nucleos fisicos da maquina.
        self.assertEqual(mf.parse_nucleos("0", 8), 0.5)
        self.assertEqual(mf.parse_nucleos("0,1", 8), 0.5)
        self.assertEqual(mf.parse_nucleos("-2", 8), 0.5)
        self.assertEqual(mf.parse_nucleos("20", 8), 8.0)
        self.assertEqual(mf.parse_nucleos("8", 8), 8.0)
        self.assertEqual(mf.clamp_nucleos(6, 4), 4.0)

    def test_texto_invalido_volta_ao_ultimo_valido(self):
        self.assertEqual(mf.parse_nucleos("abc", 8, 1.5), 1.5)
        self.assertEqual(mf.parse_nucleos("", 8, 3), 3.0)
        self.assertEqual(mf.parse_nucleos("1,2,3", 8, 2), 2.0)
        self.assertEqual(mf.parse_nucleos("nan", 8, 2), 2.0)
        self.assertEqual(mf.parse_nucleos("inf", 8, 2), 2.0)
        # Ultimo valido tambem respeita a faixa desta maquina.
        self.assertEqual(mf.parse_nucleos("abc", 4, 8), 4.0)

    def test_percentual_personalizado(self):
        self.assertEqual(mf.cpu_cap_percent(8, 3.0), 37.5)
        self.assertEqual(mf.cpu_cap_percent(8, 1.5), 18.75)
        self.assertIn("37,5%", mf.texto_teto_cpu(3.0, 8, 16))
        self.assertIn("100,0%", mf.texto_teto_cpu(8.0, 8, 16))
        self.assertEqual(mf.cpu_rate_value(
            mf.cpu_cap_percent(8, 3.0)), 3750)

    def test_formatar_nucleos(self):
        self.assertEqual(mf.formatar_nucleos(1.5), "1,5")
        self.assertEqual(mf.formatar_nucleos(3.0), "3")
        self.assertEqual(mf.formatar_nucleos(0.5), "0,5")
        self.assertEqual(mf.formatar_nucleos(8), "8")

    def test_persistencia_personalizado(self):
        config = {"limitador_cpu_opcao": "Personalizado",
                  "limitador_cpu_nucleos": 3.0,
                  "limitador_cpu_personalizado": 3.0}
        self.assertEqual(mf.nucleos_do_config(config, 8),
                         ("Personalizado", 3.0, 3.0))
        # Maquina com menos nucleos: corrige para o maximo dela.
        self.assertEqual(mf.nucleos_do_config(config, 4),
                         ("Personalizado", 3.0, 3.0))
        config["limitador_cpu_personalizado"] = 8.0
        config["limitador_cpu_nucleos"] = 8.0
        self.assertEqual(mf.nucleos_do_config(config, 4),
                         ("Personalizado", 4.0, 4.0))

    def test_persistencia_preset_e_config_antiga(self):
        config = {"limitador_cpu_opcao": "Dois núcleos",
                  "limitador_cpu_nucleos": 2.0,
                  "limitador_cpu_personalizado": 5.0}
        self.assertEqual(mf.nucleos_do_config(config, 8),
                         ("Dois núcleos", 2.0, 5.0))
        # Config antiga, sem opcao: preset casa, resto e personalizado.
        self.assertEqual(
            mf.nucleos_do_config({"limitador_cpu_nucleos": 0.5}, 8),
            ("Meio núcleo", 0.5, 0.5))
        self.assertEqual(
            mf.nucleos_do_config({"limitador_cpu_nucleos": 3.0}, 8),
            ("Personalizado", 3.0, 3.0))
        self.assertEqual(mf.nucleos_do_config({}, 8),
                         ("Um núcleo", 1.0, 1.0))
        self.assertEqual(mf.nucleos_do_config(None, 8),
                         ("Um núcleo", 1.0, 1.0))


class TestFilhosVisiveis(unittest.TestCase):
    def test_filho_direto_desconhecido_e_informacao(self):
        groups = mf.group_apps([
            proc("Muse.ChromeHost.exe", pid=10, memory=200),
            proc("ajudante-misterio.exe", pid=11, parent=10, memory=50),
            proc("conhost.exe", pid=12, parent=10, memory=10),
        ], windows={})
        self.assertEqual([g["lower"] for g in groups],
                         ["muse.chromehost.exe"])
        filhos = groups[0]["filhos"]
        self.assertEqual([f["lower"] for f in filhos],
                         ["ajudante-misterio.exe"])
        self.assertEqual(filhos[0]["memory"], 50)

    def test_steam_mostra_webhelper_e_webview_junto(self):
        processes = [
            proc("steam.exe", pid=10, memory=100, path=r"C:\Steam\steam.exe"),
            proc("steamwebhelper.exe", pid=11, parent=10, memory=400, path=r"C:\Steam\steamwebhelper.exe"),
            proc("msedgewebview2.exe", pid=12, parent=10, memory=80),
            proc("chrome.exe", pid=20, memory=900, path=r"C:\Chrome\chrome.exe"),
        ]
        groups = mf.group_apps(processes, windows={})
        junto = {g["lower"] for g in
                 mf.grupos_que_vao_junto("steam.exe", groups)}
        self.assertIn("steamwebhelper.exe", junto)
        self.assertIn("webview2:steam.exe", junto)
        self.assertNotIn("chrome.exe", junto)

    def test_webview_mostra_o_dono_junto(self):
        processes = [
            proc("ms-teams.exe", pid=10, memory=100),
            proc("msedgewebview2.exe", pid=11, parent=10, memory=80),
        ]
        groups = mf.group_apps(processes, windows={})
        junto = {g["lower"] for g in
                 mf.grupos_que_vao_junto("webview2:ms-teams.exe", groups)}
        self.assertEqual(junto, {"ms-teams.exe"})


class TestSetinhaFilhos(unittest.TestCase):
    def test_pai_com_filhos_tem_linhas_e_sem_filhos_nao(self):
        processes = [
            proc("steam.exe", pid=10, memory=100,
                 path=r"C:\Steam\steam.exe"),
            proc("steamwebhelper.exe", pid=11, parent=10, memory=400,
                 path=r"C:\Steam\steamwebhelper.exe"),
            proc("chrome.exe", pid=20, memory=900,
                 path=r"C:\Chrome\chrome.exe"),
        ]
        groups = {g["lower"]: g for g in mf.group_apps(processes, {})}
        linhas = mf.linhas_filhos(groups["steam.exe"],
                                  list(groups.values()))
        self.assertTrue(any("steamwebhelper" in linha
                            and "vai junto" in linha for linha in linhas))
        # Pai sem filhos: nenhuma linha, logo nenhuma setinha.
        self.assertEqual(mf.linhas_filhos(groups["chrome.exe"],
                                          list(groups.values())), [])


class TestValidacaoEntradas(unittest.TestCase):
    """Caixa so aceita o que faz sentido nela, nem colando."""

    def test_inteiro_so_digitos(self):
        for ok in ("", "0", "7", "30", "1440", "007"):
            self.assertTrue(mf.entrada_inteira_valida(ok), ok)
        # O exemplo do Josue: "yes" em caixa de numero nao entra.
        for ruim in ("yes", "12a", "a12", "1.5", "1,5", "-3", "+3",
                     " 3", "3 ", "3\n", "²", "٣"):
            self.assertFalse(mf.entrada_inteira_valida(ruim), ruim)

    def test_inteiro_respeita_maximo_na_digitacao(self):
        self.assertTrue(mf.entrada_inteira_valida("1440", 1440))
        self.assertFalse(mf.entrada_inteira_valida("1441", 1440))
        self.assertFalse(mf.entrada_inteira_valida("99999", 1440))
        self.assertTrue(mf.entrada_inteira_valida("30", 30))
        self.assertFalse(mf.entrada_inteira_valida("31", 30))
        self.assertTrue(mf.entrada_inteira_valida("", 30))

    def test_decimal_um_separador_so(self):
        for ok in ("", "3", "0,5", "1.5", "1,", ",5", ".5", "12,25"):
            self.assertTrue(mf.entrada_decimal_valida(ok), ok)
        for ruim in ("yes", "1,2,3", "1.2.3", "1,2.3", "-1,5", "1 5",
                     "1a", ",", ".", "1e3", "inf", "nan"):
            # "," e "." sozinhos valem enquanto digita (vira ",5").
            if ruim in (",", "."):
                self.assertTrue(mf.entrada_decimal_valida(ruim), ruim)
            else:
                self.assertFalse(mf.entrada_decimal_valida(ruim), ruim)

    def test_texto_livre_sem_controle(self):
        for ok in ("", "Battlefield + Discord", "Estudo 2",
                   "perfil do Josué", "a b"):
            self.assertTrue(mf.entrada_texto_valida(ok), ok)
        for ruim in ("a\tb", "a\nb", "a\rb", "a\x00b", "a\x7fb"):
            self.assertFalse(mf.entrada_texto_valida(ruim), repr(ruim))

    def test_colar_invalido_e_barrado_inteiro(self):
        # Colar chega como texto proposto inteiro no %P: ou entra
        # tudo valido, ou nao entra nada.
        self.assertFalse(mf.validar_entrada("inteiro", "12yes", 1440))
        self.assertFalse(mf.validar_entrada("decimal", "1,5,2"))
        self.assertFalse(mf.validar_entrada("texto", "nome\nquebrado"))
        self.assertTrue(mf.validar_entrada("inteiro", "120", 1440))
        self.assertTrue(mf.validar_entrada("decimal", "2,5"))
        self.assertTrue(mf.validar_entrada("texto", "Meu perfil"))

    def test_vazio_vale_durante_edicao(self):
        # Apagar tudo para digitar de novo nunca trava o campo;
        # o valor final e corrigido ao sair/Enter.
        for tipo in ("inteiro", "decimal", "texto"):
            self.assertTrue(mf.validar_entrada(tipo, "", 30), tipo)

    def test_tipo_desconhecido_e_erro(self):
        with self.assertRaises(ValueError):
            mf.validar_entrada("data", "01/01")

    def test_aplicar_liga_validatecommand(self):
        class FakeWidget:
            def __init__(self):
                self.funcao = None
                self.opcoes = {}

            def register(self, funcao):
                self.funcao = funcao
                return "comando"

            def configure(self, **opcoes):
                self.opcoes = opcoes

        widget = FakeWidget()
        self.assertIs(
            mf.aplicar_validacao_entrada(widget, "inteiro", 30), widget)
        self.assertEqual(widget.opcoes["validate"], "key")
        self.assertEqual(widget.opcoes["validatecommand"],
                         ("comando", "%P"))
        self.assertTrue(widget.funcao("30"))
        self.assertFalse(widget.funcao("31"))
        self.assertFalse(widget.funcao("yes"))


class TestNomeExibicao(unittest.TestCase):
    """Nome de perfil sem limite na digitacao; corte so na exibicao,
    no formato inicio + " +N", com N contando so as PALAVRAS de
    verdade fora de vista."""

    def test_curto_mostra_inteiro_sem_sufixo(self):
        for nome in ("Estudo", "Battlefield solo",
                     "Discord + Battlefield", ""):
            self.assertEqual(mf.nome_exibicao(nome, 36), nome)

    def test_exatamente_no_limite_nao_ganha_sufixo(self):
        nome = "a" * 36
        self.assertEqual(mf.nome_exibicao(nome, 36), nome)
        nome = "Discord + Battlefield + Valorant + M"
        self.assertEqual(len(nome), 36)
        self.assertEqual(mf.nome_exibicao(nome, 36), nome)

    def test_longo_mais_na_frente_conta_so_palavras(self):
        # Sinal de mais fica na frente do numero, e os "+" soltos
        # entre os nomes nao entram na contagem: cabem Discord,
        # Battlefield e App0, sobram 49 palavras de verdade.
        nome = "Discord + Battlefield + " + " + ".join(
            f"App{i}" for i in range(50))
        exibido = mf.nome_exibicao(nome, mf.NOME_PERFIL_LIMITE_FOCO)
        self.assertEqual(
            exibido, "Discord + Battlefield + App0 +49")
        self.assertLessEqual(len(exibido), mf.NOME_PERFIL_LIMITE_FOCO)
        self.assertNotIn("+100", exibido)

    def test_exemplo_do_josue_mais_cinquenta(self):
        # Com nomes longos depois, so Discord e Battlefield cabem
        # e as 50 palavras seguintes viram "+50".
        nome = "Discord + Battlefield + " + " + ".join(
            f"Aplicativo{i}" for i in range(50))
        self.assertEqual(
            mf.nome_exibicao(nome, mf.NOME_PERFIL_LIMITE_FOCO),
            "Discord + Battlefield +50")

    def test_simbolo_solto_nao_conta_como_palavra(self):
        nome = "Um + Dois + Tres + Quatro + Cinco + Seis"
        self.assertEqual(mf.nome_exibicao(nome, 27),
                         "Um + Dois + Tres +3")

    def test_regra_do_que_e_palavra(self):
        # Sinal solto, aspas, menos, letra sozinha e digito
        # sozinho nao contam.
        for trecho in ("+", "-", '"', "'", "*", "***", "a", "é",
                       "7", "*a*", "-7-", '""'):
            self.assertFalse(mf._trecho_e_palavra(trecho), trecho)
        # Tirando qualquer caractere especial, se forma palavra
        # de 2+ letras, conta. Numero de 2+ digitos conta como
        # termo; acento e letra.
        for trecho in ("Disc*rd", '"Discord"', "-Discord-", "ação",
                       "BF4", "2026", "R$50", "meu_app",
                       "bem-vindo", "d'água"):
            self.assertTrue(mf._trecho_e_palavra(trecho), trecho)

    def test_especial_no_meio_da_palavra_conta(self):
        # "Disc*rd" aparece inteiro e nao entra no +N; so a
        # palavra gigante seguinte esta oculta.
        nome = "Curto Disc*rd " + "z" * 100
        self.assertEqual(mf.nome_exibicao(nome, 36),
                         "Curto Disc*rd +1")

    def test_trecho_so_de_especiais_nao_conta(self):
        nome = 'Curto *** --- """ ' + "z" * 100
        self.assertEqual(mf.nome_exibicao(nome, 36), "Curto +1")

    def test_sem_palavra_oculta_nao_mostra_mais_zero(self):
        # So sinais e letras/digitos soltos fora de vista: o
        # sufixo e so reticencias, sem "+0" enganoso.
        nome = "Curto " + "+ - \" a b 7 " * 10
        exibido = mf.nome_exibicao(nome, 36)
        self.assertEqual(exibido, "Curto …")
        self.assertNotIn("+0", exibido)
        exibido = mf.nome_exibicao("+" * 100, 36)
        self.assertEqual(exibido, "+" * 34 + " …")
        self.assertEqual(len(exibido), 36)

    def test_uma_palavra_oculta(self):
        nome = "Curto " + "z" * 100
        self.assertEqual(mf.nome_exibicao(nome, 36), "Curto +1")

    def test_palavra_gigante_sem_espaco_corta_no_meio(self):
        exibido = mf.nome_exibicao("x" * 1500, 36)
        self.assertEqual(exibido, "x" * 33 + " +1")
        self.assertEqual(len(exibido), 36)

    def test_acento_e_unicode_contam_certo(self):
        nome = "Josué + " + " ".join(["ação"] * 30)
        exibido = mf.nome_exibicao(nome, 36)
        self.assertEqual(
            exibido, "Josué + ação ação ação ação ação +25")
        self.assertLessEqual(len(exibido), 36)

    def test_nunca_passa_do_limite(self):
        nomes = [" ".join(["palavra"] * 200), "x" * 1500,
                 "Discord + " + " + ".join(["App"] * 80),
                 "a b " * 100, "+" * 500,
                 "Curto " + "+ - \" a 7 " * 50,
                 "Disc*rd " + " ".join(["***"] * 80)]
        for limite in (mf.NOME_PERFIL_LIMITE_FOCO,
                       mf.NOME_PERFIL_LIMITE_PRIORIDADE,
                       mf.NOME_PERFIL_LIMITE_VINCULO,
                       mf.NOME_PERFIL_LIMITE_MENSAGEM):
            for nome in nomes:
                self.assertLessEqual(
                    len(mf.nome_exibicao(nome, limite)), limite)

    def test_mapa_traduz_exibido_para_nome_completo(self):
        longo = "Discord + " + " + ".join(f"App{i}" for i in range(50))
        mapa = mf.mapa_exibicao(["Estudo", longo], 36)
        self.assertEqual(mapa["Estudo"], "Estudo")
        exibido = mf.nome_exibicao(longo, 36)
        self.assertEqual(mapa[exibido], longo)

    def test_mapa_desambigua_cortes_iguais(self):
        a = "Discord + Battlefield + Valorant + Minecraft"
        b = "Discord + Battlefield + Valorant + Fortnite"
        mapa = mf.mapa_exibicao([a, b], 36)
        self.assertEqual(len(mapa), 2)
        self.assertEqual(set(mapa.values()), {a, b})
        for exibido in mapa:
            self.assertLessEqual(len(exibido), 36)
        # O segundo encolhe o inicio, mas mantem o sufixo "+1".
        self.assertTrue(any(e.endswith("+1 (2)") for e in mapa))


class TestBibliotecasCtypes(unittest.TestCase):
    """Funcao na DLL errada foi o defeito real de 2026-12-28:
    GetTokenInformation chamado na kernel32 levantava AttributeError
    e derrubava o ciclo inteiro do limitador."""

    def test_token_e_da_advapi32_nao_da_kernel32(self):
        for nome in ("OpenProcessToken", "GetTokenInformation",
                     "ConvertSidToStringSidW"):
            self.assertIn(nome, mf.FUNCOES_CTYPES["advapi32"], nome)
            self.assertNotIn(nome, mf.FUNCOES_CTYPES["kernel32"], nome)

    def test_toda_chamada_ctypes_esta_no_mapa_da_dll_certa(self):
        import ast
        caminho = os.path.join(ROOT, "modo_foco.pyw")
        with open(caminho, encoding="utf-8") as fh:
            arvore = ast.parse(fh.read())
        variaveis = {
            "kernel32": "kernel32", "advapi32": "advapi32",
            "user32": "user32", "psapi": "psapi", "ntdll": "ntdll",
            "shell32": "shell32", "version_dll": "version",
            "version": "version",
        }
        achadas = set()
        for no in ast.walk(arvore):
            if not isinstance(no, ast.Attribute):
                continue
            if isinstance(no.value, ast.Name) \
                    and no.value.id in variaveis:
                achadas.add((variaveis[no.value.id], no.attr))
        self.assertTrue(achadas)
        for dll, nome in sorted(achadas):
            self.assertIn(
                nome, mf.FUNCOES_CTYPES[dll],
                f"{nome} chamado em {dll} fora do mapa")

    def test_leitura_auxiliar_que_falha_vira_duvida(self):
        def explode(*_args):
            raise AttributeError(
                "function 'GetTokenInformation' not found")
        self.assertIsNone(
            mf.leitura_auxiliar_segura(explode, None, 123))
        self.assertEqual(
            mf.leitura_auxiliar_segura(explode, "", 123), "")
        self.assertEqual(
            mf.leitura_auxiliar_segura(lambda x: x + 1, 0, 41), 42)

    def test_conta_incerta_nao_levanta_excecao(self):
        # Advapi32 fingida sem GetTokenInformation: o erro exato do
        # print vira None (conta incerta, motivo na lista), nunca
        # excecao que derruba o ciclo do limitador.
        class KernelFalso:
            def OpenProcess(self, *_args):
                return 111

            def CloseHandle(self, *_args):
                return True

            def LocalFree(self, *_args):
                return None

        class AdvapiSemFuncao:
            def OpenProcessToken(self, _handle, _acesso, token):
                import ctypes
                ctypes.cast(
                    token, ctypes.POINTER(ctypes.c_void_p))[0] = 222
                return True

            def GetTokenInformation(self, *_args):
                raise AttributeError(
                    "function 'GetTokenInformation' not found")

        kernel_antigo, advapi_antigo = mf.kernel32, mf.advapi32
        try:
            mf.kernel32, mf.advapi32 = KernelFalso(), AdvapiSemFuncao()
            self.assertIsNone(mf.process_is_system(123))
        finally:
            mf.kernel32, mf.advapi32 = kernel_antigo, advapi_antigo

    def test_job_que_falha_vira_false_nao_excecao(self):
        class KernelExplode:
            def CreateJobObjectW(self, *_args):
                raise AttributeError("function not found")

            def SetInformationJobObject(self, *_args):
                raise AttributeError("function not found")

            def OpenProcess(self, *_args):
                raise AttributeError("function not found")

            def CloseHandle(self, *_args):
                return True

        kernel_antigo = mf.kernel32
        try:
            mf.kernel32 = KernelExplode()
            self.assertIsNone(mf.job_criar())
            self.assertFalse(mf.job_definir_teto(999, 6.25))
            self.assertFalse(mf.job_adicionar(999, 123))
            self.assertFalse(mf.terminate(123))
            self.assertFalse(mf.set_priority(123, 0x80))
        finally:
            mf.kernel32 = kernel_antigo

    def test_erro_de_um_ciclo_nao_esconde_quem_esta_limitado(self):
        linhas = mf.linhas_status_cpu(
            {"bf4.exe": {"name": "bf4.exe", "uso": 6.2, "teto": 6.25,
                         "processos": 1, "motivo": ""}},
            erro="AttributeError: x")
        self.assertIn("encontrou um erro", linhas[0])
        self.assertIn("limitado", linhas[1])


# Teste do limitador (dez instancias): carrega o arquivo com hifen
# do mesmo jeito, sem abrir janela.
spec_teste = importlib.util.spec_from_loader(
    "teste_limitador",
    SourceFileLoader("teste_limitador",
                     os.path.join(ROOT, "tests", "manuais", "teste-limitador.pyw")))
tl = importlib.util.module_from_spec(spec_teste)
spec_teste.loader.exec_module(tl)


class TestGatilhoZero(unittest.TestCase):
    def test_zero_limita_na_primeira_amostra_acima(self):
        gatilho = mf.GatilhoCpu(6.2, segundos=0)
        self.assertEqual(gatilho.segundos, 0)
        self.assertTrue(gatilho.update("a", 25, 100.0))
        # Abaixo do teto nao limita, nem com gatilho zero.
        self.assertFalse(gatilho.update("b", 6.2, 100.0))
        self.assertFalse(gatilho.update("b", 1, 100.0))

    def test_saida_com_zero_exige_calmaria(self):
        # Entrada imediata, saida nao: sem entra-sai a cada oscilacao.
        gatilho = mf.GatilhoCpu(6.2, segundos=0)
        self.assertTrue(gatilho.update("a", 25, 0))
        self.assertTrue(gatilho.update("a", 2, 1))
        self.assertTrue(gatilho.update("a", 2, 3))
        self.assertFalse(gatilho.update("a", 2, 4))
        # Colado no teto continua limitado (limite segurando).
        self.assertTrue(gatilho.update("a", 25, 5))
        self.assertTrue(gatilho.update("a", 6.2, 60))

    def test_zero_encurta_o_ciclo_de_vigilancia(self):
        # Gatilho zero com ciclo de 1s virava espera de ate 1s.
        self.assertEqual(mf.intervalo_ciclo_cpu(0), 0.25)
        self.assertEqual(mf.intervalo_ciclo_cpu("0"), 0.25)
        self.assertEqual(mf.intervalo_ciclo_cpu(1), 1.0)
        self.assertEqual(mf.intervalo_ciclo_cpu(3), 1.0)
        # Limitador desligado nao precisa de ciclo rapido.
        self.assertEqual(
            mf.intervalo_ciclo_cpu(0, limitador_ligado=False), 1.0)

    def test_clamp_gatilho(self):
        self.assertEqual(mf.clamp_gatilho_segundos(0), 0)
        self.assertEqual(mf.clamp_gatilho_segundos("0"), 0)
        self.assertEqual(mf.clamp_gatilho_segundos(3), 3)
        self.assertEqual(mf.clamp_gatilho_segundos(99), 30)
        self.assertEqual(mf.clamp_gatilho_segundos(-5), 0)
        self.assertEqual(mf.clamp_gatilho_segundos("abc"), 3)
        self.assertEqual(mf.clamp_gatilho_segundos(None), 3)
        self.assertEqual(mf.clamp_gatilho_segundos(""), 3)
        # Caixa de texto continua so aceitando inteiro ate 30.
        self.assertTrue(mf.entrada_inteira_valida("0", 30))
        self.assertFalse(mf.entrada_inteira_valida("31", 30))


class TestTetoPercentual(unittest.TestCase):
    def test_parse_porcentagem_virgula_e_ponto(self):
        self.assertEqual(mf.parse_percent("6,2"), 6.2)
        self.assertEqual(mf.parse_percent("6.2"), 6.2)
        self.assertEqual(mf.parse_percent(" 25 "), 25.0)
        self.assertEqual(mf.parse_percent(0.5), 0.5)
        self.assertEqual(mf.formatar_percent(6.2), "6,2")
        self.assertEqual(mf.formatar_percent(25.0), "25")

    def test_faixa_livre_com_piso_e_teto(self):
        self.assertEqual(mf.parse_percent("0"), 0.1)
        self.assertEqual(mf.parse_percent("0,05"), 0.1)
        self.assertEqual(mf.parse_percent("150"), 100.0)
        self.assertEqual(mf.parse_percent("100"), 100.0)
        # Abaixo de 1% vale, com aviso no texto.
        self.assertEqual(mf.parse_percent("0,5"), 0.5)
        self.assertIn("parecer travado",
                      mf.texto_compensacao_teto(0.5))
        self.assertNotIn("parecer travado",
                         mf.texto_compensacao_teto(6.2))

    def test_invalido_volta_ao_ultimo_valido(self):
        self.assertEqual(mf.parse_percent("abc", 6.2), 6.2)
        self.assertEqual(mf.parse_percent("", 6.2), 6.2)
        self.assertEqual(mf.parse_percent("nan", 6.2), 6.2)
        self.assertEqual(mf.parse_percent("inf", 6.2), 6.2)

    def test_equivalente_em_nucleos_ao_vivo(self):
        self.assertEqual(mf.percent_para_nucleos(6.25, 8), 0.5)
        self.assertAlmostEqual(mf.percent_para_nucleos(6.2, 8), 0.496)
        texto = mf.texto_teto_percent(6.2, fisicos=8, logicos=16)
        self.assertIn("6,2%", texto)
        self.assertIn("0,5 núcleo(s)", texto)
        self.assertIn("8 núcleos (partes do processador)", texto)
        self.assertNotIn("threads", texto)
        texto = mf.texto_teto_percent(6.2, fisicos=None, logicos=16)
        self.assertIn("Não deu para contar os núcleos", texto)

    def test_migracao_config_antiga_em_nucleos(self):
        # Personalizado antigo de 0,5 nucleo em 8 vira 6,25%.
        config = {"limitador_cpu_opcao": "Personalizado",
                  "limitador_cpu_nucleos": 0.5,
                  "limitador_cpu_personalizado": 0.5}
        self.assertEqual(mf.teto_do_config(config, 8),
                         ("Personalizado", 6.25, 6.25))
        # Preset antigo continua preset; personalizado migra junto.
        config = {"limitador_cpu_opcao": "Um núcleo",
                  "limitador_cpu_nucleos": 1.0,
                  "limitador_cpu_personalizado": 3.0}
        self.assertEqual(mf.teto_do_config(config, 8),
                         ("Um núcleo", 12.5, 37.5))
        # Sem opcao salva: preset casa, resto e personalizado.
        self.assertEqual(
            mf.teto_do_config({"limitador_cpu_nucleos": 0.5}, 8),
            ("Meio núcleo", 6.25, 6.25))
        self.assertEqual(
            mf.teto_do_config({"limitador_cpu_nucleos": 3.0}, 8),
            ("Personalizado", 37.5, 37.5))
        self.assertEqual(mf.teto_do_config({}, 8),
                         ("Um núcleo", 12.5, 12.5))
        self.assertEqual(mf.teto_do_config(None, 8),
                         ("Um núcleo", 12.5, 12.5))

    def test_config_nova_em_porcentagem_manda(self):
        config = {"limitador_cpu_opcao": "Personalizado",
                  "limitador_cpu_percent": 6.2,
                  "limitador_cpu_personalizado_percent": 6.2,
                  "limitador_cpu_nucleos": 0.496,
                  "limitador_cpu_personalizado": 0.496}
        self.assertEqual(mf.teto_do_config(config, 8),
                         ("Personalizado", 6.2, 6.2))
        # Porcentagem invalida cai para o migrado, sem quebrar.
        config["limitador_cpu_personalizado_percent"] = "abc"
        opcao, percent, _p = mf.teto_do_config(config, 8)
        self.assertEqual(opcao, "Personalizado")
        self.assertAlmostEqual(percent, 6.2, places=2)


class TestCompensacaoDeclarada(unittest.TestCase):
    def test_efetivo_abaixo_do_escolhido(self):
        # 8% abaixo: media observada cola no valor pedido.
        self.assertAlmostEqual(mf.teto_efetivo_percent(6.25), 5.75)
        self.assertAlmostEqual(mf.teto_efetivo_percent(6.2), 5.704)
        self.assertAlmostEqual(mf.teto_efetivo_percent(12.5), 11.5)
        self.assertAlmostEqual(mf.teto_efetivo_percent(100), 92.0)
        # CpuRate recebe o efetivo, nao o escolhido.
        self.assertEqual(
            mf.cpu_rate_value(mf.teto_efetivo_percent(6.25)), 575)

    def test_piso_nao_trava_nem_passa_do_escolhido(self):
        # Escolhido pequeno: compensacao nao empurra para baixo do
        # piso de 0,5% nem acima do que o usuario pediu.
        self.assertEqual(mf.teto_efetivo_percent(0.5), 0.5)
        self.assertEqual(mf.teto_efetivo_percent(0.1), 0.1)
        self.assertGreaterEqual(mf.teto_efetivo_percent(0.54), 0.5)
        for escolhido in (0.1, 0.5, 1.0, 6.2, 50.0, 100.0):
            self.assertLessEqual(
                mf.teto_efetivo_percent(escolhido), escolhido)

    def test_texto_declara_sem_prometer_o_impossivel(self):
        texto = mf.texto_compensacao_teto(6.2)
        self.assertIn("Windows recebe um valor um pouco menor", texto)
        self.assertIn("média", texto)
        self.assertIn("pode passar um pouco do limite", texto)
        self.assertNotIn("amostra", texto)


class TestTextoReativoELinguagem(unittest.TestCase):
    def test_largura_acompanha_a_janela(self):
        # Janela padrao e janela minima: a quebra encolhe junto,
        # para a palavra descer em vez de cortar na lateral.
        self.assertEqual(mf.largura_texto_reativo(640), 586)
        self.assertEqual(mf.largura_texto_reativo(520), 466)
        self.assertLess(mf.largura_texto_reativo(520),
                        mf.largura_texto_reativo(640))
        # Aba com barra de rolagem desconta margem maior.
        self.assertEqual(mf.largura_texto_reativo(520, margem=74),
                         446)
        # Largura invalida ou do primeiro instante da janela nao
        # espreme o texto: quem chama mantem a anterior.
        self.assertIsNone(mf.largura_texto_reativo(0))
        self.assertIsNone(mf.largura_texto_reativo(100))
        self.assertIsNone(mf.largura_texto_reativo(None))
        self.assertIsNone(mf.largura_texto_reativo("abc"))

    def test_ajuda_sem_jargao_e_sem_quebra_fixa(self):
        ajuda = mf.HELP_TEXT.lower()
        for jargao in ("família", "gatilho", "amostra", "órfão",
                       "job object", "worker", "instância"):
            self.assertNotIn(jargao, ajuda)
        self.assertIn("limite vale para o aplicativo somado",
                      ajuda)
        self.assertIn("esperar zero segundo", ajuda)
        # Paragrafo longo e uma linha so no texto: quem quebra e a
        # janela (wrap="word"), nao uma quebra fixa pensada para
        # uma largura so.
        longas = [linha for linha in mf.HELP_TEXT.splitlines()
                  if len(linha) > 120]
        self.assertTrue(longas)

    def test_lista_do_limitador_sem_jargao(self):
        linhas = mf.linhas_status_cpu({
            "node.exe": {"name": "node.exe (cópia 100)", "uso": 25.0,
                         "teto": 6.2, "processos": 2, "motivo": ""}})
        self.assertIn("cópia 100", linhas[0])
        self.assertIn("limite 6.2%", linhas[0])
        self.assertIn("parte(s) do aplicativo", linhas[0])
        self.assertNotIn("pid", linhas[0])
        self.assertNotIn("processo(s)", linhas[0])
        # Sufixo antigo continua reconhecido no nome base.
        self.assertEqual(mf.nome_base_cpu("node.exe (pid 100)"),
                         "node.exe")


class TestExplicacoesComSetinha(unittest.TestCase):
    def test_nasce_fechada_e_alterna(self):
        # Padrao: conjunto vazio, toda explicacao fechada, so
        # setinha e nome do assunto na tela.
        abertas = set()
        self.assertEqual(mf.setinha_explicacao(
            "cpu_limite_aplicativo" in abertas), "\u25b6")
        # Clicou: abre, setinha para baixo.
        self.assertTrue(mf.alternar_explicacao(
            abertas, "cpu_limite_aplicativo"))
        self.assertEqual(mf.setinha_explicacao(
            "cpu_limite_aplicativo" in abertas), "\u25bc")
        # Outra explicacao nao mexe nesta: estado por assunto.
        mf.alternar_explicacao(abertas, "cpu_esperar")
        self.assertIn("cpu_limite_aplicativo", abertas)
        # Clicou de novo: fecha.
        self.assertFalse(mf.alternar_explicacao(
            abertas, "cpu_limite_aplicativo"))
        self.assertNotIn("cpu_limite_aplicativo", abertas)
        self.assertIn("cpu_esperar", abertas)

    def test_titulo_e_o_assunto_sem_palavra_explicacao(self):
        titulos = mf.TITULOS_EXPLICACOES
        # As quatro abas tem explicacao com setinha; a Ajuda
        # continua aberta e nao entra aqui.
        for prefixo in ("foco_", "config_", "cpu_", "prioridade_"):
            self.assertTrue(any(
                chave.startswith(prefixo) for chave in titulos),
                prefixo)
        for chave, titulo in titulos.items():
            self.assertNotIn("explica", titulo.lower(), chave)
            for jargao in ("família", "gatilho", "amostra",
                           "órfão", "job object", "worker",
                           "instância", "pid"):
                self.assertNotIn(jargao, titulo.lower(), chave)
            # Titulo curto de assunto, nao frase inteira.
            self.assertLessEqual(len(titulo), 42, chave)
        # Exemplos do pedido: o limite e o "quanto isso e".
        self.assertEqual(titulos["cpu_limite_aplicativo"],
                         "Limite por aplicativo")
        self.assertEqual(titulos["cpu_quanto_nesta_maquina"],
                         "Quanto isso é nesta máquina")
        self.assertEqual(titulos["cpu_esperar"],
                         "Esperar antes de limitar")

    def test_toda_chamada_tem_titulo_conhecido(self):
        # Chave digitada errada na interface nao pode virar
        # explicacao sem setinha em silencio: toda chave usada
        # no codigo existe no mapa de titulos, e todo titulo do
        # mapa esta em uso.
        import re
        with open(os.path.join(ROOT, "modo_foco.pyw"),
                  encoding="utf-8") as fh:
            fonte = fh.read()
        usadas = re.findall(r'chave="([a-z_]+)"', fonte)
        self.assertEqual(sorted(usadas),
                         sorted(mf.TITULOS_EXPLICACOES))


class TestNovidades(unittest.TestCase):
    def test_tres_versoes_da_mais_nova_para_a_mais_antiga(self):
        versoes = [versao for versao, _assuntos
                   in mf.novidades_recentes()]
        self.assertEqual(
            versoes, ["v1.14", "v1.13", "v1.12"])

    def test_limite_de_tres(self):
        # Release nova entra no topo e a mais antiga cai fora:
        # a aba mostra sempre no maximo tres versoes.
        self.assertLessEqual(len(mf.novidades_recentes()), 3)
        self.assertEqual(len(mf.novidades_recentes(2)), 2)
        self.assertEqual(mf.novidades_recentes(0), ())
        self.assertEqual(len(mf.novidades_recentes(99)),
                         len(mf.NOVIDADES))

    def test_assuntos_com_titulo_e_texto_curto(self):
        for versao, assuntos in mf.novidades_recentes():
            self.assertTrue(assuntos, versao)
            for titulo, texto in assuntos:
                self.assertTrue(titulo.strip(), versao)
                self.assertTrue(texto.strip(), titulo)
                # Titulo de assunto curto, texto curto: a aba e
                # para ler rapido, nao e a nota completa.
                self.assertLessEqual(len(titulo), 42, titulo)
                self.assertLessEqual(len(texto), 320, titulo)
                self.assertNotIn("explica", titulo.lower(), titulo)

    def test_v114_conta_o_que_saiu_nela(self):
        # A v1.14 e a release destes recursos: valvula de
        # escape, vinculo de aplicativo, nucleos/disco do
        # fundo e assistente dentro da janela. A v1.13
        # continua contada em seguida.
        versao, assuntos = mf.novidades_recentes()[0]
        self.assertEqual(versao, "v1.14")
        tudo14 = " ".join(t + " " + x for t, x in assuntos).lower()
        self.assertIn("válvula", tudo14)
        self.assertIn("vinculado", tudo14)
        self.assertIn("assistente", tudo14)
        versao, assuntos = mf.novidades_recentes()[1]
        self.assertEqual(versao, "v1.13")
        tudo = " ".join(t + " " + x for t, x in assuntos).lower()
        self.assertIn("desinstalar", tudo)
        self.assertIn("minimizar", tudo)

    def test_link_para_o_site_na_aba_novidades(self):
        # Combinado com o usuario: embaixo da aba Novidades vai
        # o link clicavel para o site, com o historico completo.
        self.assertEqual(
            mf.SITE_MODO_FOCO,
            "https://developer-freitas.github.io/Modo-Foco/")
        fonte = pathlib.Path(mf.__file__).read_text(
            encoding="utf-8")
        self.assertIn("link_site_novidades", fonte)
        self.assertIn("abrir_site_modo_foco()", fonte)
        self.assertIn("versões mais antigas", fonte)


class TestTesteDezInstancias(unittest.TestCase):
    def test_dez_instancias_dois_workers(self):
        self.assertEqual(tl.INSTANCIAS, 10)
        self.assertEqual(tl.WORKERS_POR_INSTANCIA, 2)
        self.assertEqual(tl.DURACAO, 30.0)
        self.assertEqual(tl.INTERVALO_LOG, 0.5)

    def test_soma_e_teto_somado(self):
        self.assertEqual(tl.uso_somado([6.2] * 10), 62.0)
        self.assertEqual(tl.teto_somado_esperado(6.2), 62.0)
        self.assertEqual(tl.teto_somado_esperado(6.25), 62.5)
        # Teto alto: soma esperada nao passa de 100% da maquina.
        self.assertEqual(tl.teto_somado_esperado(25.0), 100.0)
        self.assertEqual(
            tl.instancias_no_teto([6.0, 7.0, 25.0], 6.2), 2)

    def test_veredito_compara_soma_com_dez_vezes_teto(self):
        # Curva esperada: livre perto de 100, limitado perto de 62.
        self.assertIn("PASSOU", tl.veredito_teste(98.0, 62.5, 6.2))
        self.assertIn("PASSOU", tl.veredito_teste(98.0, 68.0, 6.2))
        self.assertIn("PARCIAL", tl.veredito_teste(98.0, 80.0, 6.2))
        self.assertIn("NAO LIMITOU",
                      tl.veredito_teste(98.0, 97.0, 6.2))
        # Antes ja perto do esperado: nao prova nada.
        self.assertIn("INCONCLUSIVO",
                      tl.veredito_teste(63.0, 62.0, 6.2))

    def test_veredito_faixa_dos_dois_lados(self):
        # Faixa de 70% a 115% do teto somado esperado (62%).
        minimo, maximo = tl.faixa_veredito(6.2)
        self.assertAlmostEqual(minimo, 43.4)
        self.assertAlmostEqual(maximo, 71.3)
        self.assertIn("PASSOU", tl.veredito_teste(98.0, 43.4, 6.2))
        self.assertIn("PASSOU", tl.veredito_teste(98.0, 71.3, 6.2))
        # Log real de 2026-12-28: depois 6,72 contra 62 esperados
        # saiu PASSOU e era estrangulamento. Nunca mais.
        veredito = tl.veredito_teste(79.62, 6.72, 6.2,
                                     gatilho_seg=0)
        self.assertIn("NAO PASSOU (abaixo demais)", veredito)
        self.assertIn("estrangulamento", veredito)
        self.assertNotIn("PASSOU:", veredito)
        # Gatilho zero entra rapido: pico inicial baixo nao
        # invalida depois dentro da faixa.
        self.assertIn("PASSOU", tl.veredito_teste(
            63.0, 62.0, 6.2, gatilho_seg=0))
        # Teto alto demais encosta no livre: nao prova nada.
        self.assertIn("INCONCLUSIVO",
                      tl.veredito_teste(98.0, 90.0, 9.0))


class TestPastaDeDadosDoUsuario(unittest.TestCase):
    """Dados fora da pasta do aplicativo, sem perder perfil."""

    def _pastas(self):
        import tempfile
        raiz = tempfile.mkdtemp()
        self.addCleanup(__import__("shutil").rmtree, raiz, True)
        app = os.path.join(raiz, "aplicativo")
        usuario = os.path.join(raiz, "dados", "ModoFoco")
        os.makedirs(app)
        return app, usuario

    def _escrever(self, pasta, nome, texto):
        os.makedirs(pasta, exist_ok=True)
        with open(os.path.join(pasta, nome), "w",
                  encoding="utf-8") as fh:
            fh.write(texto)

    def _ler(self, pasta, nome):
        with open(os.path.join(pasta, nome), encoding="utf-8") as fh:
            return fh.read()

    def test_pasta_do_usuario_vem_do_appdata(self):
        self.assertEqual(
            mf.pasta_dados_usuario({"APPDATA": "C:/Users/x/AppData/Roaming"}),
            os.path.join("C:/Users/x/AppData/Roaming", "ModoFoco"))
        self.assertIsNone(mf.pasta_dados_usuario({}))
        self.assertIsNone(mf.pasta_dados_usuario({"APPDATA": "  "}))

    def test_so_antigo_migra_e_antigo_fica(self):
        app, usuario = self._pastas()
        self._escrever(app, "perfis.json", '{"Estudo": ["code.exe"]}')
        self._escrever(app, "configuracoes.json", '{"a": 1}')
        pasta, aviso, migrados = mf.preparar_pasta_dados(app, usuario)
        self.assertEqual(pasta, usuario)
        self.assertIsNone(aviso)
        self.assertEqual(sorted(migrados),
                         ["configuracoes.json", "perfis.json"])
        self.assertEqual(self._ler(usuario, "perfis.json"),
                         '{"Estudo": ["code.exe"]}')
        # Antigo nunca e apagado na migracao: fica como reserva.
        self.assertEqual(self._ler(app, "perfis.json"),
                         '{"Estudo": ["code.exe"]}')

    def test_so_novo_manda_sem_aviso(self):
        app, usuario = self._pastas()
        self._escrever(usuario, "perfis.json", '{"Novo": []}')
        pasta, aviso, migrados = mf.preparar_pasta_dados(app, usuario)
        self.assertEqual((pasta, aviso, migrados), (usuario, None, []))
        self.assertEqual(self._ler(usuario, "perfis.json"),
                         '{"Novo": []}')

    def test_os_dois_novo_manda_e_antigo_intocado(self):
        app, usuario = self._pastas()
        self._escrever(app, "perfis.json", '{"Antigo": []}')
        self._escrever(usuario, "perfis.json", '{"Novo": []}')
        pasta, aviso, migrados = mf.preparar_pasta_dados(app, usuario)
        self.assertEqual((pasta, aviso, migrados), (usuario, None, []))
        # Nunca sobrescreve dado novo com antigo.
        self.assertEqual(self._ler(usuario, "perfis.json"),
                         '{"Novo": []}')
        self.assertEqual(self._ler(app, "perfis.json"),
                         '{"Antigo": []}')

    def test_nenhum_cria_pasta_nova(self):
        app, usuario = self._pastas()
        pasta, aviso, migrados = mf.preparar_pasta_dados(app, usuario)
        self.assertEqual((pasta, aviso, migrados), (usuario, None, []))
        self.assertTrue(os.path.isdir(usuario))

    def test_sem_pasta_do_usuario_volta_com_aviso(self):
        app, _usuario = self._pastas()
        pasta, aviso, migrados = mf.preparar_pasta_dados(app, None)
        self.assertEqual(pasta, app)
        self.assertIn("pasta do aplicativo", aviso)
        self.assertEqual(migrados, [])

    def test_falha_de_permissao_volta_com_aviso_sem_perder(self):
        app, usuario = self._pastas()
        self._escrever(app, "perfis.json", '{"Estudo": []}')
        # Pasta do usuario onde ja existe um ARQUIVO no caminho:
        # criar a pasta falha igual a falta de permissao.
        bloqueio = os.path.join(os.path.dirname(usuario), "arquivo")
        self._escrever(os.path.dirname(usuario), "arquivo", "x")
        pasta, aviso, migrados = mf.preparar_pasta_dados(
            app, os.path.join(bloqueio, "ModoFoco"))
        self.assertEqual(pasta, app)
        self.assertIn("sem perder nada", aviso)
        self.assertEqual(migrados, [])
        self.assertEqual(self._ler(app, "perfis.json"),
                         '{"Estudo": []}')


class TestPopupCopiasAntigas(unittest.TestCase):
    """Pop-up da migracao: pergunta so com dado novo conferido,
    manter lembra a escolha e excluir so toca copia conhecida."""

    def _pastas(self):
        import tempfile
        raiz = tempfile.mkdtemp()
        self.addCleanup(__import__("shutil").rmtree, raiz, True)
        app = os.path.join(raiz, "aplicativo")
        usuario = os.path.join(raiz, "dados", "ModoFoco")
        os.makedirs(app)
        os.makedirs(usuario)
        return app, usuario

    def _escrever(self, pasta, nome, texto):
        with open(os.path.join(pasta, nome), "w",
                  encoding="utf-8") as fh:
            fh.write(texto)

    def test_so_pergunta_com_migracao_conferida(self):
        app, usuario = self._pastas()
        self._escrever(app, "perfis.json", '{"Estudo": []}')
        # So antigo, sem dado novo: migracao nao conferida,
        # pop-up nem aparece e nada e oferecido para excluir.
        self.assertEqual(
            mf.copias_antigas_para_limpar(app, usuario), ())
        # Dado novo quebrado tambem nao confere.
        self._escrever(usuario, "perfis.json", "{quebrado")
        self.assertEqual(
            mf.copias_antigas_para_limpar(app, usuario), ())
        # Dado novo valido: agora sim, a copia antiga pode sair.
        self._escrever(usuario, "perfis.json", '{"Estudo": []}')
        self.assertEqual(
            mf.copias_antigas_para_limpar(app, usuario),
            ("perfis.json",))
        # Migracao que caiu para a pasta do aplicativo: o
        # arquivo antigo e o dado vivo, nunca copia para limpar.
        self.assertEqual(
            mf.copias_antigas_para_limpar(
                app, usuario, pasta_escolhida=app), ())

    def test_sem_copia_antiga_sem_popup(self):
        app, usuario = self._pastas()
        self._escrever(usuario, "perfis.json", '{"Estudo": []}')
        self.assertEqual(
            mf.copias_antigas_para_limpar(app, usuario), ())

    def test_manter_lembra_e_copia_nova_pergunta_de_novo(self):
        app, usuario = self._pastas()
        self._escrever(app, "perfis.json", '{"Estudo": []}')
        self._escrever(usuario, "perfis.json", '{"Estudo": []}')
        nomes = mf.copias_antigas_para_limpar(app, usuario)
        assinaturas = mf.assinaturas_copias_antigas(app, nomes)
        self.assertTrue(
            mf.deve_perguntar_copias_antigas({}, assinaturas))
        config = {"copias_antigas_mantidas": assinaturas}
        # Mesmas copias: nao pergunta de novo a cada abertura.
        self.assertFalse(
            mf.deve_perguntar_copias_antigas(config, assinaturas))
        # Copia que mudou e situacao nova: pergunta de novo.
        self._escrever(app, "perfis.json", '{"Estudo": ["code.exe"]}')
        novas = mf.assinaturas_copias_antigas(app, nomes)
        self.assertTrue(
            mf.deve_perguntar_copias_antigas(config, novas))
        # Copia nova aparecendo tambem pergunta.
        self._escrever(app, "configuracoes.json", "{}")
        self._escrever(usuario, "configuracoes.json", "{}")
        nomes = mf.copias_antigas_para_limpar(app, usuario)
        self.assertTrue(mf.deve_perguntar_copias_antigas(
            config, mf.assinaturas_copias_antigas(app, nomes)))

    def test_excluir_so_conhecidos_para_a_lixeira(self):
        app, usuario = self._pastas()
        self._escrever(app, "perfis.json", '{"Estudo": []}')
        self._escrever(usuario, "perfis.json", '{"Estudo": []}')
        self._escrever(app, "ModoFoco.exe", "executavel")
        enviados = []

        def lixeira_falsa(caminhos):
            enviados.extend(caminhos)
            for caminho in caminhos:
                os.remove(caminho)
            return True

        excluidos, ficaram, erro = mf.excluir_copias_antigas(
            app, usuario,
            ["perfis.json", "ModoFoco.exe", "../perfis.json"],
            enviar_lixeira=lixeira_falsa)
        self.assertIsNone(erro)
        self.assertEqual(excluidos, ["perfis.json"])
        self.assertEqual(ficaram, [])
        # So a copia conhecida foi para a Lixeira; o executavel
        # nem foi oferecido e continua na pasta.
        self.assertEqual(
            enviados, [os.path.join(app, "perfis.json")])
        self.assertTrue(os.path.isfile(
            os.path.join(app, "ModoFoco.exe")))
        self.assertTrue(os.path.isfile(
            os.path.join(usuario, "perfis.json")))

    def test_falha_na_lixeira_nao_apaga_nada(self):
        app, usuario = self._pastas()
        self._escrever(app, "perfis.json", '{"Estudo": []}')
        self._escrever(usuario, "perfis.json", '{"Estudo": []}')

        def lixeira_que_falha(_caminhos):
            raise OSError("recusou")

        excluidos, ficaram, erro = mf.excluir_copias_antigas(
            app, usuario, ["perfis.json"],
            enviar_lixeira=lixeira_que_falha)
        self.assertEqual(excluidos, [])
        self.assertEqual(ficaram, ["perfis.json"])
        self.assertIn("Nada foi apagado", erro)
        # Sem cair para apagar permanente escondido.
        self.assertTrue(os.path.isfile(
            os.path.join(app, "perfis.json")))

    def test_foco_ativo_adia_e_nao_exclui(self):
        app, usuario = self._pastas()
        self._escrever(app, "perfis.json", '{"Estudo": []}')
        self._escrever(usuario, "perfis.json", '{"Estudo": []}')
        chamados = []
        excluidos, ficaram, erro = mf.excluir_copias_antigas(
            app, usuario, ["perfis.json"], foco_ativo=True,
            enviar_lixeira=lambda c: chamados.append(c) or True)
        self.assertEqual((excluidos, chamados), ([], []))
        self.assertEqual(ficaram, ["perfis.json"])
        self.assertIn("foco está ativo", erro)
        self.assertTrue(os.path.isfile(
            os.path.join(app, "perfis.json")))
        # A interface adia o pop-up para desativar o foco, em
        # vez de roubar a tela no meio do jogo.
        with open(os.path.join(ROOT, "modo_foco.pyw"),
                  encoding="utf-8") as fh:
            fonte = fh.read()
        self.assertIn("_copias_antigas_pendentes", fonte)
        self.assertIn("Limpar cópias antigas da pasta", fonte)

    def test_teste_do_limitador_fora_da_instalacao(self):
        # O teste do limitador mora no repositorio para a suite,
        # mas nao entra no pacote: o workflow so empacota o
        # aplicativo e o icone, e o site nao o menciona.
        with open(os.path.join(
                ROOT, ".github", "workflows", "release.yml"),
                encoding="utf-8") as fh:
            workflow = fh.read()
        # O workflow novo menciona os arquivos de teste na
        # trava que reprova a release se eles entrarem no
        # pacote; mencionar para barrar nao e empacotar.
        self.assertIn("Conferir pacote sem arquivos de teste",
                      workflow)
        # Pacote interno do aplicativo e lancador visivel:
        # nenhum dos dois empacota arquivo de teste.
        self.assertIn("--name ModoFoco --distpath dist/interno "
                      "modo_foco.pyw", workflow)
        self.assertIn("--name ModoFoco lancador.py", workflow)
        with open(os.path.join(ROOT, "docs", "index.html"),
                  encoding="utf-8") as fh:
            site = fh.read()
        self.assertNotIn("teste-limitador", site)
        self.assertNotIn("teste-perfil", site)


class TestExportarImportarPerfil(unittest.TestCase):
    """Compartilhar perfil sem importar metade nem inventar app."""

    FOCO = {"Battlefield solo": ["bf4.exe", "steam.exe"],
            "Estudo": ["code.exe", "chrome.exe"]}
    PRIO = {"profiles": {"Padrao": {"steam.exe": "Alta"},
                         "Jogo": {"bf4.exe": "Alta"}},
            "links": {"Battlefield solo": ["Jogo"]},
            "selected": "Padrao"}

    def _validar(self, dados):
        return mf.validar_importacao(dados, self.FOCO,
                                     self.PRIO["profiles"])

    def test_exportar_foco_so_leva_o_perfil(self):
        exportacao = mf.montar_exportacao_foco(
            "Battlefield solo",
            ["Steam.exe", "bf4.exe", "bf4.exe",
             "webview2:steam.exe", "desconhecido.exe"],
            ["Jogo"])
        self.assertEqual(exportacao["formato"], "modo-foco-perfil")
        self.assertEqual(exportacao["versao_formato"], 2)
        self.assertEqual(exportacao["tipo"], "foco")
        self.assertEqual(exportacao["aplicativos"],
                         ["bf4.exe", "steam.exe"])
        self.assertEqual(exportacao["prioridades_vinculadas"],
                         ["Jogo"])
        # Nada de caminho pessoal, configuracao ou estado.
        self.assertEqual(set(exportacao),
                         {"formato", "versao_formato", "tipo", "nome",
                          "aplicativos", "prioridades_vinculadas",
                          "aplicativos_vinculados"})
        self.assertEqual(exportacao["aplicativos_vinculados"], [])

    def test_exportar_prioridade_filtra_nivel_e_app(self):
        exportacao = mf.montar_exportacao_prioridade(
            "Jogo", {"BF4.exe": "Alta", "steam.exe": "Turbo",
                     "desconhecido.exe": "Alta"},
            ["Battlefield solo"])
        self.assertEqual(exportacao["niveis"], {"bf4.exe": "Alta"})
        self.assertEqual(exportacao["perfis_foco_vinculados"],
                         ["Battlefield solo"])

    def test_importar_valido_e_aplicar(self):
        exportacao, erro = self._validar(mf.montar_exportacao_foco(
            "Do amigo", ["discord.exe", "Chrome.exe"], ["Jogo"]))
        self.assertIsNone(erro)
        nome, perfis, dados, _vinculos = mf.aplicar_importacao(
            exportacao, self.FOCO, self.PRIO)
        self.assertEqual(nome, "Do amigo")
        self.assertEqual(perfis["Do amigo"],
                         ["chrome.exe", "discord.exe"])
        self.assertEqual(dados["links"]["Do amigo"], ["Jogo"])
        # Original intocado: aplicar trabalha em copia.
        self.assertNotIn("Do amigo", self.FOCO)

    def test_importar_prioridade_valida_com_vinculo(self):
        exportacao, erro = self._validar(
            mf.montar_exportacao_prioridade(
                "Do amigo", {"discord.exe": "Baixa"}, ["Estudo"]))
        self.assertIsNone(erro)
        nome, _perfis, dados, _vinculos = mf.aplicar_importacao(
            exportacao, self.FOCO, self.PRIO)
        self.assertEqual(dados["profiles"][nome],
                         {"discord.exe": "Baixa"})
        self.assertIn(nome, dados["links"]["Estudo"])

    def test_arquivo_quebrado_ou_de_outro_programa_recusa(self):
        for dados in (None, [], "texto", {},
                      {"formato": "outro", "versao_formato": 1,
                       "tipo": "foco", "nome": "X",
                       "aplicativos": []}):
            exportacao, erro = self._validar(dados)
            self.assertIsNone(exportacao, dados)
            self.assertIn("não é um perfil do Modo Foco", erro)

    def test_versao_mais_nova_recusa_pedindo_atualizar(self):
        dados = mf.montar_exportacao_foco("X", ["chrome.exe"])
        dados["versao_formato"] = 99
        exportacao, erro = self._validar(dados)
        self.assertIsNone(exportacao)
        self.assertIn("Atualize o aplicativo", erro)

    def test_aplicativo_fora_da_lista_recusa_tudo(self):
        dados = mf.montar_exportacao_foco("X", ["chrome.exe"])
        dados["aplicativos"] = ["chrome.exe", "qualquercoisa.exe"]
        exportacao, erro = self._validar(dados)
        self.assertIsNone(exportacao)
        self.assertIn("qualquercoisa.exe", erro)
        self.assertIn("lista conhecida", erro)

    def test_caminho_no_lugar_de_aplicativo_recusa(self):
        dados = mf.montar_exportacao_foco("X", ["chrome.exe"])
        dados["aplicativos"] = ["C:/Windows/System32/cmd.exe"]
        exportacao, erro = self._validar(dados)
        self.assertIsNone(exportacao)
        self.assertIn("não parece nome de aplicativo", erro)

    def test_nivel_fora_da_faixa_recusa(self):
        dados = mf.montar_exportacao_prioridade(
            "X", {"chrome.exe": "Alta"})
        dados["niveis"] = {"chrome.exe": "Turbo maximo"}
        exportacao, erro = self._validar(dados)
        self.assertIsNone(exportacao)
        self.assertIn("não existe", erro)

    def test_vinculo_com_perfil_inexistente_recusa(self):
        dados = mf.montar_exportacao_foco(
            "X", ["chrome.exe"], ["Perfil que nao tenho"])
        exportacao, erro = self._validar(dados)
        self.assertIsNone(exportacao)
        self.assertIn("não existe neste computador", erro)
        self.assertIn("Nada foi importado", erro)

    def test_nome_vazio_ou_com_controle_recusa(self):
        for nome in ("", "   ", "com\nquebra", None, 42):
            dados = mf.montar_exportacao_foco("X", ["chrome.exe"])
            dados["nome"] = nome
            exportacao, erro = self._validar(dados)
            self.assertIsNone(exportacao, nome)
            self.assertTrue(erro)

    def test_nome_longo_sem_limite_continua_valendo(self):
        nome = " + ".join(f"Programa {i}" for i in range(60))
        exportacao, erro = self._validar(
            mf.montar_exportacao_foco(nome, ["chrome.exe"]))
        self.assertIsNone(erro)
        self.assertEqual(exportacao["nome"], nome)
        # Exibicao corta com +N, nome completo continua salvo.
        self.assertIn("+", mf.nome_exibicao(nome, 36))

    def test_nome_duplicado_guardar_os_dois(self):
        exportacao, erro = self._validar(mf.montar_exportacao_foco(
            "Estudo", ["discord.exe"]))
        self.assertIsNone(erro)
        nome, perfis, _dados, _vinculos = mf.aplicar_importacao(
            exportacao, self.FOCO, self.PRIO, substituir=False)
        self.assertEqual(nome, "Estudo (2)")
        self.assertEqual(perfis["Estudo"],
                         ["code.exe", "chrome.exe"])
        self.assertEqual(perfis["Estudo (2)"], ["discord.exe"])
        self.assertEqual(
            mf.nome_disponivel("Estudo", {"Estudo", "Estudo (2)"}),
            "Estudo (3)")

    def test_nome_duplicado_substituir(self):
        exportacao, erro = self._validar(mf.montar_exportacao_foco(
            "Estudo", ["discord.exe"], ["Jogo"]))
        self.assertIsNone(erro)
        nome, perfis, dados, _vinculos = mf.aplicar_importacao(
            exportacao, self.FOCO, self.PRIO, substituir=True)
        self.assertEqual(nome, "Estudo")
        self.assertEqual(perfis["Estudo"], ["discord.exe"])
        self.assertEqual(dados["links"]["Estudo"], ["Jogo"])

    def test_nome_de_arquivo_sugerido_seguro(self):
        self.assertEqual(
            mf.nome_arquivo_perfil("foco", "Battlefield + WhatsApp"),
            "modo-foco-foco-battlefield-whatsapp.json")
        self.assertEqual(mf.nome_arquivo_perfil("prioridade", "!!!"),
                         "modo-foco-prioridade-perfil.json")

    def _selecionadas(self):
        return mf.montar_exportacoes_selecionadas(
            self.FOCO, self.PRIO,
            [("foco", "Battlefield solo"),
             ("prioridade", "Jogo"),
             ("foco", "Estudo"),
             ("foco", "Perfil que nao existe")])

    def test_selecionar_varios_exporta_na_ordem(self):
        exportacoes = self._selecionadas()
        self.assertEqual(
            [(e["tipo"], e["nome"]) for e in exportacoes],
            [("foco", "Battlefield solo"),
             ("prioridade", "Jogo"),
             ("foco", "Estudo")])
        self.assertEqual(exportacoes[0]["prioridades_vinculadas"],
                         ["Jogo"])
        self.assertEqual(exportacoes[1]["perfis_foco_vinculados"],
                         ["Battlefield solo"])

    def test_juntar_varios_num_arquivo_so(self):
        arquivo = mf.montar_exportacao_perfis(self._selecionadas())
        self.assertEqual(arquivo["formato"], "modo-foco-perfis")
        self.assertEqual(arquivo["versao_formato"], 2)
        self.assertEqual(len(arquivo["perfis"]), 3)
        exportacoes, erro = mf.validar_importacoes(
            arquivo, {}, {"profiles": {}}["profiles"])
        self.assertIsNone(erro)
        self.assertEqual(len(exportacoes), 3)

    def test_separar_um_arquivo_por_perfil_sem_sobrescrever(self):
        exportacoes = self._selecionadas()
        nomes = mf.nomes_arquivos_exportacao(
            exportacoes,
            existentes=["modo-foco-foco-battlefield-solo.json"])
        self.assertEqual(nomes, [
            "modo-foco-foco-battlefield-solo (2).json",
            "modo-foco-prioridade-jogo.json",
            "modo-foco-foco-estudo.json"])
        # Substituir escolhido pela pessoa: nome original volta.
        nomes = mf.nomes_arquivos_exportacao(
            exportacoes,
            existentes=["modo-foco-foco-battlefield-solo.json"],
            substituir_existentes=True)
        self.assertEqual(nomes[0],
                         "modo-foco-foco-battlefield-solo.json")
        # Dois perfis com o mesmo nome de arquivo nao colidem.
        iguais = [mf.montar_exportacao_foco("Estudo!", ["chrome.exe"]),
                  mf.montar_exportacao_foco("Estudo?", ["code.exe"])]
        self.assertEqual(mf.nomes_arquivos_exportacao(iguais), [
            "modo-foco-foco-estudo.json",
            "modo-foco-foco-estudo (2).json"])

    def test_importar_juntado_valido_com_vinculo_no_mesmo_arquivo(self):
        arquivo = mf.montar_exportacao_perfis([
            mf.montar_exportacao_foco(
                "Jogo do amigo", ["bf4.exe", "steam.exe"],
                ["Prioridade do amigo"]),
            mf.montar_exportacao_prioridade(
                "Prioridade do amigo", {"bf4.exe": "Alta"},
                ["Jogo do amigo"]),
        ])
        exportacoes, erro = mf.validar_importacoes(
            arquivo, self.FOCO, self.PRIO["profiles"])
        self.assertIsNone(erro)
        finais, perfis, dados, _vinculos = mf.aplicar_importacoes(
            exportacoes, self.FOCO, self.PRIO, [False, False])
        self.assertEqual(finais, [("foco", "Jogo do amigo"),
                                  ("prioridade",
                                   "Prioridade do amigo")])
        self.assertEqual(perfis["Jogo do amigo"],
                         ["bf4.exe", "steam.exe"])
        self.assertEqual(dados["links"]["Jogo do amigo"],
                         ["Prioridade do amigo"])
        self.assertNotIn("Jogo do amigo", self.FOCO)

    def test_juntado_com_um_ruim_recusa_o_arquivo_inteiro(self):
        ruim = mf.montar_exportacao_foco("Ruim", ["chrome.exe"])
        ruim["aplicativos"] = ["chrome.exe", "qualquercoisa.exe"]
        arquivo = mf.montar_exportacao_perfis([
            mf.montar_exportacao_foco("Bom", ["chrome.exe"]), ruim])
        exportacoes, erro = mf.validar_importacoes(
            arquivo, self.FOCO, self.PRIO["profiles"])
        self.assertIsNone(exportacoes)
        self.assertIn("Ruim", erro)
        self.assertIn("qualquercoisa.exe", erro)
        self.assertIn("Nada foi importado", erro)

    def test_juntado_duplicado_no_arquivo_e_campo_extra_recusam(self):
        arquivo = mf.montar_exportacao_perfis([
            mf.montar_exportacao_foco("Estudo", ["chrome.exe"]),
            mf.montar_exportacao_foco("Estudo", ["code.exe"])])
        exportacoes, erro = mf.validar_importacoes(
            arquivo, self.FOCO, self.PRIO["profiles"])
        self.assertIsNone(exportacoes)
        self.assertIn("dois perfis de foco", erro)
        dados = mf.montar_exportacao_foco("X", ["chrome.exe"])
        dados["comando"] = "algo fora do padrao"
        exportacoes, erro = mf.validar_importacoes(
            dados, self.FOCO, self.PRIO["profiles"])
        self.assertIsNone(exportacoes)
        self.assertIn("fora do padrão", erro)

    def test_duplicados_em_lote_guardar_e_substituir(self):
        arquivo = mf.montar_exportacao_perfis([
            mf.montar_exportacao_foco(
                "Estudo", ["discord.exe"], ["Jogo"]),
            mf.montar_exportacao_prioridade(
                "Jogo", {"discord.exe": "Baixa"}, ["Estudo"]),
        ])
        exportacoes, erro = mf.validar_importacoes(
            arquivo, self.FOCO, self.PRIO["profiles"])
        self.assertIsNone(erro)
        # Guardar os dois nos dois: vinculo aponta para o nome
        # final ajustado, nao para o perfil antigo.
        finais, perfis, dados, _vinculos = mf.aplicar_importacoes(
            exportacoes, self.FOCO, self.PRIO, [False, False])
        self.assertEqual(finais, [("foco", "Estudo (2)"),
                                  ("prioridade", "Jogo (2)")])
        self.assertEqual(perfis["Estudo"],
                         ["code.exe", "chrome.exe"])
        self.assertEqual(perfis["Estudo (2)"], ["discord.exe"])
        self.assertEqual(dados["links"]["Estudo (2)"], ["Jogo (2)"])
        self.assertEqual(dados["profiles"]["Jogo"],
                         {"bf4.exe": "Alta"})
        # Substituir nos dois: conteudo e vinculo trocam.
        finais, perfis, dados, _vinculos = mf.aplicar_importacoes(
            exportacoes, self.FOCO, self.PRIO, [True, True])
        self.assertEqual(finais, [("foco", "Estudo"),
                                  ("prioridade", "Jogo")])
        self.assertEqual(perfis["Estudo"], ["discord.exe"])
        self.assertEqual(dados["profiles"]["Jogo"],
                         {"discord.exe": "Baixa"})
        self.assertEqual(dados["links"]["Estudo"], ["Jogo"])
        self.assertNotIn("Jogo", dados["links"].get(
            "Battlefield solo", []))

    def test_exportar_leva_vinculo_de_processo_junto(self):
        exportacoes = mf.montar_exportacoes_selecionadas(
            self.FOCO, self.PRIO,
            [("foco", "Battlefield solo"), ("foco", "Estudo")],
            {"BF4.exe": "Battlefield solo",
             "jogo-novo.exe": "Battlefield solo",
             "code.exe": "Estudo",
             "C:/pasta/errado.exe": "Estudo"})
        self.assertEqual(
            exportacoes[0]["aplicativos_vinculados"],
            ["bf4.exe", "jogo-novo.exe"])
        self.assertEqual(exportacoes[1]["aplicativos_vinculados"],
                         ["code.exe"])

    def test_importar_com_vinculo_e_arquivo_antigo_sem_vinculo(self):
        # Vinculo de jogo fora da lista conhecida entra: e o
        # caso normal do recurso.
        dados = mf.montar_exportacao_foco(
            "Do amigo", ["chrome.exe"], [],
            ["jogo-novo.exe", "BF4.exe"])
        exportacao, erro = self._validar(dados)
        self.assertIsNone(erro)
        self.assertEqual(exportacao["aplicativos_vinculados"],
                         ["bf4.exe", "jogo-novo.exe"])
        nome, _perfis, _dados, vinculos = mf.aplicar_importacao(
            exportacao, self.FOCO, self.PRIO,
            vinculos_processo={"code.exe": "Estudo"})
        self.assertEqual(vinculos, {"code.exe": "Estudo",
                                    "bf4.exe": "Do amigo",
                                    "jogo-novo.exe": "Do amigo"})
        # Arquivo antigo (versao 1, sem o campo) importa igual.
        antigo = {"formato": "modo-foco-perfil",
                  "versao_formato": 1, "tipo": "foco",
                  "nome": "Antigo", "aplicativos": ["chrome.exe"],
                  "prioridades_vinculadas": []}
        exportacao, erro = self._validar(antigo)
        self.assertIsNone(erro)
        self.assertEqual(exportacao["aplicativos_vinculados"], [])

    def test_vinculo_com_caminho_ou_fora_do_padrao_recusa(self):
        for ruim in (["C:/Windows/System32/cmd.exe"],
                     ["../cmd.exe"], ["sem-extensao"], [".exe"],
                     ["ok.exe", 42], "bf4.exe"):
            dados = mf.montar_exportacao_foco(
                "X", ["chrome.exe"])
            dados["aplicativos_vinculados"] = ruim
            exportacao, erro = self._validar(dados)
            self.assertIsNone(exportacao, ruim)
            self.assertIn("Nada foi importado", erro)

    def test_importar_vinculo_guardar_dois_nao_rouba_existente(self):
        dados = mf.montar_exportacao_foco(
            "Estudo", ["discord.exe"], [], ["code.exe",
                                           "novo.exe"])
        exportacao, erro = self._validar(dados)
        self.assertIsNone(erro)
        # Guardar os dois: code.exe ja vinculado ao Estudo meu
        # continua meu; novo.exe entra para o perfil importado.
        nome, _p, _d, vinculos = mf.aplicar_importacao(
            exportacao, self.FOCO, self.PRIO, substituir=False,
            vinculos_processo={"code.exe": "Estudo"})
        self.assertEqual(nome, "Estudo (2)")
        self.assertEqual(vinculos, {"code.exe": "Estudo",
                                    "novo.exe": "Estudo (2)"})
        # Substituir: vinculos do perfil trocam pelos do arquivo.
        nome, _p, _d, vinculos = mf.aplicar_importacao(
            exportacao, self.FOCO, self.PRIO, substituir=True,
            vinculos_processo={"code.exe": "Estudo",
                               "velho.exe": "Estudo",
                               "bf4.exe": "Battlefield solo"})
        self.assertEqual(vinculos,
                         {"bf4.exe": "Battlefield solo",
                          "code.exe": "Estudo",
                          "novo.exe": "Estudo"})

    def test_arquivos_de_teste_valido_importa_invalido_recusa(self):
        # Conteudo igual ao dos arquivos de teste que ficam
        # na pasta do Josue, embutido aqui para a suite rodar
        # igual no GitHub, onde esses arquivos nao existem.
        valido = {
            "formato": "modo-foco-perfil",
            "versao_formato": 1,
            "tipo": "foco",
            "nome": "Teste válido do Chrome",
            "aplicativos": ["chrome.exe"],
            "prioridades_vinculadas": [],
        }
        exportacoes, erro = mf.validar_importacoes(
            valido, self.FOCO, self.PRIO["profiles"])
        self.assertIsNone(erro)
        self.assertEqual(exportacoes[0]["nome"],
                         "Teste válido do Chrome")
        self.assertEqual(exportacoes[0]["aplicativos"],
                         ["chrome.exe"])
        invalido = {
            "formato": "modo-foco-perfil",
            "versao_formato": 1,
            "tipo": "prioridade",
            "nome": "Teste inválido - não deve importar",
            "niveis": {
                "qualquercoisa.exe": "Alta",
                "C:/Windows/System32/cmd.exe": "Turbo",
                "chrome.exe": "Turbo",
            },
            "perfis_foco_vinculados": [],
        }
        exportacoes, erro = mf.validar_importacoes(
            invalido, self.FOCO, self.PRIO["profiles"])
        self.assertIsNone(exportacoes)
        self.assertIn("qualquercoisa.exe", erro)
        self.assertIn("lista conhecida", erro)


# Lancador importado do arquivo, igual ao aplicativo.
spec_lanc = importlib.util.spec_from_loader(
    "lancador",
    SourceFileLoader("lancador", os.path.join(ROOT, "lancador.py")))
lanc = importlib.util.module_from_spec(spec_lanc)
spec_lanc.loader.exec_module(lanc)


class TestLancadorPecasInternas(unittest.TestCase):
    """_internal mora na pasta de dados, montado pelo lancador."""

    def _pacote(self, pasta, conteudo=b"exe-de-verdade"):
        import zipfile
        caminho = os.path.join(pasta, "modo-foco-pacote.zip")
        with zipfile.ZipFile(caminho, "w") as zf:
            zf.writestr("ModoFoco.exe", conteudo)
            zf.writestr("_internal/python313.dll", b"dll")
        return caminho

    def test_monta_na_pasta_de_dados_e_reutiliza(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            pacote = self._pacote(tmp)
            base = os.path.join(tmp, "AppData", "ModoFoco",
                                "_internal")
            exe = lanc.montar_pecas(pacote, base)
            self.assertTrue(os.path.isfile(exe))
            self.assertTrue(exe.startswith(base))
            # Segunda abertura: ja montado, nao extrai de novo.
            marca = os.path.getmtime(exe)
            self.assertEqual(lanc.montar_pecas(pacote, base), exe)
            self.assertEqual(os.path.getmtime(exe), marca)

    def test_peca_apagada_remonta_sozinha(self):
        import shutil
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            pacote = self._pacote(tmp)
            base = os.path.join(tmp, "_internal")
            exe = lanc.montar_pecas(pacote, base)
            shutil.rmtree(os.path.dirname(exe))
            exe2 = lanc.montar_pecas(pacote, base)
            self.assertTrue(os.path.isfile(exe2))

    def test_pacote_novo_monta_pasta_nova_e_limpa_antiga(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            base = os.path.join(tmp, "_internal")
            exe1 = lanc.montar_pecas(self._pacote(tmp, b"v1"),
                                     base)
            pacote2 = self._pacote(tmp, b"v2-diferente")
            exe2 = lanc.montar_pecas(pacote2, base)
            self.assertNotEqual(os.path.dirname(exe1),
                                os.path.dirname(exe2))
            removidas = lanc.limpar_pecas_antigas(
                base, lanc.identidade_pacote(pacote2))
            self.assertEqual(len(removidas), 1)
            self.assertFalse(os.path.exists(os.path.dirname(exe1)))
            self.assertTrue(os.path.isfile(exe2))

    def test_item_fora_da_pasta_e_recusado(self):
        import tempfile
        import zipfile
        with tempfile.TemporaryDirectory() as tmp:
            caminho = os.path.join(tmp, "pacote.zip")
            with zipfile.ZipFile(caminho, "w") as zf:
                zf.writestr("ModoFoco.exe", b"exe")
                zf.writestr("../fora.txt", b"x")
            with self.assertRaises(ValueError):
                lanc.montar_pecas(caminho,
                                  os.path.join(tmp, "_internal"))
            self.assertFalse(os.path.exists(
                os.path.join(tmp, "fora.txt")))

    def test_pasta_pecas_junto_dos_dados(self):
        self.assertEqual(
            lanc.pasta_pecas({"APPDATA": "C:/Users/x/AppData/Roaming"}),
            os.path.join("C:/Users/x/AppData/Roaming", "ModoFoco",
                         "_internal"))
        # Sem APPDATA, reserva do lado do executavel, sem falhar.
        self.assertEqual(
            lanc.pasta_pecas({}, pasta_executavel="C:/Apps"),
            os.path.join("C:/Apps", "_internal"))


class TestRemocaoCompleta(unittest.TestCase):
    """Botao vermelho: plano so com caminho conhecido."""

    def _dados(self, tmp):
        dados = os.path.join(tmp, "ModoFoco")
        os.makedirs(os.path.join(dados, "_internal", "abc"))
        for nome in mf.ARQUIVOS_DADOS:
            with open(os.path.join(dados, nome), "w") as fh:
                fh.write("{}")
        return dados

    def test_guardar_perfis_so_pecas_e_atalho(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            dados = self._dados(tmp)
            atalho = os.path.join(tmp, "Modo Foco.lnk")
            open(atalho, "w").close()
            plano = mf.plano_remocao_completa(
                dados, apagar_dados=False, atalhos=[atalho])
            self.assertIn(os.path.join(dados, "_internal"), plano)
            self.assertIn(atalho, plano)
            self.assertNotIn(os.path.join(dados, "perfis.json"),
                             plano)

    def test_apagar_tudo_inclui_dados_conhecidos(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            dados = self._dados(tmp)
            plano = mf.plano_remocao_completa(
                dados, apagar_dados=True)
            for nome in mf.ARQUIVOS_DADOS:
                self.assertIn(os.path.join(dados, nome), plano)
            self.assertNotIn(dados, plano)

    def test_atalho_desconhecido_nao_entra(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            dados = self._dados(tmp)
            outro = os.path.join(tmp, "Outro.lnk")
            open(outro, "w").close()
            plano = mf.plano_remocao_completa(
                dados, apagar_dados=True, atalhos=[outro])
            self.assertNotIn(outro, plano)

    def test_script_espera_fechar_e_manda_para_lixeira(self):
        script = mf.script_remocao_apos_fechar(
            4242, ["C:/Users/x/AppData/Roaming/ModoFoco/_internal"])
        self.assertIn("4242", script)
        self.assertIn("Get-Process", script)
        self.assertIn("SHFileOperationW", script)
        self.assertIn("0x0040", script)  # ALLOWUNDO: Lixeira
        self.assertNotIn("Remove-Item -LiteralPath $caminho",
                         script)

    def test_dois_botoes_vermelhos_em_configuracoes(self):
        with open(os.path.join(ROOT, "modo_foco.pyw"),
                  encoding="utf-8") as fh:
            fonte = fh.read()
        self.assertIn("Desinstalar o Modo Foco", fonte)
        self.assertIn("Limpar perfis e configurações", fonte)
        self.assertNotIn("Remover tudo deste computador", fonte)
        self.assertIn('style="Danger.TButton"', fonte)
        self.assertIn("config_desinstalar", fonte)
        self.assertIn("config_limpar_dados", fonte)
        self.assertIn("command=self._desinstalar", fonte)
        self.assertIn("command=self._limpar_dados", fonte)

    def test_limpar_so_dados_conhecidos(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            dados = self._dados(tmp)
            plano = mf.plano_limpeza_dados(dados)
            for nome in mf.ARQUIVOS_DADOS:
                self.assertIn(os.path.join(dados, nome), plano)
            # Formatar nao desinstala: pecas ficam.
            self.assertNotIn(os.path.join(dados, "_internal"),
                             plano)
            self.assertNotIn(dados, plano)

    def test_desinstalar_inclui_pecas_dados_e_atalho(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            dados = self._dados(tmp)
            atalho = os.path.join(tmp, "Modo Foco.lnk")
            open(atalho, "w").close()
            plano = mf.plano_desinstalacao(
                dados, atalhos=[atalho])
            self.assertIn(os.path.join(dados, "_internal"), plano)
            self.assertIn(atalho, plano)
            for nome in mf.ARQUIVOS_DADOS:
                self.assertIn(os.path.join(dados, nome), plano)

    def test_executavel_desinstalar_so_o_conhecido(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            exe = os.path.join(tmp, "ModoFoco.exe")
            open(exe, "w").close()
            self.assertEqual(
                mf.executavel_para_desinstalar(exe), exe)
            outro = os.path.join(tmp, "Outro.exe")
            open(outro, "w").close()
            self.assertIsNone(
                mf.executavel_para_desinstalar(outro))
            self.assertIsNone(mf.executavel_para_desinstalar(None))
            self.assertIsNone(mf.executavel_para_desinstalar(
                os.path.join(tmp, "ModoFoco.exe", "x")))


class TestComportamentoJanela(unittest.TestCase):
    """Minimizar fica na barra; fechar vai para os ocultos."""

    def test_padrao_novo(self):
        comportamento = mf.comportamento_janela({})
        self.assertFalse(comportamento["minimizar_ocultos"])
        self.assertTrue(comportamento["fechar_ocultos"])

    def test_escolha_antiga_de_minimizar_e_mantida(self):
        comportamento = mf.comportamento_janela(
            {"minimizar_ocultos": True})
        self.assertTrue(comportamento["minimizar_ocultos"])

    def test_desligar_fechar_ocultos_e_respeitado(self):
        comportamento = mf.comportamento_janela(
            {"fechar_ocultos": False})
        self.assertFalse(comportamento["fechar_ocultos"])

    def test_sem_nome_de_aplicativo_de_conversa(self):
        # O comportamento e descrito, nunca comparado a um
        # aplicativo especifico em texto ou codigo.
        for nome in ("modo_foco.pyw", "lancador.py", "README.md"):
            with open(os.path.join(ROOT, nome),
                      encoding="utf-8") as fh:
                fonte = fh.read().lower()
            trecho = fonte[fonte.find("minimizar fica"):]
            self.assertNotIn("whatsapp", trecho[:2000], nome)


class TestAuditoriaConfiguracoes(unittest.TestCase):
    """Defeitos claros da auditoria de configuracoes que se
    barram: limpar nao pode ser anulado por copia antiga."""

    def test_limpar_leva_copia_antiga_da_pasta_do_app(self):
        import tempfile
        with tempfile.TemporaryDirectory() as dados, \
                tempfile.TemporaryDirectory() as app:
            for pasta in (dados, app):
                with open(os.path.join(pasta, "perfis.json"),
                          "w", encoding="utf-8") as fh:
                    fh.write("{}")
            plano = mf.plano_limpeza_dados(dados, app)
            self.assertIn(os.path.join(dados, "perfis.json"), plano)
            self.assertIn(os.path.join(app, "perfis.json"), plano)
            plano = mf.plano_desinstalacao(dados, pasta_app=app)
            self.assertIn(os.path.join(app, "perfis.json"), plano)


class TestValvulaEscape(unittest.TestCase):
    def _rajada_erro(self, v, chave="x", base=0,
                     parte="limitador"):
        evento = None
        for i in range(5):
            evento = v.registrar_erro(
                chave, base + i, impede_vigilancia=True,
                parte=parte) or evento
        return evento

    def test_ligada_por_padrao_e_desligada_nao_age(self):
        self.assertTrue(mf.valvula_ligada({}))
        self.assertFalse(mf.valvula_ligada(
            {"valvula_escape_ligada": False}))
        v = mf.ValvulaEscape(ligada=False)
        for i in range(60):
            self.assertIsNone(v.registrar_erro(
                "x", i, impede_vigilancia=True, parte="vigilancia"))
        self.assertIsNone(v.conferir_fechamento("desconhecido.exe"))

    def test_erro_ignora_9_e_desliga_na_decima(self):
        v = mf.ValvulaEscape()
        for i in range(60):
            self.assertIsNone(v.registrar_erro(
                "x", i, impede_vigilancia=False))
        v = mf.ValvulaEscape()
        for i in range(4):
            self.assertIsNone(v.registrar_erro(
                "x", i * 10, impede_vigilancia=True))
        evento = v.registrar_erro("x", 40, impede_vigilancia=True)
        # Primeiro problema: ignorado, nada desliga, aviso depois.
        self.assertEqual(evento["acao"], "ignorar")
        self.assertTrue(evento["ignorado"])
        self.assertEqual(evento["vezes"], 1)
        self.assertFalse(evento["grave"])
        self.assertIn("Ignorei", evento["motivo"])
        # Problemas 2 a 9: continua ignorando.
        for vez in range(2, 10):
            evento = self._rajada_erro(v, base=vez * 100)
            self.assertEqual(evento["acao"], "ignorar")
            self.assertEqual(evento["vezes"], vez)
        # Decima vez do mesmo problema: desliga so o limitador.
        evento = self._rajada_erro(v, base=1000)
        self.assertEqual(evento["acao"], "limitador")
        self.assertFalse(evento["ignorado"])
        self.assertEqual(evento["vezes"], 10)
        self.assertFalse(evento["grave"])
        # Conta zerada: problema novo recomeca do 1.
        evento = self._rajada_erro(v, base=2000)
        self.assertEqual(evento["vezes"], 1)
        # Fora da janela nao soma rajada.
        v2 = mf.ValvulaEscape()
        for i in range(5):
            evento = v2.registrar_erro(
                "x", i * 100, impede_vigilancia=True)
        self.assertIsNone(evento)

    def test_erro_da_vigilancia_decima_desliga_foco_sem_popup(self):
        v = mf.ValvulaEscape()
        for vez in range(1, 10):
            evento = self._rajada_erro(
                v, chave="g", base=vez * 100, parte="vigilancia")
            self.assertEqual(evento["acao"], "ignorar")
            self.assertFalse(evento["grave"])
        evento = self._rajada_erro(
            v, chave="g", base=1000, parte="vigilancia")
        self.assertEqual(evento["acao"], "foco")
        self.assertFalse(evento["grave"])

    def test_erro_do_fundo_decima_desliga_afinidade_e_disco(self):
        v = mf.ValvulaEscape()
        for vez in range(1, 11):
            evento = self._rajada_erro(
                v, chave="fundo:x", base=vez * 100, parte="fundo")
        self.assertEqual(evento["acao"], "fundo")
        self.assertIn("poucos núcleos", evento["motivo"])

    def test_problemas_diferentes_nao_somam(self):
        v = mf.ValvulaEscape()
        for vez in range(9):
            self._rajada_erro(v, chave="a", base=vez * 100)
        evento = self._rajada_erro(v, chave="b", base=1000)
        self.assertEqual(evento["vezes"], 1)
        self.assertEqual(evento["acao"], "ignorar")

    def test_renascendo_ignora_9_desiste_na_decima(self):
        v = mf.ValvulaEscape()
        evento = None
        for rajada in range(10):
            for i in range(4):
                self.assertIsNone(v.registrar_renascimento(
                    "node.exe", rajada * 100 + i * 10))
            evento = v.registrar_renascimento(
                "node.exe", rajada * 100 + 40)
            if rajada < 9:
                self.assertEqual(evento["acao"], "ignorar")
                self.assertEqual(evento["vezes"], rajada + 1)
        self.assertEqual(evento["acao"], "desistir")
        self.assertEqual(evento["vezes"], 10)
        self.assertFalse(evento["grave"])

    def test_recusa_so_mais_da_metade_e_decima_desliga(self):
        v = mf.ValvulaEscape()
        self.assertIsNone(v.registrar_recusas_teto(1, 4))
        self.assertIsNone(v.registrar_recusas_teto(2, 4))
        self.assertIsNone(v.registrar_recusas_teto(0, 0))
        # Recusa isolada e normal: 1 de 1 e 2 de 2 nao contam.
        self.assertIsNone(v.registrar_recusas_teto(1, 1))
        self.assertIsNone(v.registrar_recusas_teto(2, 2))
        for vez in range(1, 10):
            evento = v.registrar_recusas_teto(3, 4)
            self.assertEqual(evento["acao"], "ignorar")
            self.assertEqual(evento["vezes"], vez)
            # Mesmo episodio persistente nao conta de novo a
            # cada ciclo: so episodio novo soma.
            self.assertIsNone(v.registrar_recusas_teto(3, 4))
            self.assertIsNone(v.registrar_recusas_teto(0, 4))
        evento = v.registrar_recusas_teto(3, 4)
        self.assertEqual(evento["acao"], "limitador")
        self.assertEqual(evento["vezes"], 10)

    def test_cpu_propria_janela_10_de_30_desliga_na_hora(self):
        # Desenho do Josue: ligou o foco, espera 1 minuto,
        # verifica 30 segundos a cada segundo; 10 de 30 acima
        # do limite desliga na hora, sem 10 problemas ignorados.
        v = mf.ValvulaEscape()
        self.assertIsNone(v.registrar_cpu_propria(50, 0))
        self.assertIsNone(v.registrar_cpu_propria(50, 59))
        for segundo in range(9):
            self.assertIsNone(
                v.registrar_cpu_propria(15, 60 + segundo))
        evento = v.registrar_cpu_propria(15, 69)
        self.assertEqual(evento["acao"], "foco")
        self.assertTrue(evento["grave"])
        self.assertFalse(evento["ignorado"])
        self.assertEqual(evento["vezes"], 10)
        self.assertIn("10 de 10 verificações", evento["motivo"])
        # Janela com 9 de 30 nao desliga; espera 1 minuto e a
        # janela seguinte comeca limpa.
        v2 = mf.ValvulaEscape()
        v2.registrar_cpu_propria(5, 0)
        for segundo in range(30):
            uso = 15 if segundo < 9 else 2
            self.assertIsNone(
                v2.registrar_cpu_propria(uso, 60 + segundo))
        self.assertIsNone(v2.registrar_cpu_propria(50, 120))
        self.assertIsNone(v2.registrar_cpu_propria(50, 149))
        for segundo in range(9):
            self.assertIsNone(
                v2.registrar_cpu_propria(15, 150 + segundo))
        self.assertEqual(
            v2.registrar_cpu_propria(15, 159)["acao"], "foco")
        # Amostra mais rapida que 1 por segundo nao conta duas.
        v3 = mf.ValvulaEscape()
        v3.registrar_cpu_propria(15, 0)
        for fracao in range(40):
            evento = v3.registrar_cpu_propria(
                15, 60 + fracao * 0.25)
        self.assertIsNone(evento)
        # Limite escolhido vale; faixa sensata 1 a 50, padrao 10.
        v4 = mf.ValvulaEscape(limite_cpu_percent=20)
        v4.registrar_cpu_propria(15, 0)
        for segundo in range(30):
            self.assertIsNone(
                v4.registrar_cpu_propria(15, 60 + segundo))
        self.assertEqual(mf.valvula_cpu_percent({}), 10.0)
        self.assertEqual(mf.valvula_cpu_percent(
            {"valvula_cpu_propria_percent": "7,5"}), 7.5)
        self.assertEqual(mf.clamp_valvula_cpu_percent(0), 1.0)
        self.assertEqual(mf.clamp_valvula_cpu_percent(99), 50.0)
        self.assertEqual(mf.clamp_valvula_cpu_percent("x"), 10.0)
        # Desligada, janela nenhuma age.
        v5 = mf.ValvulaEscape(ligada=False)
        for quando in (0, 60, 61, 200):
            self.assertIsNone(v5.registrar_cpu_propria(90, quando))

    def test_fechamento_fora_da_lista_ignora_9_decima_desliga(self):
        v = mf.ValvulaEscape()
        self.assertIsNone(v.conferir_fechamento("chrome.exe"))
        self.assertIsNone(v.conferir_fechamento("webview2:claude.exe"))
        for vez in range(1, 10):
            evento = v.conferir_fechamento("jogo-novo.exe")
            self.assertEqual(evento["acao"], "ignorar")
            self.assertTrue(evento["ignorado"])
            self.assertEqual(evento["vezes"], vez)
            self.assertIn("jogo-novo.exe", evento["motivo"])
            self.assertIn("Não fechei", evento["motivo"])
        evento = v.conferir_fechamento("jogo-novo.exe")
        self.assertEqual(evento["acao"], "tudo")
        self.assertEqual(evento["vezes"], 10)
        self.assertFalse(evento["grave"])
        self.assertFalse(mf.pode_fechar_pela_valvula("explorer.exe"))

    def test_registro_linhas(self):
        self.assertIn("nunca precisou",
                      mf.linhas_registro_valvula([])[0])
        linhas = mf.linhas_registro_valvula(
            [{"quando": 0, "motivo": "ignorei o problema"}])
        self.assertIn("ignorei o problema", linhas[0])


class TestVinculoProcesso(unittest.TestCase):
    def test_normaliza_e_recusa_caminho_e_perfil_sumido(self):
        vinculos = mf.normalizar_vinculos_processo(
            {"BF4.EXE": "Battlefield solo",
             "C:/jogos/x.exe": "Battlefield solo",
             "y.exe": "Perfil que nao existe",
             "semextensao": "Battlefield solo"},
            ["Battlefield solo"])
        self.assertEqual(vinculos, {"bf4.exe": "Battlefield solo"})

    def test_pergunta_toda_vez_que_abrir(self):
        vinculos = {"bf4.exe": "Battlefield solo"}
        # Primeira foto: ja estava aberto, nao oferece.
        self.assertEqual(mf.vinculos_que_abriram(
            None, {"bf4.exe"}, vinculos), [])
        self.assertEqual(mf.vinculos_que_abriram(
            set(), {"bf4.exe"}, vinculos),
            [("bf4.exe", "Battlefield solo")])
        # Continuou aberto: nao repete. Fechou e abriu: pergunta.
        self.assertEqual(mf.vinculos_que_abriram(
            {"bf4.exe"}, {"bf4.exe"}, vinculos), [])
        self.assertEqual(mf.vinculos_que_abriram(
            set(), {"bf4.exe"}, vinculos),
            [("bf4.exe", "Battlefield solo")])

    def test_prioridade_ligada_vem_junto(self):
        dados = {"profiles": {"Jogo": {}, "Estudo": {}},
                 "links": {"Battlefield solo": ["Jogo", "Sumido"]}}
        self.assertEqual(
            mf.prioridades_ligadas_ao_perfil(
                dados, "Battlefield solo"), ["Jogo"])


class TestAfinidadeDisco(unittest.TestCase):
    def test_opcoes_pelos_nucleos_reais(self):
        self.assertEqual(mf.opcoes_nucleos_fundo(8),
                         [1, 2, 3, 4, 5, 6, 7])
        self.assertEqual(mf.opcoes_nucleos_fundo(1), [1])
        self.assertEqual(mf.clamp_nucleos_fundo(99, 8), 7)
        self.assertEqual(mf.clamp_nucleos_fundo(0, 8), 1)
        self.assertEqual(mf.clamp_nucleos_fundo("x", 8), 2)

    def test_mascara_nunca_ocupa_tudo_nem_inventa(self):
        # 8 fisicos, 16 logicos, 2 nucleos de fundo = 4 logicos.
        mascara = mf.mascara_nucleos_fundo(2, 8, 16)
        self.assertEqual(bin(mascara).count("1"), 4)
        self.assertEqual(mascara, 0b1111 << 12)
        mascara = mf.mascara_nucleos_fundo(7, 8, 16)
        self.assertLess(bin(mascara).count("1"), 16)
        self.assertEqual(mf.mascara_nucleos_fundo(2, 1, 1), 1)


class TestAssistenteInicial(unittest.TestCase):
    def test_instalacao_pura_ve_tudo(self):
        etapas = mf.etapas_assistente(None, instalacao_pura=True)
        self.assertEqual(len(etapas), len(mf.ETAPAS_ASSISTENTE))

    def test_atualizacao_ve_so_o_que_mudou(self):
        etapas = mf.etapas_assistente("1.13.0.0")
        chaves = [e["chave"] for e in etapas]
        self.assertEqual(
            chaves,
            ["vinculo_processo", "vinculo_prioridade",
             "afinidade", "prioridade_disco",
             "valvula_ligar", "valvula_protecoes",
             "valvula_fechamento", "valvula_registro"])

    def test_ja_viu_tudo_nao_incomoda(self):
        self.assertEqual(mf.etapas_assistente("1.14.0.0"), [])
        self.assertEqual(mf.etapas_assistente("9.0.0.0"), [])

    def test_versao_guardada_nao_repete(self):
        etapas = mf.etapas_assistente("1.13.0.0")
        # Build ainda na versao antiga apresentando recurso da
        # proxima nao grava versao futura: a apresentacao de
        # verdade acontece quando a versao nova sair.
        guardada = mf.versao_apresentada_apos(
            etapas, versao_atual="1.13.0.0")
        self.assertEqual(guardada, "1.13.0.0")
        guardada = mf.versao_apresentada_apos(
            etapas, versao_atual="1.14.0.0")
        self.assertEqual(mf.etapas_assistente(guardada), [])


class TestAssistenteDentroDaJanela(unittest.TestCase):
    """Pedido do Josue: assistente dentro da propria janela, na
    frente do aplicativo, nunca janela separada nem aba nova."""

    def test_sem_janela_separada(self):
        import inspect
        fonte = inspect.getsource(mf.ModoFoco._abrir_assistente)
        self.assertNotIn("Toplevel", fonte)
        # Painel filho da janela principal, sobre as abas.
        self.assertIn("tk.Frame(\n            self,", fonte)
        self.assertIn("painel.place(", fonte)
        self.assertIn("painel.lift()", fonte)

    def test_botoes_e_comportamento_mantidos(self):
        import inspect
        fonte = inspect.getsource(mf.ModoFoco._abrir_assistente)
        for texto in ("Pular assistente", "Pular etapa",
                      "Continuar", "Concluir",
                      "assistente_versao_apresentada",
                      "self.notebook.select(aba)"):
            self.assertIn(texto, fonte)

    def test_toda_etapa_mostra_uma_aba_que_existe(self):
        abas = {"Foco", "Prioridade", "Limitador de CPU",
                "Válvula de escape", "Configurações",
                "Novidades", "Ajuda"}
        for etapa in mf.ETAPAS_ASSISTENTE:
            self.assertIn(etapa["aba"], abas, etapa["chave"])
            self.assertTrue(etapa["titulo"].strip())
            self.assertTrue(etapa["texto"].strip())


class TestAtalhoDentroDaJanela(unittest.TestCase):
    """Pedido do Josue: pergunta do atalho tambem dentro da
    propria janela, igual ao assistente, um de cada vez."""

    def test_sem_janela_separada(self):
        import inspect
        fonte = inspect.getsource(mf.ModoFoco.ask_shortcut)
        self.assertNotIn("Toplevel", fonte)
        self.assertIn("tk.Frame(\n            self,", fonte)
        self.assertIn("painel.place(", fonte)
        self.assertIn("painel.lift()", fonte)

    def test_botoes_e_comportamento_mantidos(self):
        import inspect
        fonte = inspect.getsource(mf.ModoFoco.ask_shortcut)
        for texto in ('"Sim"', '"Não"',
                      '"Não perguntar novamente"',
                      "Área de Trabalho"):
            self.assertIn(texto, fonte)
        resposta = inspect.getsource(mf.ModoFoco._resposta_atalho)
        self.assertIn("nao_perguntar_atalho", resposta)
        self.assertIn("write_shortcut", resposta)

    def test_um_de_cada_vez_assistente_primeiro(self):
        import inspect
        abertura = inspect.getsource(mf.ModoFoco.__init__)
        self.assertLess(
            abertura.index("_assistente_inicial_se_preciso"),
            abertura.index("offer_desktop_shortcut"))
        atalho = inspect.getsource(mf.ModoFoco.ask_shortcut)
        self.assertIn("_fila_paineis_internos", atalho)
        self.assertIn("_proximo_painel_interno", atalho)
        assistente = inspect.getsource(mf.ModoFoco._abrir_assistente)
        self.assertIn("_fila_paineis_internos", assistente)
        self.assertIn("_proximo_painel_interno", assistente)


class TestAssistenteItemPorItem(unittest.TestCase):
    """Desenho do Josue: Continuar explica a proxima coisa da
    mesma aba, um item por vez; Pular etapa pula a aba inteira;
    Pular assistente encerra tudo."""

    def test_continuar_avanca_item_dentro_da_aba(self):
        itens = mf.etapas_assistente(None, instalacao_pura=True)
        destino = mf.proximo_item_assistente(itens, 0)
        self.assertEqual(destino, 1)
        self.assertEqual(itens[destino]["aba"], itens[0]["aba"])
        self.assertNotEqual(itens[destino]["chave"],
                            itens[0]["chave"])
        # Ultimo item: Continuar conclui.
        self.assertIsNone(
            mf.proximo_item_assistente(itens, len(itens) - 1))

    def test_pular_etapa_salta_a_aba_inteira(self):
        itens = mf.etapas_assistente(None, instalacao_pura=True)
        destino = mf.pular_aba_assistente(itens, 0)
        self.assertEqual(itens[0]["aba"], "Foco")
        self.assertEqual(itens[destino]["aba"], "Prioridade")
        # Pulou todos os itens da Foco de uma vez.
        self.assertEqual(
            destino,
            sum(1 for i in itens if i["aba"] == "Foco"))
        # Na ultima aba, pular encerra.
        self.assertIsNone(
            mf.pular_aba_assistente(itens, len(itens) - 1))

    def test_pular_na_atualizacao_tambem_salta_a_aba(self):
        itens = mf.etapas_assistente("1.13.0.0")
        destino = mf.pular_aba_assistente(itens, 0)
        self.assertEqual(itens[destino]["aba"],
                         "Limitador de CPU")
        destino = mf.pular_aba_assistente(itens, destino)
        self.assertEqual(itens[destino]["aba"],
                         "Válvula de escape")
        self.assertIsNone(mf.pular_aba_assistente(itens, destino))

    def test_posicao_na_aba(self):
        itens = mf.etapas_assistente(None, instalacao_pura=True)
        posicao, total = mf.posicao_na_aba_assistente(itens, 0)
        self.assertEqual(posicao, 1)
        self.assertEqual(
            total, sum(1 for i in itens if i["aba"] == "Foco"))
        self.assertGreaterEqual(total, 5)

    def test_cobre_todas_as_abas_e_pecas_novas(self):
        itens = mf.etapas_assistente(None, instalacao_pura=True)
        self.assertEqual(
            {i["aba"] for i in itens},
            {"Foco", "Prioridade", "Limitador de CPU",
             "Válvula de escape", "Configurações",
             "Novidades", "Ajuda"})
        chaves = {i["chave"] for i in itens}
        for chave in ("vinculo_processo", "vinculo_prioridade",
                      "afinidade", "prioridade_disco",
                      "valvula_ligar", "valvula_fechamento",
                      "foco_ativar", "config_limpar_desinstalar"):
            self.assertIn(chave, chaves)
        # Itens da mesma aba vem juntos: pular a aba nao volta
        # para ela depois.
        vistas = []
        for item in itens:
            if not vistas or vistas[-1] != item["aba"]:
                self.assertNotIn(item["aba"], vistas)
                vistas.append(item["aba"])

    def test_botoes_ligados_na_navegacao_certa(self):
        import inspect
        fonte = inspect.getsource(mf.ModoFoco._abrir_assistente)
        self.assertIn("proximo_item_assistente", fonte)
        self.assertIn("pular_aba_assistente", fonte)
        self.assertIn(
            'pular_etapa = botao("Pular etapa", pular_aba)', fonte)
        self.assertIn(
            'pular_tudo = botao("Pular assistente", encerrar)',
            fonte)


class TestArquivosDeTesteManuais(unittest.TestCase):
    """Testes manuais do Josue: arquivo unico, fora da
    instalacao, sem tocar em dado real."""

    def _fonte(self, nome):
        caminho = os.path.join(ROOT, "tests", "manuais", nome)
        self.assertTrue(os.path.exists(caminho), nome)
        with open(caminho, encoding="utf-8") as fh:
            return fh.read()

    def test_teste_assistente_isolado(self):
        fonte = self._fonte("teste-assistente-inicial.pyw")
        self.assertIn("APPDATA", fonte)
        self.assertIn("mkdtemp", fonte)
        for texto in ("Pular etapa", "Pular assistente",
                      "Continuar", "Reapresentar tudo",
                      "proximo_item_assistente",
                      "pular_aba_assistente"):
            self.assertIn(texto, fonte)

    def test_teste_valvula_e_disco_completo(self):
        fonte = self._fonte("teste-valvula-e-disco.pyw")
        self.assertIn("APPDATA", fonte)
        for texto in ("ValvulaEscape", "registrar_erro",
                      "registrar_renascimento",
                      "registrar_recusas_teto",
                      "registrar_cpu_propria",
                      "conferir_fechamento",
                      "prioridade_disco_atual",
                      "definir_prioridade_disco",
                      "SIMULADO", "PASSOU", "NÃO PASSOU",
                      "teste-valvula-e-disco.txt", "startfile",
                      "matar_filhos"):
            self.assertIn(texto, fonte)

    def test_workflow_barra_arquivos_de_teste(self):
        caminho = os.path.join(
            ROOT, ".github", "workflows", "release.yml")
        with open(caminho, encoding="utf-8") as fh:
            workflow = fh.read()
        for nome in ("teste-limitador", "teste-perfil",
                     "teste-assistente", "teste-valvula",
                     "teste-tudo"):
            self.assertIn(nome, workflow)


class TestGanchoTesteValvulaReal(unittest.TestCase):
    """Gancho do teste real: so com o arquivo de teste ao lado,
    comando fresco de lista fechada, restaurar limitado."""

    def _comando(self, **extra):
        dados = {"magia": mf.TESTE_VALVULA_MAGIA,
                 "acao": "erro_limitador",
                 "nonce": "12345678abcdef", "quando": 1000.0}
        dados.update(extra)
        return dados

    def test_so_acorda_com_arquivo_de_teste_ao_lado(self):
        import tempfile
        with tempfile.TemporaryDirectory() as pasta:
            self.assertFalse(
                mf.gancho_teste_valvula_ativo(pasta))
            with open(os.path.join(
                    pasta, mf.TESTE_VALVULA_ARQUIVO), "w") as fh:
                fh.write("teste")
            self.assertTrue(mf.gancho_teste_valvula_ativo(pasta))

    def test_comando_valido_e_recusas(self):
        self.assertEqual(
            mf.validar_comando_teste_valvula(self._comando(), 1010),
            "erro_limitador")
        for ruim in (self._comando(magia="outra"),
                     self._comando(acao="apagar_tudo"),
                     self._comando(nonce="curto"),
                     self._comando(quando=0),
                     self._comando(quando="ontem"),
                     None, "texto"):
            self.assertIsNone(
                mf.validar_comando_teste_valvula(ruim, 1010), ruim)

    def test_restaurar_so_tres_chaves_e_registro_limitado(self):
        bom = {"config_restaurar": {
                   "limitador_cpu_ligado": True,
                   "prioridade_disco_ligada": False,
                   "valvula_escape_ligada": True},
               "registro_antes": [{"quando": 1, "tipo": "x",
                                   "motivo": "m", "grave": True}],
               "pendentes_antes": ["aviso"]}
        limpo = mf.restaurar_config_teste_valido(bom)
        self.assertTrue(limpo["config"]["limitador_cpu_ligado"])
        self.assertEqual(limpo["pendentes"], ["aviso"])
        for ruim in ({}, {"config_restaurar": {
                          "limitador_cpu_ligado": "sim"}},
                     dict(bom, registro_antes=[{}] * 51),
                     dict(bom, pendentes_antes=["x"] * 11)):
            self.assertIsNone(
                mf.restaurar_config_teste_valido(ruim), ruim)

    def test_arquivo_de_teste_real_completo(self):
        caminho = os.path.join(ROOT, "tests", "manuais", "teste-valvula-real.pyw")
        self.assertTrue(os.path.exists(caminho))
        with open(caminho, encoding="utf-8") as fh:
            fonte = fh.read()
        for texto in ("askokcancel", "erro_limitador",
                      "erro_vigilancia", "fechamento_fora",
                      "restaurar_config", "prioridade_disco_atual",
                      "teste-valvula-real.txt", "startfile",
                      "matar_filho", "PASSOU", "NÃO PASSOU"):
            self.assertIn(texto, fonte)


class TestTesteUmClique(unittest.TestCase):
    """Um clique: snapshot limitado, gancho acorda com o
    arquivo novo e o arquivo faz tudo sozinho."""

    def test_gancho_acorda_com_arquivo_um_clique(self):
        import tempfile
        with tempfile.TemporaryDirectory() as pasta:
            self.assertFalse(
                mf.gancho_teste_valvula_ativo(pasta))
            with open(os.path.join(
                    pasta, mf.TESTE_UM_CLIQUE_ARQUIVO), "w") as fh:
                fh.write("teste")
            self.assertTrue(mf.gancho_teste_valvula_ativo(pasta))

    def test_acoes_novas_na_lista_fechada(self):
        for acao in ("preparar_teste", "religar_teste",
                     "desativar_teste", "restaurar_tudo"):
            dados = {"magia": mf.TESTE_VALVULA_MAGIA,
                     "acao": acao, "nonce": "12345678abcdef",
                     "quando": 1000.0}
            self.assertEqual(
                mf.validar_comando_teste_valvula(dados, 1010),
                acao)

    def test_snapshot_so_chaves_da_lista(self):
        bom = {"config_antes": {
                   "limitador_cpu_ligado": True,
                   "limitador_cpu_percent": 6.2,
                   "limitador_cpu_opcao": "Personalizado",
                   "perfil_foco_selecionado": None},
               "registro_antes": [], "pendentes_antes": [],
               "perfil_antes": "Estudo"}
        limpo = mf.config_teste_um_clique_valida(bom)
        self.assertTrue(limpo["config"]["limitador_cpu_ligado"])
        self.assertIsNone(
            limpo["config"]["perfil_foco_selecionado"])
        self.assertEqual(limpo["perfil"], "Estudo")
        for ruim in (
                {},
                {"config_antes": {
                    "limitador_cpu_ligado": "sim"},
                 "registro_antes": [], "pendentes_antes": []},
                {"config_antes": {
                    "limitador_cpu_percent": 99999},
                 "registro_antes": [], "pendentes_antes": []},
                dict(bom, registro_antes=[{}] * 51),
                dict(bom, perfil_antes="x" * 201)):
            self.assertIsNone(
                mf.config_teste_um_clique_valida(ruim), ruim)

    def test_arquivo_um_clique_completo(self):
        caminho = os.path.join(ROOT, "tests", "manuais", "teste-tudo-um-clique.pyw")
        self.assertTrue(os.path.exists(caminho))
        with open(caminho, encoding="utf-8") as fh:
            fonte = fh.read()
        for texto in ("preparar_teste", "religar_teste",
                      "desativar_teste", "restaurar_tudo",
                      "erro_limitador", "erro_vigilancia",
                      "fechamento_fora", "cpu_propria",
                      "prioridade_disco_atual",
                      "teste-tudo-um-clique.txt", "startfile",
                      "matar_filho", "PASSOU", "NÃO PASSOU",
                      "garantir_aplicativo",
                      "restaurar_pendente_antigo"):
            self.assertIn(texto, fonte)
        # Um clique de verdade: nenhum dialogo pedindo
        # confirmacao item a item.
        self.assertNotIn("askokcancel", fonte)
        self.assertNotIn("askyesno", fonte)

    def test_abertura_adiada_so_com_marca_e_arquivo(self):
        import tempfile
        with tempfile.TemporaryDirectory() as pasta:
            ambiente = {mf.TESTE_UM_CLIQUE_AMBIENTE: "1"}
            # Marca sozinha nao adia assistente de ninguem.
            self.assertFalse(mf.teste_um_clique_adiar_abertura(
                ambiente, pasta))
            with open(os.path.join(
                    pasta, mf.TESTE_UM_CLIQUE_ARQUIVO), "w") as fh:
                fh.write("teste")
            self.assertTrue(mf.teste_um_clique_adiar_abertura(
                ambiente, pasta))
            self.assertFalse(mf.teste_um_clique_adiar_abertura(
                {}, pasta))

    def test_assistente_pendente_adiado_sem_gravar(self):
        # Cenario da Jolyne: instalacao com assistente
        # pendente, teste abre e nao pode ficar parado nele
        # nem gravar versao apresentada.
        app = types.SimpleNamespace(
            _abertura_adiada_teste=True,
            _assistente_adiado_teste=False,
            focus_active=False, config={},
            _instalacao_pura=True)
        mf.ModoFoco._assistente_inicial_se_preciso(app)
        self.assertTrue(app._assistente_adiado_teste)
        self.assertNotIn("assistente_versao_apresentada",
                         app.config)

    def test_cartao_aberto_sai_sem_responder_e_volta_depois(self):
        fechados = []
        agendados = []
        app = types.SimpleNamespace(
            _abertura_adiada_teste=False,
            _fila_paineis_internos=[lambda: None],
            _painel_assistente=object(),
            _painel_atalho=object(),
            _assistente_adiado_teste=False,
            _atalho_adiado_teste=False,
            _copias_adiadas_teste=False,
            _pendentes_adiados_teste=False,
            _aviso_pasta_adiado_teste=False,
            _atualizacao_adiada_teste=None,
            _fechar_assistente_sem_gravar=lambda: fechados.append(
                "assistente"),
            _fechar_atalho_sem_responder=lambda: fechados.append(
                "atalho"),
            write_log=lambda _texto: None,
            after=lambda atraso, funcao, *args: agendados.append(
                (atraso, funcao)))
        # Os fechadores de verdade limpam os paineis; aqui o
        # registro da chamada e a prova do caminho.
        mf.ModoFoco._adiar_cartoes_abertura_teste(app)
        self.assertTrue(app._abertura_adiada_teste)
        self.assertEqual(fechados, ["assistente", "atalho"])
        self.assertEqual(app._fila_paineis_internos, [])
        self.assertTrue(app._assistente_adiado_teste)
        self.assertTrue(app._atalho_adiado_teste)
        app._assistente_inicial_se_preciso = lambda: None
        app.offer_desktop_shortcut = lambda: None
        app._oferecer_limpeza_copias_antigas = lambda: None
        app._mostrar_pendentes_valvula = lambda: None
        app.offer_update = lambda *args: None
        app._proxima_oferta_vinculo = lambda: None
        mf.ModoFoco._liberar_cartoes_abertura_teste(app)
        self.assertFalse(app._abertura_adiada_teste)
        funcoes = [funcao for _atraso, funcao in agendados]
        self.assertIn(app._assistente_inicial_se_preciso, funcoes)
        self.assertIn(app.offer_desktop_shortcut, funcoes)

    def test_filho_recebe_appdata_real_e_espera_declarada(self):
        caminho = os.path.join(ROOT, "tests", "manuais", "teste-tudo-um-clique.pyw")
        with open(caminho, encoding="utf-8") as fh:
            fonte = fh.read()
        # Causa raiz do defeito: o filho herdava o APPDATA
        # simulado do teste, abria como instalacao nova, parava
        # no assistente e o gancho lia outra pasta.
        self.assertIn('ambiente["APPDATA"] = _APPDATA_REAL',
                      fonte)
        self.assertIn(
            "ambiente[mf.TESTE_UM_CLIQUE_AMBIENTE] = \"1\"",
            fonte)
        self.assertIn("env=ambiente", fonte)
        self.assertIn('"um_clique": True', fonte)
        self.assertIn('"liberar_abertura"', fonte)
        # Espera maior e declarada, nao desistir calado.
        self.assertIn("120,", fonte)
        self.assertIn("Ainda esperando", fonte)
        self.assertIn("processo=processo", fonte)
