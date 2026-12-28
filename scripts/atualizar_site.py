"""Atualiza docs/index.html para uma versao nova: seletor, botao de
baixar e historico. Chamado pelo robo de release; tambem roda na mao:
python scripts/atualizar_site.py v1.12.0.39 "texto do historico"

Regras que nao podem quebrar de novo:
- versao compara por numero, nunca como texto ("1.12" > "1.9" > "1.7");
- a opcao marcada "(mais nova)" e a de maior versao da lista;
- o botao principal de baixar aponta para o executavel dessa mesma
  opcao, nunca para o zip quando ha executavel: baixar e abrir, sem
  extrair nada. O zip fica como opcao secundaria (data-zip na opcao,
  link discreto no site), so nas versoes que tem zip de verdade;
- se seletor, botao, link do zip ou historico nao forem encontrados,
  o script falha alto em vez de publicar site errado calado.
"""
import pathlib
import re
import sys

OPCAO = re.compile(
    r'<option data-tag="(?P<tag>v[\d.]+)" value="(?P<url>[^"]+)"'
    r'(?: data-zip="(?P<zip>[^"]+)")?>(?P<rotulo>[^<]*)</option>')


def chave_versao(tag):
    """v1.12.0.39 -> (1, 12, 0, 39). Comparacao numerica, nao de texto."""
    return tuple(int(parte) for parte in tag.lstrip("v").split("."))


def _normalizar_opcoes(html):
    """Ordena o seletor da maior versao para a menor, marca a maior
    como (mais nova) e aponta o botao de baixar para ela."""
    seletor = re.search(r'(<select id="versao"[^>]*>)(.*?)(</select>)',
                        html, re.S)
    if not seletor:
        raise SystemExit("seletor de versao nao encontrado")
    opcoes = [m.groupdict() for m in OPCAO.finditer(seletor.group(2))]
    if not opcoes:
        raise SystemExit("seletor de versao sem opcoes")
    opcoes.sort(key=lambda o: chave_versao(o["tag"]), reverse=True)
    for opcao in opcoes:
        # Opcao antiga apontando para o zip: o executavel da mesma
        # release vira o caminho principal e o zip desce para opcao
        # secundaria. Toda release com zip tambem tem executavel
        # (conferido release a release); versao so com executavel
        # nao ganha data-zip, para nao inventar link quebrado.
        if opcao["url"].endswith(".zip"):
            opcao["zip"] = opcao.get("zip") or opcao["url"]
            opcao["url"] = opcao["url"][:-len(".zip")] + ".exe"
    linhas = []
    for i, opcao in enumerate(opcoes):
        rotulo = re.sub(r"\s*\(mais nova\)\s*$", "", opcao["rotulo"])
        if i == 0:
            rotulo += " (mais nova)"
        zip_attr = (f' data-zip="{opcao["zip"]}"'
                    if opcao.get("zip") else "")
        linhas.append(f'      <option data-tag="{opcao["tag"]}" '
                      f'value="{opcao["url"]}"{zip_attr}>{rotulo}</option>')
    novo_seletor = (seletor.group(1) + "\n" + "\n".join(linhas)
                    + "\n    " + seletor.group(3))
    html = html[:seletor.start()] + novo_seletor + html[seletor.end():]
    # Botao principal: a classe vem antes do id no HTML real
    # (<a class="baixar" id="baixar" href=...>), entao a busca aceita
    # qualquer atributo antes/depois do id. Sem casamento, falha alto:
    # foi assim que o botao ficou preso numa versao antiga sem ninguem ver.
    html, n = re.subn(r'(<a\b[^>]*\bid="baixar"[^>]*\bhref=")[^"]+(")',
                      r"\g<1>" + opcoes[0]["url"] + r"\g<2>", html, count=1)
    if not n:
        raise SystemExit("botao de baixar nao encontrado")
    # Link secundario do zip acompanha a mesma versao do botao; sem
    # zip na versao mais nova, ele nasce escondido em vez de apontar
    # para arquivo que nao existe.
    zip_url = opcoes[0].get("zip") or opcoes[0]["url"]
    html, n = re.subn(r'(<a\b[^>]*\bid="baixar-zip"[^>]*\bhref=")[^"]+(")',
                      r"\g<1>" + zip_url + r"\g<2>", html, count=1)
    if not n:
        raise SystemExit("link do zip nao encontrado")
    if opcoes[0].get("zip"):
        html = re.sub(r'(<a\b[^>]*\bid="baixar-zip"[^>]*?) hidden(>)',
                      r"\1\2", html, count=1)
    else:
        html = re.sub(r'(<a\b[^>]*\bid="baixar-zip"[^>]*?)(>)',
                      r"\1 hidden\2", html, count=1)
    return html


def atualizar(html, tag, nota):
    if f'data-tag="{tag}"' not in html:
        base = ("https://github.com/developer-freitas/Modo-Foco/"
                f"releases/download/{tag}/ModoFoco")
        opcao = (f'<option data-tag="{tag}" value="{base}.exe" '
                 f'data-zip="{base}.zip">{tag}</option>\n      ')
        html, n = re.subn(r'(<select id="versao"[^>]*>\s*)',
                          r"\1" + opcao, html, count=1)
        if not n:
            raise SystemExit("seletor de versao nao encontrado")
    if f'"{tag}":' not in html:
        nota = nota.replace('"', "'").replace("\n", " ").strip()
        html, n = re.subn(r"(const NOTAS = \{)",
                          r"\1" + f'"{tag}": "{nota}", ', html, count=1)
        if not n:
            raise SystemExit("historico NOTAS nao encontrado")
    # Mesmo se a versao ja estava na lista, normaliza ordem, rotulo
    # "(mais nova)" e botao: rodar de novo conserta site torto.
    return _normalizar_opcoes(html)


if __name__ == "__main__":
    tag, nota = sys.argv[1], sys.argv[2]
    caminho = pathlib.Path("docs/index.html")
    novo = atualizar(caminho.read_text(encoding="utf-8"), tag, nota)
    caminho.write_text(novo, encoding="utf-8")
    print(f"site atualizado para {tag}")
