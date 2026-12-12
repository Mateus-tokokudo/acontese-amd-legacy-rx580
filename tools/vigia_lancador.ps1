# Vigia de uma partida aberta pelo lançador (ele a chama no Jogar, se este arquivo estiver ao lado do .exe, com
# -LarpPid e -LogsLancador). Numa pasta por partida:
#   - monitor.ps1 (RAM, VRAM e disco livre a cada 5 s) e branco.ps1 (detector de tela branca), da mesma pasta deste script;
#   - guarda de RAM: se a RAM livre ficar abaixo de -RamLivreMinGB por 3 leituras seguidas (6 s), encerra SÓ esse
#     processo do motor (nunca outro);
#   - no fim copia play.log, telemetry.jsonl, vkd3d.log e (se -ArquivoIni for dado) o settings.ini do início e do fim.
# As capturas do detector ficam só na sua máquina: não as publique (são telas do jogo).
param(
    [double]$RamLivreMinGB = 1.0,
    [int]$EsperaMin = 120,
    [Parameter(Mandatory)][string]$LogsLancador,
    [int]$LarpPid = 0,
    [string]$PastaRodadas = (Join-Path $PSScriptRoot 'rodadas'),
    [string]$ArquivoIni = '',
    [string]$Processo = 'larp'
)
$ErrorActionPreference = 'Continue'
[Threading.Thread]::CurrentThread.CurrentCulture = [Globalization.CultureInfo]::InvariantCulture
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$pasta = Join-Path $PastaRodadas $stamp
New-Item -ItemType Directory -Force $pasta | Out-Null
$log = Join-Path $pasta 'vigia.txt'
function Anotar($s) { "{0:HH:mm:ss} {1}" -f (Get-Date), $s | Tee-Object $log -Append }
Anotar "vigia pronta; esperando $Processo (até $EsperaMin min); RAM livre mínima $RamLivreMinGB GB"
$fim = (Get-Date).AddMinutes($EsperaMin)
if ($LarpPid) { $p = Get-Process -Id $LarpPid -ErrorAction SilentlyContinue; if (-not $p) { Anotar "pid $LarpPid já saiu"; return } }
while (-not $p -and -not ($p = Get-Process $Processo -ErrorAction SilentlyContinue | Select-Object -First 1)) {
    if ((Get-Date) -gt $fim) { Anotar "$Processo não apareceu: vigia encerrada"; return }
    Start-Sleep 2
}
$null = $p.Handle
Anotar "pid $($p.Id) apareceu"
if ($ArquivoIni -and (Test-Path $ArquivoIni)) { Copy-Item $ArquivoIni (Join-Path $pasta 'settings_inicio.ini') }
$mon = Start-Process powershell -ArgumentList '-NoProfile', '-File', (Join-Path $PSScriptRoot 'monitor.ps1'), '-Saida', (Join-Path $pasta 'monitor.csv'), '-Intervalo', '5', '-Processo', $Processo -WindowStyle Hidden -PassThru
$det = Start-Process powershell -ArgumentList '-NoProfile', '-File', (Join-Path $PSScriptRoot 'branco.ps1'), '-Pasta', $pasta, '-Processo', $Processo -WindowStyle Hidden -PassThru
Anotar "monitor pid $($mon.Id); detector pid $($det.Id)"
$baixo = 0
while (-not $p.HasExited) {
    Start-Sleep 2
    $livre = (Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1MB
    if ($livre -lt $RamLivreMinGB) { $baixo++ } else { $baixo = 0 }
    if ($baixo -ge 3) {
        Anotar ("GUARDA: RAM livre {0:N2} GB < {1} GB por 3 leituras: encerrando o pid {2}" -f $livre, $RamLivreMinGB, $p.Id)
        Stop-Process -Id $p.Id -Force; break
    }
}
$p.WaitForExit()
Anotar ("saiu: 0x{0:X8} ({0})" -f $p.ExitCode)
Start-Sleep 3
foreach ($f in 'play.log', 'telemetry.jsonl', 'vkd3d.log') { $o = Join-Path $LogsLancador $f; if (Test-Path $o) { Copy-Item $o $pasta } }
Get-ChildItem $LogsLancador -Filter '*.log' -ErrorAction SilentlyContinue | Where-Object { $_.Name -like 'larp_*' -or $_.Name -like '*d3d*' } | Copy-Item -Destination $pasta -ErrorAction SilentlyContinue
if ($ArquivoIni -and (Test-Path $ArquivoIni)) { Copy-Item $ArquivoIni (Join-Path $pasta 'settings_fim.ini') }
Anotar "logs copiados para $pasta"
