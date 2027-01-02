"""Prepara o catalogo de jogos para o site (GitHub Pages).

Junta catalogo/catalogo-jogos-v1.parte-*.txt e copia para docs/catalogo/catalogo-lote.txt
(lote completo: o aplicativo substitui o cache inteiro depois de
conferir o SHA-256) e grava docs/catalogo/catalogo-manifesto.json
no formato {"lote": "catalogo-lote.txt", "sha256": "..."}.

Antes de copiar, confere o trio versionado inteiro e falha alto se
algo nao bater -- manifesto gerado do proprio lote aceitaria lote
truncado calado, entao a conferencia e contra a fonte versionada:
- manifesto (catalogo-jogos-v1.manifesto.json): sha256, bytes,
  jogos/jogos_steam/jogos_ea, executaveis_unicos, referencias e data;
- arquivo .sha256: mesmo hash, mesmo nome de arquivo;
- cabecalho formato=1 e cada linha <appid>\\t<nome>\\t<exe,exe>:
  contagens reais do arquivo contra cabecalho e manifesto, appid
  em ordem, executavel .exe minusculo sem pasta;
- docs/catalogo/ORIGEM.md presente: catalogo sem nota de origem
  nao vai para o site.

Chamado pelo robo de release junto da atualizacao do site; tambem
roda na mao. Sem o push do dono, nada disso esta no ar: o aplicativo
baixa de https://developer-freitas.github.io/Modo-Foco/catalogo e,
enquanto nao publicar, a checagem falha com espera crescente e o
cache local continua valendo.
"""
import hashlib
import json
import os
import pathlib
import re
import sys

RAIZ = pathlib.Path(__file__).resolve().parent.parent
PARTES = sorted((RAIZ / "catalogo").glob("catalogo-jogos-v1.parte-*.txt"))
MANIFESTO = RAIZ / "catalogo" / "catalogo-jogos-v1.manifesto.json"
SHA256 = RAIZ / "catalogo" / "catalogo-jogos-v1.txt.sha256"
ORIGEM_MD = RAIZ / "docs" / "catalogo" / "ORIGEM.md"
DESTINO = RAIZ / "docs" / "catalogo"

CABECALHO = re.compile(
    r"^# modo-foco-catalogo-jogos formato=1 gerado=(\d{4}-\d{2}-\d{2}) "
    r"jogos=(\d+) jogos_steam=(\d+) jogos_ea=(\d+) "
    r"executaveis_unicos=(\d+) referencias=(\d+)$")


def _falhar(mensagem):
    print(f"catalogo nao publicado: {mensagem}", file=sys.stderr)
    return 1


def _gravar_atomico(caminho, dados):
    """Temporario na mesma pasta + rename: leitor nunca ve metade."""
    temporario = caminho.with_name(caminho.name + ".tmp")
    with open(temporario, "wb") as fh:
        fh.write(dados)
        fh.flush()
        os.fsync(fh.fileno())
    os.replace(temporario, caminho)


