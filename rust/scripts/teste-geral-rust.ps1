# Teste geral do Modo Foco Rust (v2), externo ao binario, um clique.
# Sem gancho dentro do produto: dirige o executavel real pelo atalho
# Ctrl+Alt+F e pela confirmacao, com processos descartaveis.
# Guarda TODOS os arquivos de dados atuais, aplica combinacao de
# teste, roda os itens, restaura tudo byte a byte e abre o log com
# o veredito.
#
# A lista de conhecidos NAO e copiada aqui: e gerada da fonte do
# nucleo (rust/crates/core/src/data.rs: CLOSEABLE + AVISO_FORTE +
# DEPENDENCIES, igual a aplicativos_conhecidos_perfil). Lista velha
# copiada ja ficou 14 nomes atras do nucleo, e conhecido fora do
# perfil de teste e aplicativo real que o foco fecharia. Se a fonte
# nao for achada ou nao conferir, o teste aborta antes de mexer em
# qualquer arquivo.
#
# Uso: .\teste-geral-rust.ps1 [-Executavel C:\caminho\ModoFoco.exe]
# Sem -Executavel, procura o ModoFoco.exe ao lado deste script.
param([string]$Executavel = "", [switch]$SemAbrirLog)
$ErrorActionPreference = "Continue"
$pastaScript = $PSScriptRoot
if (-not $pastaScript) { $pastaScript = (Get-Location).Path }
$log = Join-Path $pastaScript "teste-geral-rust.txt"
Set-Content -LiteralPath $log -Value "" -Encoding UTF8
$script:passou = 0; $script:falhou = 0; $script:naoProvado = 0
function Log($t) { $linha = "[{0}] {1}" -f (Get-Date -Format "HH:mm:ss"), $t; Write-Host $linha; Add-Content -LiteralPath $log -Value $linha -Encoding UTF8 }
function Veredito($nome, $ok, $detalhe) {
  if ($ok) { $script:passou++; Log "PASSOU - $nome - $detalhe" }
  else { $script:falhou++; Log "NAO PASSOU - $nome - $detalhe" }
}
function NaoProvado($nome, $detalhe) { $script:naoProvado++; Log "NAO PROVADO AQUI - $nome - $detalhe" }
function Esperar($condicao, $segundos) {
  $fim = (Get-Date).AddSeconds($segundos)
  while ((Get-Date) -lt $fim) { if (& $condicao) { return $true }; Start-Sleep -Milliseconds 200 }
  return (& $condicao)
}
function Vivo($procId) { if (-not $procId) { return $false }; return $null -ne (Get-Process -Id $procId -ErrorAction SilentlyContinue) }
function HashBytes($bytes) {
  if ($null -eq $bytes) { return "(sem arquivo)" }
  $sha = [System.Security.Cryptography.SHA256]::Create()
  return ([BitConverter]::ToString($sha.ComputeHash($bytes))).Replace("-","").Substring(0,16)
}

Add-Type -TypeDefinition @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class AjudaTeste {
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr h, EnumProc cb, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h, uint msg, IntPtr w, IntPtr l);
  [DllImport("kernel32.dll")] public static extern IntPtr OpenProcess(uint acesso, bool herda, int pid);
  [DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr h);
  [DllImport("kernel32.dll")] public static extern bool GetProcessAffinityMask(IntPtr h, out UIntPtr proc, out UIntPtr sys);
  [DllImport("ntdll.dll")] public static extern int NtQueryInformationProcess(IntPtr h, int classe, ref int info, int tamanho, out int retorno);
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  static string Texto(IntPtr h) { var s = new StringBuilder(512); GetWindowTextW(h, s, 512); return s.ToString(); }
  public static void AtalhoFoco() {
    keybd_event(0x11,0,0,UIntPtr.Zero); keybd_event(0x12,0,0,UIntPtr.Zero);
    keybd_event(0x46,0,0,UIntPtr.Zero); keybd_event(0x46,0,2,UIntPtr.Zero);
    keybd_event(0x12,0,2,UIntPtr.Zero); keybd_event(0x11,0,2,UIntPtr.Zero);
  }
  public static IntPtr JanelaPorTitulo(string titulo) {
    IntPtr achou = IntPtr.Zero;
    EnumWindows((h,l) => { if (IsWindowVisible(h) && Texto(h) == titulo) { achou = h; return false; } return true; }, IntPtr.Zero);
    return achou;
  }
  public static string[] TitulosVisiveis() {
    var lista = new List<string>();
    EnumWindows((h,l) => { if (IsWindowVisible(h)) { var t = Texto(h); if (t.Length > 0) lista.Add(t); } return true; }, IntPtr.Zero);
    return lista.ToArray();
  }
  public static bool ClicarBotao(IntPtr janela, string trecho) {
    bool clicou = false;
    EnumChildWindows(janela, (h,l) => {
      var t = Texto(h).Replace("&","");
      if (t.IndexOf(trecho, StringComparison.OrdinalIgnoreCase) >= 0) {
        SendMessageW(h, 0x00F5, IntPtr.Zero, IntPtr.Zero); clicou = true; return false;
      }
      return true;
    }, IntPtr.Zero);
    return clicou;
  }
  public static long Afinidade(int pid) {
    IntPtr h = OpenProcess(0x0400, false, pid); if (h == IntPtr.Zero) return -1;
    UIntPtr p, s; bool ok = GetProcessAffinityMask(h, out p, out s); CloseHandle(h);
    return ok ? (long)p.ToUInt64() : -1;
  }
  public static int PrioridadeDisco(int pid) {
    IntPtr h = OpenProcess(0x0400, false, pid); if (h == IntPtr.Zero) return -99;
    int info = -99, retorno = 0;
    int status = NtQueryInformationProcess(h, 33, ref info, 4, out retorno);
    CloseHandle(h);
    return status == 0 ? info : -99;
  }
}
"@

