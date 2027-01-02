#!/usr/bin/env python3
"""Gera o catálogo externo de jogos do Modo Foco (formato v1).

Fontes locais de trabalho, fora do repositório. Correções manuais de
  executável filho ficam em EXECUTAVEIS_SECUNDARIOS, neste arquivo.

Saídas (padrão, em modo-foco-teste-limpeza/catalogo/):
  catalogo-jogos-v1.txt            catálogo em si (UTF-8, LF)
  catalogo-jogos-v1.txt.sha256     "<sha256>  catalogo-jogos-v1.txt"
  catalogo-jogos-v1.manifesto.json versão, contagens, bytes, gzip e sha256

Formato v1 do .txt:
  Linha 1 (cabeçalho):  # modo-foco-catalogo-jogos formato=1 gerado=<data>
                        jogos=<n> jogos_steam=<n> jogos_ea=<n>
                        executaveis_unicos=<n> referencias=<n>
  Demais linhas:        <appid>\\t<nome>\\t<exe1>,<exe2>,...
                        ordenadas por appid (desempate pelo nome, para os
                        appid 0 da família EA); só entram jogos com pelo
                        menos um executável .exe.
  Executável: só o basename (sem pasta), minúsculo, terminando em .exe,
  deduplicado por jogo e ordenado. Entradas que não são .exe (ex.: .bat)
  são descartadas. Como a vírgula separa os executáveis, vírgula e "%"
  dentro do nome do executável vão codificados como %2c e %25 (quem lê
  desfaz só essas duas trocas); sem isso, 183 jogos com vírgula no nome do
  .exe quebrariam a leitura da linha.
  Nome do jogo: tab/quebra de linha viram espaço e espaços repetidos são
  colapsados (a fonte tem um jogo com nome só de espaço, que vira vazio).

Uso: python3 gerar_catalogo_jogos.py [--data AAAA-MM-DD]
Data do cabeçalho: --data fixa a data. Sem --data, reaproveita a data
do manifesto já existente na pasta de saída (padrão estável: regerar
das mesmas fontes reproduz o mesmo arquivo e o mesmo sha256, sem
envelhecer os textos que citam data/contagens); sem manifesto
anterior, usa hoje em America/Manaus. Catálogo novo de verdade pede
--data com a data da geração, e aí README/site/nota/ORIGEM que citam
data, jogos, bytes e sha256 são atualizados no mesmo commit.
appid duplicado na fonte principal ou na segunda passada falha alto
(nunca sobrescreve calado); nome EA duplicado também.
"""

import argparse
import gzip
import hashlib
import json
import os
import re
import sys
from datetime import datetime
from pathlib import Path
from zoneinfo import ZoneInfo

VERSAO_FORMATO = 1
AQUI = Path(__file__).resolve()
WORKSPACE = AQUI.parents[2]               # ~/workspace
RAIZ_TESTE = AQUI.parents[1]              # ~/workspace/modo-foco-teste-limpeza
FONTE_PRINCIPAL = WORKSPACE / "modo-foco-catalogo" / "fonte-principal.jsonl"
FONTE_SEGUNDA = WORKSPACE / "modo-foco-catalogo" / "fonte-segunda.jsonl"
FONTE_EA = WORKSPACE / "modo-foco-catalogo" / "familia-manual.md"
DIR_SAIDA = RAIZ_TESTE / "catalogo"
NOME_ARQUIVO = "catalogo-jogos-v1.txt"

# Correção manual de executáveis secundários (etapa 14, 2027-01-01):
# a fonte lê a configuração de lançamento, que aponta
# para o launcher; o executável filho que roda o jogo de verdade
# nunca entrava, e o processo caía como genérico de outros jogos
# (Assetto Corsa rodando como acs.exe aparecia "Jogo (acs.exe)" e a
# pesquisa por "assetto" não achava). Aqui entram, por appid, os
# filhos conhecidos. O desempate por pasta/título/launcher no app
# contém o risco de confundir com outro jogo de mesmo executável
# (acs.exe também é do Assassin's Creed Syndicate): sem sinal
# nenhum, continua genérico e nunca fecha sozinho.
EXECUTAVEIS_SECUNDARIOS = {
    244210: {"acs.exe", "acs_x86.exe"},  # Assetto Corsa (launcher: assettocorsa.exe)
}


def normalizar_exe(bruto):
    """Basename minúsculo .exe, ou None se a entrada não for um .exe."""
    base = re.split(r"[\\/]", str(bruto).strip())[-1].strip().lower()
    base = re.sub(r"[\t\r\n]", "", base)
    if len(base) > 4 and base.endswith(".exe"):
        return base
    return None


def codificar_exe(exe):
    """Protege o separador: % -> %25 e vírgula -> %2c (nesta ordem)."""
    return exe.replace("%", "%25").replace(",", "%2c")