def conferir(dados):
    """Devolve o manifesto se o trio conferir; levanta ValueError
    com o motivo se nao conferir."""
    for caminho in (MANIFESTO, SHA256, ORIGEM_MD):
        if not caminho.exists() or caminho.stat().st_size <= 0:
            raise ValueError(f"arquivo versionado faltando ou vazio: {caminho}")
    manifesto = json.loads(MANIFESTO.read_text(encoding="utf-8"))
    sha = hashlib.sha256(dados).hexdigest()
    if sha != manifesto.get("sha256"):
        raise ValueError(
            f"SHA-256 nao bate com o manifesto: {sha} x "
            f"{manifesto.get('sha256')}")
    if len(dados) != manifesto.get("bytes"):
        raise ValueError(
            f"bytes nao batem com o manifesto: {len(dados)} x "
            f"{manifesto.get('bytes')}")
    partes_sha = SHA256.read_text(encoding="utf-8").split()
    if not partes_sha or partes_sha[0].lower() != sha:
        raise ValueError("arquivo .sha256 nao bate com o catalogo")
    if len(partes_sha) > 1 and partes_sha[1] != "catalogo-jogos-v1.txt":
        raise ValueError(
            f"arquivo .sha256 aponta para outro nome: {partes_sha[1]}")
    texto = dados.decode("utf-8")
    linhas = texto.split("\n")
    if linhas and linhas[-1] == "":
        linhas.pop()
    if not linhas:
        raise ValueError("catalogo vazio")
    cab = CABECALHO.match(linhas[0])
    if not cab:
        raise ValueError(f"cabecalho fora do formato v1: {linhas[0]!r}")
    gerado, jogos, steam, ea, unicos, referencias = cab.groups()
    esperado = {
        "gerado": manifesto.get("gerado"),
        "jogos": manifesto.get("jogos"),
        "jogos_steam": manifesto.get("jogos_steam"),
        "jogos_ea": manifesto.get("jogos_ea"),
        "executaveis_unicos": manifesto.get("executaveis_unicos"),
        "referencias": manifesto.get("referencias_executavel"),
    }
    lido = {
        "gerado": gerado,
        "jogos": int(jogos),
        "jogos_steam": int(steam),
        "jogos_ea": int(ea),
        "executaveis_unicos": int(unicos),
        "referencias": int(referencias),
    }
    if lido != esperado:
        raise ValueError(
            f"cabecalho diverge do manifesto: {lido} x {esperado}")
    corpo = linhas[1:]
    if len(corpo) != lido["jogos"]:
        raise ValueError(
            f"linhas de jogo {len(corpo)} x jogos do cabecalho "
            f"{lido['jogos']} (truncado?)")
    if lido["jogos_steam"] + lido["jogos_ea"] != lido["jogos"]:
        raise ValueError("jogos_steam + jogos_ea nao fecha com jogos")
    executaveis = set()
    total_ref = 0
    appid_anterior = -1
    for numero, linha in enumerate(corpo, start=2):
        campos = linha.split("\t")
        if len(campos) != 3:
            raise ValueError(f"linha {numero} fora do formato: {linha!r}")
        appid_txt, _nome, exes_txt = campos
        if not appid_txt.isdigit():
            raise ValueError(f"linha {numero} com appid invalido: {linha!r}")
        appid = int(appid_txt)
        if appid < appid_anterior:
            raise ValueError(f"linha {numero} fora de ordem de appid")
        appid_anterior = appid
        exes = exes_txt.split(",") if exes_txt else []
        if not exes:
            raise ValueError(f"linha {numero} sem executavel: {linha!r}")
        for exe in exes:
            # %2c/%25 sao virgula/porcento codificados do nome real.
            real = exe.replace("%2c", ",").replace("%25", "%")
            if (real != real.lower() or not real.endswith(".exe")
                    or "/" in real or "\\" in real or len(real) <= 4):
                raise ValueError(
                    f"linha {numero} com executavel invalido: {exe!r}")
            executaveis.add(real)
            total_ref += 1
    if len(executaveis) != lido["executaveis_unicos"]:
        raise ValueError(
            f"executaveis unicos reais {len(executaveis)} x cabecalho "
            f"{lido['executaveis_unicos']}")
    if total_ref != lido["referencias"]:
        raise ValueError(
            f"referencias reais {total_ref} x cabecalho "
            f"{lido['referencias']}")
    return manifesto


def main() -> int:
    if not PARTES:
        return _falhar("partes do catalogo nao encontradas em catalogo/")
    dados = b"".join(parte.read_bytes() for parte in PARTES)
    try:
        manifesto = conferir(dados)
    except (ValueError, UnicodeDecodeError, json.JSONDecodeError) as erro:
        return _falhar(str(erro))
    DESTINO.mkdir(parents=True, exist_ok=True)
    _gravar_atomico(DESTINO / "catalogo-lote.txt", dados)
    manifesto_site = {
        "lote": "catalogo-lote.txt",
        "sha256": manifesto["sha256"],
    }
    _gravar_atomico(
        DESTINO / "catalogo-manifesto.json",
        (json.dumps(manifesto_site) + "\n").encode("utf-8"))
    print(f"catalogo do site pronto: {manifesto['jogos']} jogos, "
          f"{len(dados)} bytes, sha256 {manifesto_site['sha256']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
