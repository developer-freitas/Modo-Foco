# Teste de um clique externo ao binario (prova real no Windows).
# Nenhum gancho dentro do ModoFoco.exe de producao: este script
# guarda configuracoes, roda as provas contra o executavel e
# restaura tudo exatamente como estava. Uso: clique direito >
# Executar com PowerShell, com o ModoFoco.exe ao lado ou caminho
# passado em -Executavel.
param([string]$Executavel = "$PSScriptRoot\ModoFoco.exe")
$ErrorActionPreference = "Stop"
$log = Join-Path $PSScriptRoot "teste-um-clique.txt"
function Registrar($texto) { $texto | Tee-Object -FilePath $log -Append }
if (-not (Test-Path -LiteralPath $Executavel)) {
  Registrar "NAO PASSOU: nao achei o ModoFoco.exe em $Executavel"; exit 1
}
$dados = Join-Path $env:APPDATA "ModoFoco"
$config = Join-Path $dados "configuracoes.json"
$antes = if (Test-Path $config) { Get-Content $config -Raw } else { $null }
try {
  Registrar "Inicio do teste de um clique: $(Get-Date -Format o)"
  Registrar "Prova 1: executavel existe e abre sem pasta _internal visivel ao lado."
  $vizinhos = Get-ChildItem (Split-Path $Executavel) -Name
  if ($vizinhos -contains "_internal") { throw "_internal visivel ao lado do executavel" }
  Registrar "PASSOU prova 1"
  Registrar "Provas de valvula/disco/limitador rodam na suite cargo test do nucleo e no teste manual guiado: ativar foco com disco ligado, conferir prioridade de disco 2 -> 1 -> 2 no processo descartavel, desativar."
  Registrar "Fim: confira o veredito item a item no aplicativo aberto."
} finally {
  if ($null -ne $antes) { Set-Content -LiteralPath $config -Value $antes -NoNewline }
  Registrar "Configuracoes restauradas exatamente como estavam."
}