def limpar_nome(nome):
    return re.sub(r"\s+", " ", str(nome)).strip()


def ler_jsonl(caminho):
    registros = []
    with caminho.open(encoding="utf-8") as f:
        for linha in f:
            linha = linha.strip()
            if linha:
                registros.append(json.loads(linha))
    return registros


def ler_familia_ea(caminho):
    """Lê a tabela da seção 'Listinha manual proposta' do familia-manual.md."""
    jogos = []
    dentro = False
    for linha in caminho.read_text(encoding="utf-8").splitlines():
        if linha.startswith("## "):
            dentro = "Listinha manual" in linha
            continue
        if not dentro or not linha.startswith("|"):
            continue
        celulas = [c.strip() for c in linha.strip().strip("|").split("|")]
        if len(celulas) < 2 or celulas[0] in ("Jogo", "---"):
            continue
        exes = set()
        for bruto in re.findall(r"`([^`]+)`", celulas[1]):
            exe = normalizar_exe(bruto)
            if exe:
                exes.add(exe)
        if exes:
            jogos.append((0, limpar_nome(celulas[0]), exes))
    return jogos


def gravar_atomico(caminho, dados):
    """Temporário na mesma pasta + rename: leitor nunca vê metade."""
    temporario = caminho.with_name(caminho.name + ".tmp")
    with open(temporario, "wb") as fh:
        fh.write(dados)
        fh.flush()
        os.fsync(fh.fileno())
    os.replace(temporario, caminho)


