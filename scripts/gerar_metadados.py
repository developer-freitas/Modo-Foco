"""HISTORICO (esteira Python desarmada): gera version_info.txt para
o PyInstaller gravar nome do produto, versao e autor nos metadados
do executavel da v1.14. A versao Rust nao usa isto: o VERSIONINFO
dela nasce no build.rs da crate app, conferido pela esteira de
release. Fica so como registro, junto de .github/workflows/release.yml."""
import sys

versao = sys.argv[1].lstrip("v") if len(sys.argv) > 1 else "0.0.0.0"
partes = [int(p) for p in versao.split(".") if p.isdigit()]
while len(partes) < 4:
    partes.append(0)
tupla = tuple(partes[:4])

conteudo = f"""VSVersionInfo(
  ffi=FixedFileInfo(filevers={tupla}, prodvers={tupla}),
  kids=[
    StringFileInfo([StringTable('041604B0', [
      StringStruct('CompanyName', 'Josue Gabriel Freitas da Silva'),
      StringStruct('FileDescription', 'Modo Foco'),
      StringStruct('FileVersion', '{versao}'),
      StringStruct('InternalName', 'ModoFoco'),
      StringStruct('LegalCopyright', 'Copyright (c) 2026 Josue Gabriel Freitas da Silva. PolyForm Noncommercial 1.0.0.'),
      StringStruct('OriginalFilename', 'ModoFoco.exe'),
      StringStruct('ProductName', 'Modo Foco'),
      StringStruct('ProductVersion', '{versao}')])]),
    VarFileInfo([VarStruct('Translation', [1046, 1200])])
  ]
)
"""
with open("version_info.txt", "w", encoding="utf-8") as fh:
    fh.write(conteudo)
print("version_info.txt", versao)