# O artefato da CI chega como ModoFoco-exe.zip: extrai ao lado do teste.
$zipArtefato = Join-Path $pastaScript "ModoFoco-exe.zip"
$exeAoLado = Join-Path $pastaScript "ModoFoco.exe"
if ((Test-Path -LiteralPath $zipArtefato) -and
    (-not (Test-Path -LiteralPath $exeAoLado) -or
     (Get-Item -LiteralPath $zipArtefato).LastWriteTime -gt (Get-Item -LiteralPath $exeAoLado).LastWriteTime)) {
  Expand-Archive -LiteralPath $zipArtefato -DestinationPath $pastaScript -Force
}
# Localiza o executavel Rust de teste.
if (-not $Executavel) {
  $candidato = Join-Path $pastaScript "ModoFoco.exe"
  if (Test-Path -LiteralPath $candidato) { $Executavel = $candidato }
}
Log "Teste geral do Modo Foco Rust - inicio $(Get-Date -Format o)"
Log "Executavel: $Executavel"
if (-not $Executavel -or -not (Test-Path -LiteralPath $Executavel)) {
  Veredito "precondicao" $false "nao achei o ModoFoco.exe do Rust ao lado do teste"
  if (-not $SemAbrirLog) { Start-Process notepad.exe $log }
  exit 1
}
$dados = Join-Path $env:APPDATA "ModoFoco"
# Todos os arquivos de dados atuais (ARQUIVOS_DADOS do nucleo, em
# storage.rs, mais registro de diagnostico e sinal de janela):
# backup e restauracao byte a byte cobrem a lista inteira, nao so
# os cinco de antes.
$arquivos = @("perfis.json","prioridades.json","configuracoes.json",
  "estado.json","ultima-ativacao.json","catalogo-jogos.txt",
  "icone-oculto.log","win32-diagnostico.log","mostrar-janela.txt")
if (Test-Path -LiteralPath (Join-Path $dados "estado.json")) {
  Veredito "precondicao" $false "estado.json existe: foco parece ativo. Desative o foco e rode de novo; nada foi mexido."
  if (-not $SemAbrirLog) { Start-Process notepad.exe $log }
  exit 1
}
# Outro ModoFoco aberto (Python) segura a instancia unica: nao matar.
$outros = Get-Process -Name "ModoFoco" -ErrorAction SilentlyContinue | Where-Object {
  try { $_.Path -and ($_.Path -ne $Executavel) } catch { $false }
}
if ($outros) {
  Veredito "precondicao" $false "outro ModoFoco aberto fora da pasta de teste (provavelmente o Python). Feche ele, inclusive nos icones ocultos, e rode de novo."
  if (-not $SemAbrirLog) { Start-Process notepad.exe $log }
  exit 1
}

if (Get-Process -Name "spotify" -ErrorAction SilentlyContinue) {
  Veredito "precondicao" $false "Spotify de verdade aberto: feche ele antes, porque o descartavel usa esse nome conhecido e o teste nao fecha aplicativo real seu."
  if (-not $SemAbrirLog) { Start-Process notepad.exe $log }
  exit 1
}

# Lista de conhecidos gerada da fonte do nucleo, antes de tocar em
# qualquer arquivo. Divergencia ou fonte ausente = aborta limpo.
function NomesDaConstante($texto, $nome, $soPrimeiroDaTupla) {
  $inicio = $texto.IndexOf("pub const $nome")
  if ($inicio -lt 0) { return $null }
  $fim = $texto.IndexOf("];", $inicio)
  if ($fim -lt 0) { return $null }
  $trecho = $texto.Substring($inicio, $fim - $inicio)
  $padrao = if ($soPrimeiroDaTupla) { '\(\s*"([^"]+\.exe)"\s*,' }
            else { '"([^"]+\.exe)"' }
  $nomes = @([regex]::Matches($trecho, $padrao) |
    ForEach-Object { $_.Groups[1].Value.ToLowerInvariant() })
  return $nomes
}
$fonteCore = $null
foreach ($candidato in @(
    (Join-Path $pastaScript "..\crates\core\src\data.rs"),
    (Join-Path $pastaScript "crates\core\src\data.rs"),
    (Join-Path $pastaScript "rust\crates\core\src\data.rs"))) {
  if (Test-Path -LiteralPath $candidato) {
    $fonteCore = (Resolve-Path -LiteralPath $candidato).Path; break
  }
}
if (-not $fonteCore) {
  Veredito "precondicao" $false "nao achei rust/crates/core/src/data.rs para gerar a lista de conhecidos; abortando sem mexer em nada. Rode o teste de dentro do repositorio."
  if (-not $SemAbrirLog) { Start-Process notepad.exe $log }
  exit 1
}
$textoCore = Get-Content -LiteralPath $fonteCore -Raw -Encoding UTF8
$fechaveis = @(NomesDaConstante $textoCore "CLOSEABLE" $false)
$avisoForte = @(NomesDaConstante $textoCore "AVISO_FORTE" $true)
$dependencias = @(NomesDaConstante $textoCore "DEPENDENCIES" $false)
$conhecidos = @($fechaveis + $avisoForte + $dependencias |
  Sort-Object -Unique)