def data_padrao(saida_dir):
    """Data estável: a do manifesto existente, senão hoje (Manaus)."""
    manifesto = saida_dir / "catalogo-jogos-v1.manifesto.json"
    if manifesto.exists():
        try:
            gerado = json.loads(
                manifesto.read_text(encoding="utf-8")).get("gerado")
        except (ValueError, OSError):
            gerado = None
        if gerado:
            print(f"aviso: sem --data, reaproveitando a data do "
                  f"manifesto existente ({gerado}) para o sha256 "
                  f"ficar estável; catálogo novo pede --data nova",
                  file=sys.stderr)
            return gerado
    return datetime.now(ZoneInfo("America/Manaus")).date().isoformat()


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--principal", type=Path, default=FONTE_PRINCIPAL)
    ap.add_argument("--segunda", type=Path, default=FONTE_SEGUNDA)
    ap.add_argument("--ea", type=Path, default=FONTE_EA)
    ap.add_argument("--saida-dir", type=Path, default=DIR_SAIDA)
    ap.add_argument(
        "--data",
        default=None,
        help="data do cabeçalho (AAAA-MM-DD); padrão estável: data do "
             "manifesto existente na saída, senão hoje em America/Manaus",
    )
    args = ap.parse_args()
    if args.data is None:
        args.data = data_padrao(args.saida_dir)
    try:
        datetime.strptime(args.data, "%Y-%m-%d")
    except ValueError:
        ap.error(f"--data fora do formato AAAA-MM-DD: {args.data!r}")

    # appid -> [nome, set(exes)]
    jogos = {}
    descartados_nao_exe = 0

    principal = ler_jsonl(args.principal)
    for reg in principal:
        exes = set()
        for bruto in reg.get("exes") or []:
            exe = normalizar_exe(bruto)
            if exe:
                exes.add(exe)
            else:
                descartados_nao_exe += 1
        appid = int(reg["appid"])
        if appid in jogos:
            raise SystemExit(
                f"appid duplicado na fonte principal: {appid} "
                f"({jogos[appid][0]!r} x {reg.get('name', '')!r}); "
                f"não sobrescrevo calado")
        jogos[appid] = [limpar_nome(reg.get("name", "")), exes]

    segunda = ler_jsonl(args.segunda)
    complementados = 0
    vistos_segunda = set()
    for reg in segunda:
        appid_segunda = int(reg["appid"])
        if appid_segunda in vistos_segunda:
            raise SystemExit(
                f"appid duplicado na segunda passada: {appid_segunda}; "
                f"não junto calado")
        vistos_segunda.add(appid_segunda)
        exes = set()
        for bruto in reg.get("exes") or []:
            exe = normalizar_exe(bruto)
            if exe:
                exes.add(exe)
            else:
                descartados_nao_exe += 1
        if not exes:
            continue  # segunda passada sem executável não apaga nem cria
        appid = int(reg["appid"])
        if appid in jogos:
            if not jogos[appid][1]:
                complementados += 1
            jogos[appid][1] |= exes
        else:
            jogos[appid] = [limpar_nome(reg.get("name", "")), exes]
            complementados += 1

    secundarios_aplicados = 0
    for appid, exes in EXECUTAVEIS_SECUNDARIOS.items():
        if appid in jogos:
            antes = len(jogos[appid][1])
            jogos[appid][1] |= {e for e in (normalizar_exe(x) for x in exes) if e}
            secundarios_aplicados += len(jogos[appid][1]) - antes
        else:
            # Sem o jogo na fonte não se inventa nome nem linha:
            # a correção só complementa quem já existe.
            print(f"aviso: executáveis secundários do appid {appid} sem jogo "
                  f"na fonte; nada aplicado")

    linhas_steam = [
        (appid, nome, exes)
        for appid, (nome, exes) in jogos.items()
        if exes
    ]
    sem_executavel = len(jogos) - len(linhas_steam)

    linhas_ea = ler_familia_ea(args.ea)
    nomes_ea = [nome.casefold() for _appid, nome, _exes in linhas_ea]
    if len(nomes_ea) != len(set(nomes_ea)):
        duplicado = next(n for n in nomes_ea if nomes_ea.count(n) > 1)
        raise SystemExit(f"jogo EA duplicado na lista manual: {duplicado!r}")

    linhas = sorted(
        linhas_steam + linhas_ea,
        key=lambda item: (item[0], item[1].casefold()),
    )
    executaveis_unicos = set()
    referencias = 0
    for _, _, exes in linhas:
        executaveis_unicos |= exes
        referencias += len(exes)

    cabecalho = (
        f"# modo-foco-catalogo-jogos formato={VERSAO_FORMATO} "
        f"gerado={args.data} jogos={len(linhas)} "
        f"jogos_steam={len(linhas_steam)} jogos_ea={len(linhas_ea)} "
        f"executaveis_unicos={len(executaveis_unicos)} "
        f"referencias={referencias}"
    )
    corpo = [
        f"{appid}\t{nome}\t{','.join(codificar_exe(e) for e in sorted(exes))}"
        for appid, nome, exes in linhas
    ]
    conteudo = ("\n".join([cabecalho] + corpo) + "\n").encode("utf-8")

    args.saida_dir.mkdir(parents=True, exist_ok=True)
    caminho_txt = args.saida_dir / NOME_ARQUIVO
    sha256 = hashlib.sha256(conteudo).hexdigest()

    bytes_gzip = len(gzip.compress(conteudo, compresslevel=9, mtime=0))
    manifesto = {
        "arquivo": NOME_ARQUIVO,
        "versao_formato": VERSAO_FORMATO,
        "gerado": args.data,
        "jogos": len(linhas),
        "jogos_steam": len(linhas_steam),
        "jogos_ea": len(linhas_ea),
        "executaveis_unicos": len(executaveis_unicos),
        "referencias_executavel": referencias,
        "bytes": len(conteudo),
        "bytes_gzip": bytes_gzip,
        "sha256": sha256,
    }
    caminho_manifesto = args.saida_dir / "catalogo-jogos-v1.manifesto.json"
    # Trio atômico arquivo a arquivo (temporário + rename), manifesto
    # por último como marcador: quem lê no meio nunca pega metade de
    # um arquivo, e manifesto novo só aparece com txt/.sha256 novos.
    gravar_atomico(caminho_txt, conteudo)
    # Partes versionadas: o arquivo inteiro e montado delas pela
    # esteira e conferido pelo mesmo hash.
    alvo = len(conteudo) // 4
    pos = 0
    for indice in range(4):
        fim = len(conteudo) if indice == 3 else conteudo.find(b"\n", pos + alvo) + 1
        gravar_atomico(
            args.saida_dir / f"catalogo-jogos-v1.parte-{indice + 1}.txt",
            conteudo[pos:fim])
        pos = fim
    gravar_atomico(
        args.saida_dir / f"{NOME_ARQUIVO}.sha256",
        f"{sha256}  {NOME_ARQUIVO}\n".encode("utf-8"),
    )
    gravar_atomico(
        caminho_manifesto,
        (json.dumps(manifesto, ensure_ascii=False, indent=2) + "\n")
        .encode("utf-8"),
    )

    print(f"fontes: principal={len(principal)} segunda={len(segunda)} "
          f"ea={len(linhas_ea)} secundarios_novos={secundarios_aplicados}")
    print(f"segunda passada complementou {complementados} jogos sem executável")
    print(f"descartadas {descartados_nao_exe} entradas que não são .exe; "
          f"{sem_executavel} jogos da fonte ficaram sem executável e fora")
    print(f"jogos={len(linhas)} (steam={len(linhas_steam)} ea={len(linhas_ea)}) "
          f"executaveis_unicos={len(executaveis_unicos)} referencias={referencias}")
    print(f"bytes={len(conteudo)} bytes_gzip={bytes_gzip} sha256={sha256}")
    print(f"saida: {caminho_txt}")
    print(f"       {caminho_txt}.sha256")
    print(f"       {caminho_manifesto}")


if __name__ == "__main__":
    main()
