# Compila o Modo Foco v2 (Rust) no Windows e deixa o ModoFoco.exe
# na raiz do projeto. Uso: powershell -ExecutionPolicy Bypass -File scripts\compilar-windows.ps1
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Host "Rust nao encontrado. Instale pelo https://rustup.rs e rode de novo."
    exit 1
}

# Icone nao fica versionado: gera do modo_foco.ico.b64 da raiz do
# repositorio (pasta rust/ fica dentro dele), igual a CI faz.
$icone = "crates\app\resources\modo_foco.ico"
if (-not (Test-Path $icone)) {
    $b64Fonte = "..\modo_foco.ico.b64"
    if (Test-Path $b64Fonte) {
        $b64 = (Get-Content $b64Fonte -Raw) -replace '\s', ''
        New-Item -ItemType Directory -Force (Split-Path $icone) | Out-Null
        [IO.File]::WriteAllBytes((Join-Path (Get-Location) $icone), [Convert]::FromBase64String($b64))
    }
}

Write-Host "Rodando testes..."
cargo test --workspace
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "Compilando release..."
cargo build --release -p modo-foco-app
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Copy-Item "target\release\modo-foco-app.exe" "ModoFoco.exe" -Force
$tamanho = [math]::Round((Get-Item "ModoFoco.exe").Length / 1MB, 2)
Write-Host "Pronto: ModoFoco.exe ($tamanho MB) na raiz do projeto."
Write-Host "Ele usa os mesmos perfis do Python em %APPDATA%\ModoFoco."
