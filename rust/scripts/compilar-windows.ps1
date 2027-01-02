# Compila o Modo Foco v2 (Rust) no Windows e deixa o ModoFoco.exe
# de TESTE na raiz de rust/. Uso:
#   powershell -ExecutionPolicy Bypass -File scripts\compilar-windows.ps1
#
# O executavel local se diz "<versao do Cargo>.0-teste" (ex.:
# 2.1.0.0-teste), nunca a versao da release: nao se confunde com o
# publicado e a atualizacao nao oferece ele a si mesmo. Publicar e
# so pela esteira de release, com comando do dono.
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Host "Rust nao encontrado. Instale pelo https://rustup.rs e rode de novo."
    exit 1
}

# Icone nao fica versionado: gera do modo_foco.ico.b64 da raiz do
# repositorio (pasta rust/ fica dentro dele), igual a CI faz, e
# confere o gerado. Sem a fonte, falha alto em vez de compilar um
# executavel sem icone calado.
$icone = "crates\app\resources\modo_foco.ico"
$b64Fonte = "..\modo_foco.ico.b64"
if (-not (Test-Path $b64Fonte)) {
    Write-Host "modo_foco.ico.b64 nao encontrado na raiz do repositorio; sem icone nao compilo."
    exit 1
}
$b64 = (Get-Content $b64Fonte -Raw) -replace '\s', ''
New-Item -ItemType Directory -Force (Split-Path $icone) | Out-Null
[IO.File]::WriteAllBytes((Join-Path (Get-Location) $icone), [Convert]::FromBase64String($b64))
$bytesIcone = [IO.File]::ReadAllBytes((Join-Path (Get-Location) $icone))
if ($bytesIcone.Length -le 0 -or $bytesIcone[0] -ne 0 -or $bytesIcone[1] -ne 0 -or
    $bytesIcone[2] -ne 1 -or $bytesIcone[3] -ne 0) {
    Write-Host "Icone gerado invalido (tamanho $($bytesIcone.Length))."
    exit 1
}
Write-Host "Icone conferido: $($bytesIcone.Length) bytes."

Write-Host "Rodando testes..."
cargo test --workspace
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$textoCargo = Get-Content Cargo.toml -Raw
if ($textoCargo -notmatch 'version\s*=\s*"(\d+\.\d+\.\d+)"') {
    Write-Host "version nao encontrada em rust/Cargo.toml."
    exit 1
}
$versaoTeste = "$($Matches[1]).0-teste"
Write-Host "Compilando release de teste $versaoTeste..."
$env:MODO_FOCO_VERSAO = $versaoTeste
try {
    cargo build --release -p modo-foco-app
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    Remove-Item Env:MODO_FOCO_VERSAO -ErrorAction SilentlyContinue
}

# O build.rs segue sem recurso se nao achar rc.exe/windres; aqui
# isso nao passa calado: VERSIONINFO e icone embutidos conferidos,
# igual a esteira de release.
$exe = (Resolve-Path "target\release\modo-foco-app.exe").Path
$info = (Get-Item $exe).VersionInfo
if ($info.FileVersion -ne $versaoTeste -or $info.ProductVersion -ne $versaoTeste) {
    Write-Host "VERSIONINFO errado: FileVersion=$($info.FileVersion) ProductVersion=$($info.ProductVersion), esperado $versaoTeste (build.rs seguiu sem recurso?)."
    exit 1
}
if ($info.ProductName -ne "Modo Foco") {
    Write-Host "VERSIONINFO sem ProductName 'Modo Foco': '$($info.ProductName)'."
    exit 1
}
Add-Type -AssemblyName System.Drawing
$iconeEmbutido = [System.Drawing.Icon]::ExtractAssociatedIcon($exe)
if (-not $iconeEmbutido) {
    Write-Host "Executavel sem icone embutido."
    exit 1
}
Write-Host "VERSIONINFO $versaoTeste e icone embutido conferidos."

Copy-Item "target\release\modo-foco-app.exe" "ModoFoco.exe" -Force
$tamanho = [math]::Round((Get-Item "ModoFoco.exe").Length / 1MB, 2)
Write-Host "Pronto: ModoFoco.exe de teste $versaoTeste ($tamanho MB) na raiz de rust/."
Write-Host "Ele usa os mesmos perfis em %APPDATA%\ModoFoco. Nao e a release publicada."