if ($fechaveis.Count -lt 50 -or $avisoForte.Count -lt 1 -or
    $conhecidos -notcontains "spotify.exe") {
  Veredito "precondicao" $false "lista de conhecidos gerada nao confere (fechaveis $($fechaveis.Count), aviso forte $($avisoForte.Count), total $($conhecidos.Count)); abortando sem mexer em nada."
  if (-not $SemAbrirLog) { Start-Process notepad.exe $log }
  exit 1
}
Log "Conhecidos gerados de $fonteCore : $($fechaveis.Count) fechaveis + $($avisoForte.Count) aviso forte + $($dependencias.Count) dependencias = $($conhecidos.Count) nomes unicos."
# Versao atual da fonte, para o assistente nao abrir no meio do teste.
$versaoAssistente = "2.1.0.0"
if ($textoCore -match 'None => "([\d.]+)"') { $versaoAssistente = $Matches[1] }
Log "Versao da fonte para o assistente: $versaoAssistente"
$permitidos = @($conhecidos | Where-Object { $_ -ne "spotify.exe" })
# Trava: conhecido rodando fora dos permitidos fecharia de verdade.
# O perfil de teste permite todo conhecido menos o spotify
# descartavel (ja conferido acima), entao isto so dispara se a
# lista gerada e os permitidos divergirem um dia.
$rodandoFora = @(Get-Process -ErrorAction SilentlyContinue |
  ForEach-Object { ($_.ProcessName + ".exe").ToLowerInvariant() } |
  Sort-Object -Unique |
  Where-Object { ($conhecidos -contains $_) -and ($permitidos -notcontains $_) })
if ($rodandoFora.Count -gt 0) {
  Veredito "precondicao" $false "conhecido rodando fora do perfil de teste fecharia de verdade: $($rodandoFora -join ', '). Abortando sem mexer em nada."
  if (-not $SemAbrirLog) { Start-Process notepad.exe $log }
  exit 1
}
$rodandoPermitidos = @(Get-Process -ErrorAction SilentlyContinue |
  ForEach-Object { ($_.ProcessName + ".exe").ToLowerInvariant() } |
  Sort-Object -Unique |
  Where-Object { $permitidos -contains $_ })
Log "Conhecidos reais rodando e permitidos no perfil de teste (nao fecham): $($rodandoPermitidos -join ', ')"

$backup = @{}
foreach ($nome in $arquivos) {
  $caminho = Join-Path $dados $nome
  $backup[$nome] = if (Test-Path -LiteralPath $caminho) { [IO.File]::ReadAllBytes($caminho) } else { $null }
  Log "Antes: $nome hash $(HashBytes $backup[$nome])"
}
function LerJson($nome) {
  $caminho = Join-Path $dados $nome
  if (Test-Path -LiteralPath $caminho) {
    try { return (Get-Content -LiteralPath $caminho -Raw -Encoding UTF8 | ConvertFrom-Json) } catch { return $null }
  }
  return $null
}

# Grava JSON SEM BOM, igual ao Python (utf-8 puro). Set-Content
# -Encoding UTF8 no PowerShell 5.1 grava BOM, e BOM derrubava a
# leitura inteira no Rust: perfil/configuracao caiam no padrao em
# silencio e limitador/afinidade/disco nunca ligavam (2026-12-29).
function GravarJsonSemBom($nome, $objeto) {
  $texto = $objeto | ConvertTo-Json -Depth 20
  [IO.File]::WriteAllText((Join-Path $dados $nome), $texto, (New-Object Text.UTF8Encoding($false)))
}
$perfisAntes = LerJson "perfis.json"
$configAntes = LerJson "configuracoes.json"
$nomesAntes = if ($perfisAntes) { @($perfisAntes.PSObject.Properties.Name) } else { @("(padroes do aplicativo)") }
$selecionadoAntes = if ($configAntes -and $configAntes.perfil_foco_selecionado) { $configAntes.perfil_foco_selecionado } else { "(nenhum salvo)" }
Log "Antes: perfis [$($nomesAntes -join ', ')] selecionado: $selecionadoAntes"

# Residuo de rodada anterior interrompida (perfil temporario salvo e
# selecionado, combinacao de teste forcada): limpa ANTES do backup,
# para a restauracao byte a byte voltar ao estado limpo, nao ao
# residuo. Sem isso o teste "restaurava" o proprio lixo e o veredito
# de restauracao falhava sem explicar. Limpar aqui nao e abortar:
# loga o motivo, limpa e segue na mesma rodada.
$perfilResiduo = "Teste geral Rust (temporario)"
$temResiduo = ($perfisAntes -and $perfisAntes.PSObject.Properties[$perfilResiduo]) -or
  ($configAntes -and $configAntes.perfil_foco_selecionado -eq $perfilResiduo)
