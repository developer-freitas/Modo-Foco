#!/usr/bin/env python3
# Lancador do Modo Foco: o executavel que a pessoa ve e clica.
#
# Dentro dele vai o pacote do aplicativo (modo-foco-pacote.zip,
# a pasta que o PyInstaller monta com o _internal). Na primeira
# abertura, o lancador monta esse pacote na pasta de dados do
# usuario do Windows (%APPDATA%\\ModoFoco\\_internal\\<pacote>) e
# abre o aplicativo de la. Nas aberturas seguintes, as pecas ja
# estao montadas e ele so abre: sem extrair de novo, sem pasta
# _internal do lado do executavel visivel.
#
# Se a pessoa mover so o executavel para outro computador, ou
# apagar as pecas, a proxima abertura monta tudo de novo sozinha.
# Perfis e configuracoes moram fora das pecas, na mesma pasta de
# dados, e nunca sao tocados aqui. Atualizar troca o executavel
# visivel; o pacote novo tem identidade nova, monta pasta nova de
# pecas, e a antiga sai na limpeza, sem tocar em perfil nenhum.
#
# Sem interface e sem dependencia externa: so biblioteca padrao.
# Erro que impeca abrir vira caixinha do Windows, nunca silencio.
import hashlib
import os
import shutil
import subprocess
import sys
import zipfile

NOME_PACOTE = "modo-foco-pacote.zip"
NOME_EXECUTAVEL_INTERNO = "ModoFoco.exe"
MARCA_COMPLETO = ".completo"


def identidade_pacote(caminho_zip):
    """Identidade curta do pacote, pelo conteudo dele.

    Pacote novo (atualizacao) tem identidade nova e monta pasta
    nova de pecas; o mesmo pacote sempre cai na mesma pasta, e
    e isso que faz a segunda abertura ser rapida."""
    resumo = hashlib.sha256()
    with open(caminho_zip, "rb") as fh:
        for bloco in iter(lambda: fh.read(1 << 16), b""):
            resumo.update(bloco)
    return resumo.hexdigest()[:16]


def pasta_pecas(ambiente=None, pasta_executavel=None):
    """%APPDATA%\\ModoFoco\\_internal, junto dos dados.

    Sem APPDATA (Windows nao disse onde), volta para do lado do
    executavel visivel em vez de nao abrir: pasta visivel e o
    reserva, nunca o caminho normal."""
    ambiente = os.environ if ambiente is None else ambiente
    base = str(ambiente.get("APPDATA") or "").strip()
    if base:
        return os.path.join(base, "ModoFoco", "_internal")
    if pasta_executavel:
        return os.path.join(pasta_executavel, "_internal")
    return None


def _caminho_seguro(destino, nome):
    """Caminho de um item do pacote dentro do destino, ou None.

    Item que tenta sair da pasta (../, caminho absoluto) e
    recusado: pacote e nosso, mas a regra nao confia nisso."""
    nome = str(nome).replace("\\", "/")
    if not nome or nome.startswith("/") or ":" in nome.split("/")[0]:
        return None
    destino_abs = os.path.abspath(destino)
    caminho = os.path.abspath(os.path.join(destino_abs, nome))
    if caminho != destino_abs and not caminho.startswith(
            destino_abs + os.sep):
        return None
    return caminho


def pecas_montadas(pasta_versao):
    """As pecas desta versao ja estao montadas e completas?"""
    return (os.path.isfile(os.path.join(pasta_versao,
                                        NOME_EXECUTAVEL_INTERNO))
            and os.path.isfile(os.path.join(pasta_versao,
                                            MARCA_COMPLETO)))


