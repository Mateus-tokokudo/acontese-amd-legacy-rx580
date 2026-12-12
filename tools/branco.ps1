# Detector de tela branca: enquanto o processo roda, a cada $Intervalo s, se a janela do jogo estiver em
# primeiro plano, captura só a área dela, mede o brilho médio e a fração de pixels quase brancos, grava no CSV
# e salva um PNG (reduzido) quando a fração branca passa de $Limiar. Fora do primeiro plano não captura nada.
param([Parameter(Mandatory)][string]$Pasta, [string]$Processo = 'larp', [double]$Intervalo = 1, [double]$Limiar = 0.6)
[Threading.Thread]::CurrentThread.CurrentCulture = [Globalization.CultureInfo]::InvariantCulture
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class W { [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out R r);
 [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref P p);
 public struct R { public int L, T, Rt, B; } public struct P { public int X, Y; } }
'@
$csv = Join-Path $Pasta 'branco.csv'
'quando,primeiro_plano,brilho,frac_branca,png' | Out-File $csv -Encoding utf8
$espera = 0
while (-not ($p = Get-Process $Processo -ErrorAction SilentlyContinue | Select-Object -First 1)) { Start-Sleep 2; $espera += 2; if ($espera -gt 180) { return } }
$ultimoPng = [datetime]::MinValue
while ($p = Get-Process -Id $p.Id -ErrorAction SilentlyContinue) {
    Start-Sleep -Milliseconds ([int]($Intervalo * 1000))
    $h = $p.MainWindowHandle
    if ($h -eq [IntPtr]::Zero -or [W]::GetForegroundWindow() -ne $h) { continue }
    $r = New-Object W+R; [void][W]::GetClientRect($h, [ref]$r); $o = New-Object W+P; [void][W]::ClientToScreen($h, [ref]$o)
    $w = $r.Rt - $r.L; $hh = $r.B - $r.T; if ($w -lt 64 -or $hh -lt 64) { continue }
    $bmp = New-Object Drawing.Bitmap $w, $hh; $g = [Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($o.X, $o.Y, 0, 0, (New-Object Drawing.Size $w, $hh)); $g.Dispose()
    $sm = New-Object Drawing.Bitmap $bmp, 96, 54
    $soma = 0.0; $brancos = 0
    for ($y = 0; $y -lt 54; $y++) { for ($x = 0; $x -lt 96; $x++) { $c = $sm.GetPixel($x, $y); $lum = 0.2126 * $c.R + 0.7152 * $c.G + 0.0722 * $c.B; $soma += $lum; if ($lum -gt 225) { $brancos++ } } }
    $brilho = [math]::Round($soma / (96 * 54), 1); $frac = [math]::Round($brancos / (96 * 54), 3); $png = ''
    if ($frac -ge $Limiar -and ((Get-Date) - $ultimoPng).TotalSeconds -ge 5) {
        $png = 'branco_' + (Get-Date -Format 'HHmmss') + '.png'
        (New-Object Drawing.Bitmap $bmp, ([int]($w / 2)), ([int]($hh / 2))).Save((Join-Path $Pasta $png), [Drawing.Imaging.ImageFormat]::Png); $ultimoPng = Get-Date
    }
    $sm.Dispose(); $bmp.Dispose()
    '{0},1,{1},{2},{3}' -f (Get-Date).ToString('o'), $brilho, $frac, $png | Out-File $csv -Append -Encoding utf8
}