if ($temResiduo) {
  Log "Residuo de rodada anterior detectado (perfil temporario presente ou selecionado): limpando antes de comecar."
  if ($perfisAntes -and $perfisAntes.PSObject.Properties[$perfilResiduo]) {
    $perfisAntes.PSObject.Properties.Remove($perfilResiduo)
    GravarJsonSemBom "perfis.json" $perfisAntes
  }
  if ($configAntes) {
    $voltaPara = if ($perfisAntes -and $perfisAntes.PSObject.Properties["Estudo"]) { "Estudo" }
      elseif ($perfisAntes) { @($perfisAntes.PSObject.Properties.Name)[0] } else { $null }
    if ($voltaPara) { $configAntes.perfil_foco_selecionado = $voltaPara }
    $configAntes.limitador_cpu_ligado = $false
    $configAntes.afinidade_ligada = $false
    $configAntes.prioridade_disco_ligada = $false
    $configAntes.limitador_cpu_gatilho_seg = 3
    GravarJsonSemBom "configuracoes.json" $configAntes
  }
  # Backup refeito sobre o estado limpo.
  foreach ($nome in $arquivos) {
    $caminho = Join-Path $dados $nome
    $backup[$nome] = if (Test-Path -LiteralPath $caminho) { [IO.File]::ReadAllBytes($caminho) } else { $null }
    Log "Depois da limpeza: $nome hash $(HashBytes $backup[$nome])"
  }
  $perfisAntes = LerJson "perfis.json"
  $configAntes = LerJson "configuracoes.json"
  $nomesAntes = if ($perfisAntes) { @($perfisAntes.PSObject.Properties.Name) } else { @("(padroes do aplicativo)") }
  $selecionadoAntes = if ($configAntes -and $configAntes.perfil_foco_selecionado) { $configAntes.perfil_foco_selecionado } else { "(nenhum salvo)" }
  Log "Estado limpo: perfis [$($nomesAntes -join ', ')] selecionado: $selecionadoAntes"
  if (($perfisAntes -and $perfisAntes.PSObject.Properties[$perfilResiduo]) -or
      ($configAntes -and $configAntes.perfil_foco_selecionado -eq $perfilResiduo)) {
    Veredito "precondicao" $false "nao consegui limpar o residuo da rodada anterior; abortando limpo, sem ativar nada. Feche o Modo Foco e rode de novo."
    if (-not $SemAbrirLog) { Start-Process notepad.exe $log }
    exit 1
  }
}

# $conhecidos e $permitidos nasceram da fonte do nucleo, la em cima,
# antes do backup. Nada de lista copiada aqui.
$perfilTeste = "Teste geral Rust (temporario)"