def montar_pecas(caminho_zip, pasta_base):
    """Monta as pecas do pacote em pasta_base/<identidade>.

    Devolve o caminho do executavel interno. Ja montado e
    completo: devolve na hora, sem extrair de novo. Montagem
    pela metade nunca vira peca valendo: extrai numa pasta
    temporaria irma, confere o executavel, marca completo e so
    entao troca para o lugar final. Se a pasta final existir
    incompleta (apagaram pedaco, queda no meio), ela sai e a
    montagem nova entra no lugar. Perfis nao moram aqui dentro,
    entao remontar nunca apaga perfil."""
    identidade = identidade_pacote(caminho_zip)
    pasta_versao = os.path.join(pasta_base, identidade)
    executavel = os.path.join(pasta_versao, NOME_EXECUTAVEL_INTERNO)
    if pecas_montadas(pasta_versao):
        return executavel
    os.makedirs(pasta_base, exist_ok=True)
    temporaria = pasta_versao + ".montando"
    if os.path.isdir(temporaria):
        shutil.rmtree(temporaria, ignore_errors=True)
    os.makedirs(temporaria)
    try:
        with zipfile.ZipFile(caminho_zip) as zf:
            for item in zf.infolist():
                caminho = _caminho_seguro(temporaria, item.filename)
                if caminho is None:
                    raise ValueError(
                        "item fora da pasta no pacote: "
                        + item.filename)
                if item.is_dir():
                    os.makedirs(caminho, exist_ok=True)
                    continue
                os.makedirs(os.path.dirname(caminho),
                            exist_ok=True)
                with zf.open(item) as origem, \
                        open(caminho, "wb") as destino_fh:
                    shutil.copyfileobj(origem, destino_fh)
        if not os.path.isfile(os.path.join(
                temporaria, NOME_EXECUTAVEL_INTERNO)):
            raise ValueError("pacote sem o aplicativo dentro")
        with open(os.path.join(temporaria, MARCA_COMPLETO), "w",
                  encoding="utf-8") as fh:
            fh.write(identidade + "\n")
        if os.path.isdir(pasta_versao):
            shutil.rmtree(pasta_versao)
        os.rename(temporaria, pasta_versao)
    except BaseException:
        shutil.rmtree(temporaria, ignore_errors=True)
        raise
    return executavel


def limpar_pecas_antigas(pasta_base, identidade_atual):
    """Tira pastas de pecas de versoes antigas, sem tocar na atual.

    So mexe dentro de pasta_base e so em pasta com cara de
    identidade de pacote (16 caracteres hexadecimais) ou resto
    de montagem. Pasta em uso nao sai e o erro e ignorado: na
    proxima abertura tenta de novo. Devolve as removidas."""
    removidas = []
    try:
        nomes = os.listdir(pasta_base)
    except OSError:
        return removidas
    for nome in nomes:
        base = nome[:-len(".montando")] \
            if nome.endswith(".montando") else nome
        if base == identidade_atual:
            continue
        if len(base) != 16 or any(
                c not in "0123456789abcdef" for c in base):
            continue
        caminho = os.path.join(pasta_base, nome)
        if not os.path.isdir(caminho):
            continue
        try:
            shutil.rmtree(caminho)
            removidas.append(nome)
        except OSError:
            pass
    return removidas


def caminho_pacote_embutido():
    """O pacote dentro do executavel visivel, ou None fora dele."""
    base = getattr(sys, "_MEIPASS", None)
    if not base:
        return None
    caminho = os.path.join(base, NOME_PACOTE)
    return caminho if os.path.isfile(caminho) else None


def _avisar_erro(texto):
    try:
        import ctypes
        ctypes.windll.user32.MessageBoxW(
            None, texto, "Modo Foco", 0x10)
    except Exception:
        print(texto, file=sys.stderr)


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    pacote = caminho_pacote_embutido()
    if pacote is None:
        _avisar_erro(
            "Não achei o pacote do Modo Foco dentro deste "
            "executável. Baixe de novo pela página do projeto.")
        return 1
    pasta_executavel = os.path.dirname(
        os.path.abspath(sys.executable))
    base = pasta_pecas(pasta_executavel=pasta_executavel)
    try:
        executavel = montar_pecas(pacote, base)
    except Exception:
        _avisar_erro(
            "Não consegui montar as peças internas do Modo Foco "
            "na pasta de dados do usuário do Windows. Confira "
            "se há espaço livre e tente abrir de novo; seus "
            "perfis não foram tocados.")
        return 1
    limpar_pecas_antigas(base, identidade_pacote(pacote))
    ambiente = dict(os.environ)
    ambiente["MODOFOCO_INTERNO"] = "1"
    # O aplicativo interno precisa saber onde mora o executavel
    # visivel: atalho, atualizacao e pasta limpa apontam para
    # ele, nao para as pecas escondidas.
    ambiente["MODOFOCO_EXECUTAVEL_VISIVEL"] = os.path.abspath(
        sys.executable)
    try:
        subprocess.Popen(
            [executavel] + argv,
            cwd=os.path.dirname(executavel), env=ambiente,
            close_fds=True)
    except OSError:
        _avisar_erro(
            "Montei as peças internas, mas o Windows recusou "
            "abrir o Modo Foco. Tente de novo; se repetir, "
            "baixe de novo pela página do projeto.")
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
