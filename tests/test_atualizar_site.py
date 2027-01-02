import pathlib
import re
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).parent.parent / "scripts"))
from atualizar_site import atualizar, chave_versao  # noqa: E402

HTML_TORTO = """<select id="versao">
      <option data-tag="v1.7.2.30" value="https://x/v1.7.2.30/ModoFoco.zip">v1.7.2.30 (mais nova)</option>
      <option data-tag="v1.9.0.35" value="https://x/v1.9.0.35/ModoFoco.zip">v1.9.0.35</option>
    </select>
  <a class="baixar" id="baixar" href="https://x/v1.7.2.30/ModoFoco.zip">Baixar</a>
  <a id="baixar-zip" href="https://x/v1.7.2.30/ModoFoco.zip">zip</a>
<script>const NOTAS = {"v1.7.2.30": "antiga", };</script>"""


class TestAtualizarSite(unittest.TestCase):
    def test_versao_compara_por_numero_nao_texto(self):
        self.assertGreater(chave_versao("v1.12.0.39"),
                           chave_versao("v1.9.0.35"))
        self.assertGreater(chave_versao("v1.9.0.35"),
                           chave_versao("v1.7.2.30"))

    def test_botao_e_mais_nova_apontam_para_maior_versao(self):
        html = atualizar(HTML_TORTO, "v1.12.0.39", "nova")
        opcoes = re.findall(r'data-tag="([^"]+)"[^>]*>([^<]+)</option>',
                            html)
        self.assertEqual([o[0] for o in opcoes],
                         ["v1.12.0.39", "v1.9.0.35", "v1.7.2.30"])
        self.assertEqual(opcoes[0][1], "v1.12.0.39 (mais nova)")
        self.assertNotIn("(mais nova)", opcoes[1][1] + opcoes[2][1])
        # Botao principal baixa o executavel direto, sem extrair zip;
        # o zip da mesma versao fica no link secundario.
        self.assertIn('href="https://github.com/developer-freitas/'
                      'Modo-Foco/releases/download/v1.12.0.39/'
                      'ModoFoco.exe">Baixar', html)
        self.assertIn('id="baixar-zip" href="https://github.com/'
                      'developer-freitas/Modo-Foco/releases/download/'
                      'v1.12.0.39/ModoFoco.zip"', html)
        self.assertIn('data-zip="https://github.com/developer-freitas/'
                      'Modo-Foco/releases/download/v1.12.0.39/'
                      'ModoFoco.zip"', html)

    def test_rodar_de_novo_conserta_botao_preso(self):
        # Regressao real: botao ficou em v1.7.2.30 porque a busca nao
        # casava com <a class="baixar" id="baixar"> e falhava calada.
        html = atualizar(HTML_TORTO, "v1.9.0.35", "ja existe")
        self.assertIn('href="https://x/v1.9.0.35/ModoFoco.exe">Baixar',
                      html)
        self.assertIn('id="baixar-zip" '
                      'href="https://x/v1.9.0.35/ModoFoco.zip"', html)

    def test_botao_nunca_volta_para_zip_e_seletor_acompanha(self):
        # Regressao: caminho principal e baixar o executavel e abrir.
        # Seletor e botao sempre na mesma versao, zip so no secundario.
        html = atualizar(HTML_TORTO, "v1.12.0.39", "nova")
        botao = re.search(r'id="baixar" href="([^"]+)"', html).group(1)
        primeira = re.search(r'<option data-tag="[^"]+" value="([^"]+)"',
                             html).group(1)
        self.assertEqual(botao, primeira)
        self.assertTrue(botao.endswith("ModoFoco.exe"))
        # Versoes antigas do seletor tambem descem para executavel,
        # com o zip guardado no data-zip da propria opcao.
        self.assertIn('value="https://x/v1.9.0.35/ModoFoco.exe" '
                      'data-zip="https://x/v1.9.0.35/ModoFoco.zip"', html)

    def test_versao_so_com_executavel_nao_inventa_zip(self):
        html = atualizar(HTML_TORTO.replace(
            'value="https://x/v1.9.0.35/ModoFoco.zip"',
            'value="https://x/v1.9.0.35/ModoFoco.exe"'),
            "v1.9.0.35", "ja existe")
        self.assertNotIn('data-zip="https://x/v1.9.0.35/ModoFoco.zip"',
                         html)
        self.assertIn("hidden>zip</a>", html)

    def test_sem_link_do_zip_falha_alto(self):
        with self.assertRaises(SystemExit):
            atualizar(HTML_TORTO.replace('id="baixar-zip"',
                                         'id="outro-zip"'),
                      "v1.12.0.39", "nova")

    def test_sem_botao_falha_alto(self):
        with self.assertRaises(SystemExit):
            atualizar(HTML_TORTO.replace('id="baixar"', 'id="outro"'),
                      "v1.12.0.39", "nova")


HTML_NOVO = """<a href="https://github.com/developer-freitas/Modo-Foco/releases/download/v2.1.0.0/ModoFoco.exe"><span>Baixar v2.1.0.0</span></a>
<span class="btn-primary-meta">Grátis · 2,7 MB · v2.1.0.0</span>
<a href="https://github.com/developer-freitas/Modo-Foco/releases/download/v2.1.0.0/ModoFoco.zip">Baixar pacote .zip (v2.1.0.0)</a>
<p>Medido na v2.1.0.0 em 02/01/2027, janela aberta em meia tela.</p>"""


class TestPaginaSemSeletor(unittest.TestCase):
    def test_troca_links_e_rotulos_sem_tocar_na_medicao(self):
        html = atualizar(HTML_NOVO, "v2.2.0.0", "nota qualquer")
        self.assertIn("releases/download/v2.2.0.0/ModoFoco.exe", html)
        self.assertIn("releases/download/v2.2.0.0/ModoFoco.zip", html)
        self.assertIn("Baixar v2.2.0.0", html)
        self.assertIn("2,7 MB · v2.2.0.0</span>", html)
        self.assertIn(".zip (v2.2.0.0)", html)
        # Registro da medicao fica na versao medida.
        self.assertIn("Medido na v2.1.0.0 em 02/01/2027", html)
        self.assertNotIn("download/v2.1.0.0", html)

    def test_sem_links_de_download_falha_alto(self):
        with self.assertRaises(SystemExit):
            atualizar("<p>sem download</p>", "v2.2.0.0", "nota")


if __name__ == "__main__":
    unittest.main()
