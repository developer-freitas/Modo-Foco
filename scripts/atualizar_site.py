"""Atualiza docs/index.html para uma versao nova: seletor, botao de
baixar e historico. Chamado pelo robo de release; tambem roda na mao:
python scripts/atualizar_site.py v1.7.3.31 "texto do historico"
"""
import pathlib
import re
import sys

def atualizar(html, tag, nota):
    if f'data-tag="{tag}"' in html:
        return html
    url = ("https://github.com/developer-freitas/Modo-Foco/releases/"
           f"download/{tag}/ModoFoco.zip")
    # rebaixa a anterior marcada como mais nova
    html = re.sub(r'(<option data-tag="v[\d.]+" value="[^"]+">v[\d.]+)'
                  r' \(mais nova\)</option>', r'\1</option>', html, count=1)
    opcao = (f'<option data-tag="{tag}" value="{url}">'
             f'{tag} (mais nova)</option>\n      ')
    html, n = re.subn(r'(<select id="versao"[^>]*>\s*)', r'\1' + opcao,
                      html, count=1)
    if not n:
        raise SystemExit("seletor de versao nao encontrado")
    html = re.sub(r'(<a id="baixar" href=")[^"]+(")',
                  r'\g<1>' + url + r'\g<2>', html, count=1)
    nota = nota.replace('"', "'").replace("\n", " ").strip()
    html, n = re.subn(r'(const NOTAS = \{)',
                      r'\1' + f'"{tag}": "{nota}", ', html, count=1)
    if not n:
        raise SystemExit("historico NOTAS nao encontrado")
    return html

if __name__ == "__main__":
    tag, nota = sys.argv[1], sys.argv[2]
    caminho = pathlib.Path("docs/index.html")
    novo = atualizar(caminho.read_text(encoding="utf-8"), tag, nota)
    caminho.write_text(novo, encoding="utf-8")
    print(f"site atualizado para {tag}")