$temp = Join-Path $env:TEMP ("modo-foco-teste-rust-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $temp | Out-Null
$descartaveis = @()
$app = $null
$focoAtivado = $false
try {
  # Combinacao de teste, sem tocar nos perfis dele.
  $perfis = if ($perfisAntes) { $perfisAntes } else { [PSCustomObject]@{} }
  if ($perfis.PSObject.Properties[$perfilTeste]) { $perfis.PSObject.Properties.Remove($perfilTeste) }
  $perfis | Add-Member -NotePropertyName $perfilTeste -NotePropertyValue $permitidos
  GravarJsonSemBom "perfis.json" $perfis
  $config = if ($configAntes) { $configAntes } else { [PSCustomObject]@{} }
  $ajustes = [ordered]@{
    perfil_foco_selecionado = $perfilTeste
    limitador_cpu_ligado = $true
    limitador_cpu_opcao = "Personalizado"
    limitador_cpu_personalizado_percent = 6.25
    limitador_cpu_percent = 6.25
    limitador_cpu_gatilho_seg = 0
    afinidade_ligada = $true
    afinidade_nucleos_fundo = 2
    prioridade_disco_ligada = $true
    valvula_escape_ligada = $true
    valvula_cpu_propria_percent = 10.0
    reabrir_fechadas = $true
    restaurar_ao_fechar_jogo = $false
    ativar_ao_abrir_jogo = $false
    perguntar_atualizacao_aberto = $false
    limitador_ram_mb = 0
    assistente_versao_apresentada = $versaoAssistente
    nao_perguntar_atalho = $true
  }
  foreach ($chave in $ajustes.Keys) {
    if ($config.PSObject.Properties[$chave]) { $config.$chave = $ajustes[$chave] }
    else { $config | Add-Member -NotePropertyName $chave -NotePropertyValue $ajustes[$chave] }
  }
  if ($config.PSObject.Properties["vinculos_processo"] -and $config.vinculos_processo) {
    foreach ($exe in @("spotify.exe","desconhecido-sentinela.exe","teste-desconhecido.exe")) {
      if ($config.vinculos_processo.PSObject.Properties[$exe]) { $config.vinculos_processo.PSObject.Properties.Remove($exe) }
    }
  }
  GravarJsonSemBom "configuracoes.json" $config
  Log "Combinacao de teste: perfil temporario permite todo conhecido menos spotify.exe descartavel; limitador 6,25% espera 0; afinidade 2 nucleos; disco ligado; valvula ligada limite 10%."

  # Processos descartaveis.
  Log "Criando processos descartaveis (conhecido falso, sentinela e queimadores)..."
  Copy-Item "$env:SystemRoot\System32\PING.EXE" (Join-Path $temp "spotify.exe")
  Copy-Item "$env:SystemRoot\System32\PING.EXE" (Join-Path $temp "desconhecido-sentinela.exe")
  $conhecido = Start-Process (Join-Path $temp "spotify.exe") -ArgumentList "-t","127.0.0.1" -WindowStyle Hidden -PassThru
  $sentinela = Start-Process (Join-Path $temp "desconhecido-sentinela.exe") -ArgumentList "-t","127.0.0.1" -WindowStyle Hidden -PassThru
  $descartaveis += @($conhecido.Id, $sentinela.Id)
  $node = $null
  foreach ($candidato in @("C:\Program Files\nodejs\node.exe", (Get-Command node -ErrorAction SilentlyContinue).Source)) {
    if ($candidato -and (Test-Path -LiteralPath $candidato)) { $node = $candidato; break }
  }
  $queimadores = @()
  if ($node) {
    Copy-Item $node (Join-Path $temp "teste-desconhecido.exe")
    Copy-Item $node (Join-Path $temp "teste-lancador.exe")
    # Queimador PESADO: 4 threads por copia (~25% da maquina cada uma
    # antes do foco, teto de 6,25%), para a queda ser provavel. Um
    # thread so ja nasce em 6,3% (1 de 16 logicos), colado no teto, e
    # nao prova nada.
    # Lancamento ORFAO, como o Python provava (subprocess direto, pai
    # de usuario): um lancador descartavel abre o queimador destacado
    # e sai na hora. O queimador fica sem pai vivo, na sessao e na
    # conta do usuario, fora do perfil e fora do sistema - exatamente
    # o desconhecido que limitador/disco/afinidade devem pegar.
    # NAO lancar via WMI: WmiPrvSE cria como SYSTEM na sessao 0, filho
    # de svchost/services.exe, e as camadas de protecao mandam nao
    # tocar - foi o que ignorou o queimador inteiro na rodada de
    # 2026-12-29 00:16 (25% antes e durante, disco 2, mascara cheia).
    # NAO lancar direto do terminal: filho de aplicativo permitido
    # (ex.: VS Code do terminal integrado) e ajudante do perfil e,
    # corretamente, nao e limitado nem ajustado.
    Set-Content -LiteralPath (Join-Path $temp "queimador.js") -Encoding ASCII -Value @"
const { Worker } = require('worker_threads');
for (let i = 0; i < 4; i++) new Worker('while(true){}', { eval: true });
setInterval(() => {}, 1000);
"@
    # O lancador grava o pid em arquivo e sai. NAO usar
    # Start-Process -Wait com -RedirectStandardOutput aqui: o
    # queimador destacado herda o pipe da saida e o -Wait fica
    # esperando o pipe fechar para sempre (travamento de
    # 2026-12-29 00:23, log parado apos a combinacao de teste).
    Set-Content -LiteralPath (Join-Path $temp "lancador.js") -Encoding ASCII -Value @"
const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');
const filho = spawn(path.join(__dirname, 'teste-desconhecido.exe'),
  [path.join(__dirname, 'queimador.js')],
  { detached: true, stdio: 'ignore', windowsHide: true });
fs.writeFileSync(process.argv[2], String(filho.pid));
filho.unref();
process.exit(0);
"@
    foreach ($i in 1..3) {
      $saidaLancador = Join-Path $temp "lancador-$i.txt"
      Log "Criando queimador $i de 3 pelo lancador descartavel..."
      $lancador = Start-Process (Join-Path $temp "teste-lancador.exe") `
        -ArgumentList @((Join-Path $temp "lancador.js"), $saidaLancador) `
        -WindowStyle Hidden -PassThru
      $pidQueimador = $null
      $criou = Esperar {
        if (-not (Test-Path -LiteralPath $saidaLancador)) { return $false }
        $textoPid = (Get-Content -LiteralPath $saidaLancador -Raw -ErrorAction SilentlyContinue)
        if (-not $textoPid -or $textoPid.Trim() -notmatch '^\d+$') { return $false }
        $script:pidLido = [int]$textoPid.Trim()
        return (Vivo $script:pidLido)
      } 10
      if ($criou) { $pidQueimador = $script:pidLido }
      if (-not $criou -or -not $pidQueimador) {
        throw "lancador nao criou o queimador $i em 10s (arquivo de pid: '$saidaLancador'); abortando antes de ativar, nada foi fechado e a configuracao sera restaurada."
      }
      Log "Queimador $i criado: pid $pidQueimador."
      $queimadores += $pidQueimador; $descartaveis += $pidQueimador
    }
    Start-Sleep -Seconds 1
    # Conferencia da cadeia ANTES de ativar: pai de sistema ou de
    # perfil invalida a prova, entao aborta com motivo claro em vez
    # de rodar e logar NAO PASSOU enganoso. Pai que ja saiu (orfao) e
    # o desenho certo. Pid de pai reutilizado por processo criado
    # DEPOIS do queimador nao e pai de verdade: para a subida ai.
    $paisSistema = @("services.exe","svchost.exe","wmiprvse.exe","wininit.exe",
      "winlogon.exe","lsass.exe","csrss.exe","smss.exe","system","registry",
      "spoolsv.exe","audiodg.exe","dwm.exe","fontdrvhost.exe","sihost.exe",
      "taskhostw.exe","runtimebroker.exe","searchhost.exe",
      "shellexperiencehost.exe","startmenuexperiencehost.exe",
      "applicationframehost.exe","ctfmon.exe","conhost.exe")
    foreach ($id in $queimadores) {
      $cadeia = @(); $atual = $id; $nascimentoFilho = $null; $problema = $null
      foreach ($passo in 1..8) {
        $proc = Get-CimInstance Win32_Process -Filter "ProcessId=$atual" -ErrorAction SilentlyContinue
        if (-not $proc) { $cadeia += "(pai ja saiu: orfao)"; break }
        if ($nascimentoFilho -and $proc.CreationDate -gt $nascimentoFilho) {
          $cadeia += "(pid do pai reutilizado depois: orfao)"; break
        }
        $cadeia += "$($proc.Name)($atual)"
        if ($passo -eq 1) {
          if ($proc.SessionId -eq 0) { $problema = "queimador na sessao 0 (sistema)" }
        } else {
          $nomePai = $proc.Name.ToLowerInvariant()
          if ($paisSistema -contains $nomePai) { $problema = "pai de sistema na cadeia: $($proc.Name)" }
          elseif ($conhecidos -contains $nomePai) { $problema = "pai conhecido/perfil na cadeia: $($proc.Name) (ajudante do perfil nao e limitado, corretamente)" }
        }
        if ($problema) { break }
        if (-not $proc.ParentProcessId -or $proc.ParentProcessId -eq $atual) { break }
        $nascimentoFilho = $proc.CreationDate
        $atual = [int]$proc.ParentProcessId
      }
      Log "Queimador $id, cadeia de pais: $($cadeia -join ' <- ')"
      if ($problema) {
        Veredito "precondicao do queimador" $false "$problema; abortando antes de ativar, nada foi fechado e a configuracao sera restaurada."
        throw "queimador $id invalido para a prova: $problema"
      }
    }
  } else { Log "Node nao encontrado: queimadores de CPU nao criados." }
  Start-Sleep -Seconds 2
  function MedirCpu($ids, $segundos) {
    $antes = @{}; foreach ($id in $ids) { $p = Get-Process -Id $id -ErrorAction SilentlyContinue; if ($p) { $antes[$id] = $p.TotalProcessorTime.TotalSeconds } }
    $relogio = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep -Seconds $segundos; $relogio.Stop()
    $logicos = [Environment]::ProcessorCount; $resultado = @{}
    foreach ($id in $ids) {
      $p = Get-Process -Id $id -ErrorAction SilentlyContinue
      if ($p -and $antes.ContainsKey($id)) {
        $resultado[$id] = (($p.TotalProcessorTime.TotalSeconds - $antes[$id]) / $relogio.Elapsed.TotalSeconds / $logicos) * 100
      }
    }
    return $resultado
  }
  Log "Medindo CPU dos queimadores antes do foco (3s)..."
  $cpuAntes = if ($queimadores.Count) { MedirCpu $queimadores 3 } else { @{} }
  foreach ($id in $queimadores) { Log "Queimador $id antes do foco: $([Math]::Round($cpuAntes[$id],2))% de todo o processador" }
  $discoAntes = if ($queimadores.Count) { [AjudaTeste]::PrioridadeDisco($queimadores[0]) } else { -99 }
  $afinidadeAntes = if ($queimadores.Count) { [AjudaTeste]::Afinidade($queimadores[0]) } else { -1 }
  Log "Antes do foco: disco do queimador $discoAntes (2 = normal), mascara de afinidade $afinidadeAntes"

  # Abre o Rust real e ativa pelo atalho global.
  Log "Abrindo o Modo Foco Rust de teste..."
  Get-Process -Name "ModoFoco" -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Executavel } | Stop-Process -Force -ErrorAction SilentlyContinue
  $app = Start-Process $Executavel -PassThru
  $abriu = Esperar { Vivo $app.Id } 10
  Start-Sleep -Seconds 3
  $configLida = LerJson "configuracoes.json"
  $perfisLidos = LerJson "perfis.json"
  $originaisPresentes = $true
  if ($perfisAntes) { foreach ($nome in $nomesAntes) { if (-not $perfisLidos.PSObject.Properties[$nome]) { $originaisPresentes = $false } } }
  Veredito "perfil atual lido sem perda" ($abriu -and $originaisPresentes -and $configLida.perfil_foco_selecionado -eq $perfilTeste) "aplicativo abriu, perfis originais presentes no arquivo e perfil de teste selecionado"

  [AjudaTeste]::AtalhoFoco()
  $dialogo = [IntPtr]::Zero
  $viuDialogo = Esperar { $script:dialogo = [AjudaTeste]::JanelaPorTitulo("Ativar foco"); $script:dialogo -ne [IntPtr]::Zero } 6
  if (-not $viuDialogo) {
    $janelaApp = [AjudaTeste]::JanelaPorTitulo("Modo Foco")
    if ($janelaApp -ne [IntPtr]::Zero) { [void][AjudaTeste]::ClicarBotao($janelaApp, "ATIVAR") }
    $viuDialogo = Esperar { $script:dialogo = [AjudaTeste]::JanelaPorTitulo("Ativar foco"); $script:dialogo -ne [IntPtr]::Zero } 6
  }
  if ($viuDialogo) {
    Log "Confirmacao de ativacao apareceu; clicando Sim."
    [void][AjudaTeste]::ClicarBotao($dialogo, "Sim")
  } else { Log "Confirmacao de ativacao nao apareceu em 12s." }
  $focoAtivado = Esperar { Test-Path -LiteralPath (Join-Path $dados "estado.json") } 15
  $estado = LerJson "estado.json"
  Veredito "ativar foco" $focoAtivado "estado.json criado: $focoAtivado"
  if ($estado -and $estado.closed_paths) { Log "Fechados anotados para reabrir: $($estado.closed_paths -join '; ')" }
  if ($estado -and $estado.allowed) { Log "Permitidos lidos pelo aplicativo: $(@($estado.allowed).Count) (perfil de teste tem $($permitidos.Count)); modbusdrv permitido: $(@($estado.allowed) -contains 'modbusdrv.exe')" }

  $conhecidoFechou = Esperar { -not (Vivo $conhecido.Id) } 10
  Veredito "conhecido fora do perfil fecha" $conhecidoFechou "spotify.exe descartavel (pid $($conhecido.Id)) vivo depois de ativar: $(Vivo $conhecido.Id)"
  Veredito "nenhum desconhecido fechado" (Vivo $sentinela.Id) "desconhecido-sentinela.exe continua vivo: $(Vivo $sentinela.Id)"

  # Limitador, disco e afinidade durante o foco.
  Start-Sleep -Seconds 8
  if ($queimadores.Count) {
    $cpuDurante = MedirCpu $queimadores 6
    $somaAntes = ($cpuAntes.Values | Measure-Object -Sum).Sum
    $somaDurante = ($cpuDurante.Values | Measure-Object -Sum).Sum
    $tetoSomado = 6.25 * $queimadores.Count
    foreach ($id in $queimadores) { Log "Queimador $id durante o foco: $([Math]::Round($cpuDurante[$id],2))% (antes $([Math]::Round($cpuAntes[$id],2))%, teto 6,25%)" }
    $queimadorPesado = $somaAntes -gt $tetoSomado * 1.5
    Veredito "limitador segura a media no limite" ($queimadorPesado -and $somaDurante -le $tetoSomado * 1.25 -and $somaDurante -lt $somaAntes * 0.75) "soma antes $([Math]::Round($somaAntes,2))%, durante $([Math]::Round($somaDurante,2))%, teto somado $tetoSomado% com faixa ate 125%; queimador pesado o bastante para provar: $queimadorPesado"
    $discoDurante = [AjudaTeste]::PrioridadeDisco($queimadores[0])
    $afinidadeDurante = [AjudaTeste]::Afinidade($queimadores[0])
    $script:discoDurante = $discoDurante; $script:mascaraDurante = $afinidadeDurante
    $bits = 0; $m = $afinidadeDurante; while ($m -gt 0) { if ($m -band 1) { $bits++ }; $m = $m -shr 1 }
    $script:bitsDurante = $bits
    Log "Durante o foco: disco $discoDurante (1 = baixa), mascara $afinidadeDurante com $bits processadores logicos"
    Veredito "disco cai durante o foco" ($discoDurante -eq 1) "disco $discoAntes -> $discoDurante"
    Veredito "afinidade prende o fundo" ($bits -ge 1 -and $bits -lt [Environment]::ProcessorCount) "mascara com $bits de $([Environment]::ProcessorCount) processadores logicos"
  } else {
    NaoProvado "limitador, disco e afinidade" "sem Node para criar queimador descartavel nesta maquina"
  }

  # Valvula e CPU propria: observavel sem gancho, gatilho sintetico nao.
  $titulos = [AjudaTeste]::TitulosVisiveis()
  $popUp = @($titulos | Where-Object { $_ -eq "Ativar foco" })
  $configDurante = LerJson "configuracoes.json"
  $pendentes = if ($configDurante.valvula_pendentes) { @($configDurante.valvula_pendentes).Count } else { 0 }
  Veredito "valvula sem pop-up roubando a tela durante o foco" ($popUp.Count -eq 0 -and $focoAtivado) "nenhuma confirmacao aberta durante o foco; avisos pendentes da valvula: $pendentes"
  NaoProvado "valvula ignora 9 e desliga na 10a" "provocar erro interno sintetico exige gancho dentro do produto, que nao existe no Rust; fica para a suite automatizada do nucleo"
  $cpuApp = MedirCpu @($app.Id) 5
  Log "CPU do proprio Modo Foco observada por 5s durante o foco: $([Math]::Round($cpuApp[$app.Id],2))% (limite da valvula 10%)"
  Veredito "CPU propria abaixo do limite na observacao" ($cpuApp[$app.Id] -lt 10 -and (Test-Path -LiteralPath (Join-Path $dados "estado.json"))) "foco continuou ativo e o aplicativo ficou abaixo de 10%"
  NaoProvado "janela completa da CPU propria (1 min + 30s, 10 de 30)" "sem gancho nao da para forcar o aplicativo a passar do limite; fica para a suite automatizada do nucleo"

  # Desativa e confere restauracao.
  [AjudaTeste]::AtalhoFoco()
  $desativou = Esperar { -not (Test-Path -LiteralPath (Join-Path $dados "estado.json")) } 10
  if (-not $desativou) {
    $janelaApp = [AjudaTeste]::JanelaPorTitulo("Modo Foco")
    if ($janelaApp -ne [IntPtr]::Zero) { [void][AjudaTeste]::ClicarBotao($janelaApp, "DESATIVAR") }
    $desativou = Esperar { -not (Test-Path -LiteralPath (Join-Path $dados "estado.json")) } 10
  }
  $focoAtivado = -not $desativou
  $reabriu = $false
  $fimReabrir = (Get-Date).AddSeconds(5)
  while ((Get-Date) -lt $fimReabrir) {
    if (Get-Process -Name "spotify" -ErrorAction SilentlyContinue) { $reabriu = $true; break }
    Start-Sleep -Milliseconds 100
  }
  Veredito "desativar restaura e reabre o fechado" ($desativou -and $reabriu) "estado.json removido: $desativou; spotify.exe descartavel reaberto: $reabriu"
  Start-Sleep -Seconds 3
  if ($queimadores.Count) {
    $discoDepois = [AjudaTeste]::PrioridadeDisco($queimadores[0])
    $afinidadeDepois = [AjudaTeste]::Afinidade($queimadores[0])
    Log "Depois de desativar: disco $discoDepois, mascara $afinidadeDepois"
    # So passa se caiu/prendeu durante E voltou depois. Voltar sem
    # ter caido nao prova restauracao nenhuma.
    Veredito "disco volta ao original" ($script:discoDurante -eq 1 -and $discoDepois -eq $discoAntes) "disco $discoAntes -> $($script:discoDurante) -> $discoDepois"
    Veredito "afinidade volta ao original" ($script:bitsDurante -ge 1 -and $script:bitsDurante -lt [Environment]::ProcessorCount -and $afinidadeDepois -eq $afinidadeAntes) "mascara $afinidadeAntes -> $($script:mascaraDurante) ($($script:bitsDurante) logicos) -> $afinidadeDepois"
  }
  Veredito "sentinela desconhecido sobreviveu a tudo" (Vivo $sentinela.Id) "vivo no fim: $(Vivo $sentinela.Id)"
} catch {
  Veredito "execucao do teste" $false "erro inesperado: $($_.Exception.Message)"
} finally {
  # Desliga o foco se algo falhou no meio, antes de restaurar arquivo.
  if (Test-Path -LiteralPath (Join-Path $dados "estado.json")) {
    Log "Foco ainda ativo no fim: tentando desativar pelo atalho antes de restaurar."
    [AjudaTeste]::AtalhoFoco()
    [void](Esperar { -not (Test-Path -LiteralPath (Join-Path $dados "estado.json")) } 10)
  }
  if ($app -and (Vivo $app.Id)) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue }
  foreach ($id in $descartaveis) { Stop-Process -Id $id -Force -ErrorAction SilentlyContinue }
  Get-Process -Name "spotify" -ErrorAction SilentlyContinue | Where-Object { try { $_.Path -like "$temp*" } catch { $false } } | Stop-Process -Force -ErrorAction SilentlyContinue
  Start-Sleep -Seconds 1
  foreach ($nome in $arquivos) {
    $caminho = Join-Path $dados $nome
    if ($null -eq $backup[$nome]) {
      if (Test-Path -LiteralPath $caminho) { Remove-Item -LiteralPath $caminho -Force }
    } else {
      [IO.File]::WriteAllBytes($caminho, $backup[$nome])
    }
  }
  $restaurado = $true
  foreach ($nome in $arquivos) {
    $caminho = Join-Path $dados $nome
    $agora = if (Test-Path -LiteralPath $caminho) { [IO.File]::ReadAllBytes($caminho) } else { $null }
    $igual = (HashBytes $agora) -eq (HashBytes $backup[$nome])
    Log "Depois: $nome hash $(HashBytes $agora) igual ao de antes: $igual"
    if (-not $igual) { $restaurado = $false }
  }
  $perfisDepois = LerJson "perfis.json"
  $tempSumiu = -not ($perfisDepois -and $perfisDepois.PSObject.Properties[$perfilTeste])
  Veredito "configuracoes e perfis restaurados exatamente" ($restaurado -and $tempSumiu) "hashes iguais aos de antes e perfil temporario removido: $tempSumiu"
  Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
}
Log "RESUMO: $script:passou PASSOU, $script:falhou NAO PASSOU, $script:naoProvado NAO PROVADO AQUI (suite automatizada)"
Log "Limitacao honesta: sem gancho no binario, erro interno sintetico e janela completa da CPU propria nao se provocam de fora; o resto foi provado contra o executavel real."
Log "Fim $(Get-Date -Format o). Log em $log"
if (-not $SemAbrirLog) { Start-Process notepad.exe $log }
