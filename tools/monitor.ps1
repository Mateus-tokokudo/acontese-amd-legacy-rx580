# Amostra a partida a cada N s até o processo sair: RAM, VRAM dedicada do processo, título da janela, espaço livre no disco.
param([Parameter(Mandatory)][string]$Saida, [int]$Intervalo = 15, [string]$Processo = 'larp', [string]$Unidade = $env:SystemDrive.TrimEnd(':'))
[Threading.Thread]::CurrentThread.CurrentCulture = [Globalization.CultureInfo]::InvariantCulture
"quando,pid,priv_gb,ws_gb,vram_proc_gb,vram_total_gb,ram_livre_gb,commit_gb,disco_livre_gb,titulo" | Out-File $Saida -Encoding utf8
$espera = 0
while (-not ($p = Get-Process $Processo -ErrorAction SilentlyContinue | Select-Object -First 1)) { Start-Sleep 2; $espera += 2; if ($espera -gt 120) { return } }
while ($p = Get-Process -Id $p.Id -ErrorAction SilentlyContinue) {
    $vp = $null; $vt = $null
    try {
        $s = (Get-Counter "\GPU Process Memory(pid_$($p.Id)*)\Dedicated Usage" -ErrorAction Stop).CounterSamples
        $vp = [math]::Round((($s | Measure-Object CookedValue -Sum).Sum) / 1GB, 3)
    } catch {}
    try {
        $s = (Get-Counter '\GPU Adapter Memory(*)\Dedicated Usage' -ErrorAction Stop).CounterSamples
        $vt = [math]::Round((($s | Measure-Object CookedValue -Maximum).Maximum) / 1GB, 3)
    } catch {}
    $os = Get-CimInstance Win32_OperatingSystem
    $rl = [math]::Round($os.FreePhysicalMemory / 1MB, 2); $cm = [math]::Round(($os.TotalVirtualMemorySize - $os.FreeVirtualMemory) / 1MB, 2)
    $t = ($p.MainWindowTitle -replace '"', "'")
    '{0},{1},{2},{3},{4},{5},{6},{7},{8},"{9}"' -f (Get-Date).ToString('o'), $p.Id, [math]::Round($p.PrivateMemorySize64 / 1GB, 2), [math]::Round($p.WorkingSet64 / 1GB, 2), $vp, $vt, $rl, $cm, [math]::Round((Get-PSDrive $Unidade).Free / 1GB, 2), $t | Out-File $Saida -Append -Encoding utf8
    Start-Sleep $Intervalo
}
