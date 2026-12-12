# Uso de CPU por thread de um processo em $Segundos, com o nome da thread (GetThreadDescription).
param([Parameter(Mandatory)][int]$ProcessId, [int]$Segundos = 10, [int]$Top = 20, [string]$Saida = '')
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class T {
 [DllImport("kernel32.dll")] public static extern IntPtr OpenThread(uint a, bool i, uint id);
 [DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr h);
 [DllImport("kernel32.dll")] public static extern int GetThreadDescription(IntPtr h, out IntPtr s);
 [DllImport("kernel32.dll")] public static extern IntPtr LocalFree(IntPtr p);
 public static string Nome(uint id) { IntPtr h = OpenThread(0x1000, false, id); if (h == IntPtr.Zero) return "";
  IntPtr s; string n = ""; if (GetThreadDescription(h, out s) >= 0 && s != IntPtr.Zero) { n = Marshal.PtrToStringUni(s); LocalFree(s); } CloseHandle(h); return n; } }
'@
$p = Get-Process -Id $ProcessId
$a = @{}; foreach ($t in $p.Threads) { try { $a[$t.Id] = $t.TotalProcessorTime.TotalMilliseconds } catch {} }
Start-Sleep $Segundos
$p.Refresh(); $l = foreach ($t in $p.Threads) {
    try { $ms = $t.TotalProcessorTime.TotalMilliseconds - ($a[$t.Id] -as [double]) } catch { continue }
    [pscustomobject]@{ id = $t.Id; nucleo_pct = [math]::Round($ms / ($Segundos * 10), 1); nome = [T]::Nome([uint32]$t.Id) }
}
$tot = ($l | Measure-Object nucleo_pct -Sum).Sum
$r = @("total {0:N0}% de um núcleo ({1} threads)" -f $tot, $l.Count) + ($l | Sort-Object nucleo_pct -Descending | Select-Object -First $Top | ForEach-Object { '{0,6:N1}%  {1,6}  {2}' -f $_.nucleo_pct, $_.id, $_.nome })
if ($Saida) { $r | Out-File $Saida -Encoding utf8 -Append }
$r
