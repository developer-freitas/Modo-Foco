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
        self.assertIn('href="https://github.com/developer-freitas/'
                      'Modo-Foco/releases/download/v1.12.0.39/'
                      'ModoFoco.zip">Baixar', html)

    def test_rodar_de_novo_conserta_botao_preso(self):
        # Regressao real: botao ficou em v1.7.2.30 porque a busca nao
        # casava com <a class="baixar" id="baixar"> e falhava calada.
        html = atualizar(HTML_TORTO, "v1.9.0.35", "ja existe")
        self.assertIn('href="https://x/v1.9.0.35/ModoFoco.zip">Baixar',
                      html)

    def test_sem_botao_falha_alto(self):
        with self.assertRaises(SystemExit):
            atualizar(HTML_TORTO.replace('id="baixar"', 'id="outro"'),
                      "v1.12.0.39", "nova")


if __name__ == "__main__":
    unittest.main()
