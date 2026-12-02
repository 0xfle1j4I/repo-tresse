# Tournage scripté (session de l'utilisateur, après preparation.ps1) : installation de Tresse,
# extension Chrome, vidéo YouTube. Sorties : C:\tresse-tournage\prise\tournage.mkv et marques.txt
# (secondes depuis le début de l'enregistrement, pour montage.sh). Positions relevées à 1920x1080.
$ErrorActionPreference = 'Stop'
$base = 'C:\tresse-tournage'
$prise = "$base\prise"
$marques = "$prise\marques.txt"
New-Item -ItemType Directory -Force $prise | Out-Null
Remove-Item "$prise\tournage.mkv", $marques -ErrorAction SilentlyContinue

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class T {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [StructLayout(LayoutKind.Sequential)] public struct P { public int X, Y; }
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(P p);
  [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Ri, B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  public delegate bool EnumProc(IntPtr h, IntPtr p);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr p);
  public static IntPtr Trouver(string motif) {
    IntPtr trouvee = IntPtr.Zero;
    var re = new System.Text.RegularExpressions.Regex(motif);
    EnumWindows((h, p) => { if (!IsWindowVisible(h)) return true;
      var s = new StringBuilder(512); GetWindowText(h, s, 512);
      if (re.IsMatch(s.ToString())) { trouvee = h; return false; } return true; }, IntPtr.Zero);
    return trouvee;
  }
}
"@
[T]::SetProcessDPIAware() | Out-Null

$horloge = $null
function Marque([string]$nom) {
  $s = if ($horloge) { $horloge.Elapsed.TotalSeconds } else { 0 }
  Add-Content $marques ("{0} {1:0.00}" -f $nom, $s) -Encoding ASCII
  Write-Output ("[*] {0} {1:0.0} s" -f $nom, $s)
}
# Déplacement adouci (cubique) : lent, pour rester fluide à 16 images/s de capture.
function Aller([int]$x, [int]$y, [int]$ms = 750) {
  $depart = [System.Windows.Forms.Cursor]::Position
  $n = [math]::Max(8, [int]($ms / 16))
  for ($i = 1; $i -le $n; $i++) {
    $t = $i / $n
    $e = if ($t -lt 0.5) { 4 * $t * $t * $t } else { 1 - [math]::Pow(-2 * $t + 2, 3) / 2 }
    [T]::SetCursorPos([int]($depart.X + ($x - $depart.X) * $e), [int]($depart.Y + ($y - $depart.Y) * $e)) | Out-Null
    Start-Sleep -Milliseconds 16
  }
}
function Cliquer([int]$x, [int]$y, [switch]$Double) {
  Aller $x $y; Start-Sleep -Milliseconds 350
  $n = if ($Double) { 2 } else { 1 }
  for ($i = 0; $i -lt $n; $i++) {
    [T]::mouse_event(0x2, 0, 0, 0, [IntPtr]::Zero); [T]::mouse_event(0x4, 0, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 90
  }
}
function Touche([string]$k) { [System.Windows.Forms.SendKeys]::SendWait($k) }
# Frappe à vitesse humaine ; caractères spéciaux de SendKeys échappés.
function Taper([string]$texte, [int]$ms = 55) {
  foreach ($c in $texte.ToCharArray()) {
    $k = if ('+^%~(){}[]'.Contains($c)) { "{$c}" } else { "$c" }
    [System.Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -Milliseconds $ms
  }
}
function Rect([IntPtr]$h) { $r = New-Object T+R; [T]::GetWindowRect($h, [ref]$r) | Out-Null; $r }
function Attendre([string]$motif, [int]$secondes = 30) {
  $fin = (Get-Date).AddSeconds($secondes)
  do { $h = [T]::Trouver($motif); if ($h -ne [IntPtr]::Zero) { return $h }; Start-Sleep -Milliseconds 200 } while ((Get-Date) -lt $fin)
  throw "[x] fenêtre absente : $motif"
}
# Fenêtre visible au premier plan (celle qu'on voit en son centre), pas forcément active : Windows
# refuse le focus clavier à une application en arrière-plan, sans que la fenêtre soit cachée.
function Devant([IntPtr]$h, [string]$nom) {
  Start-Sleep 2
  $r = Rect $h; $p = New-Object T+P; $p.X = [int](($r.L + $r.Ri) / 2); $p.Y = [int](($r.T + $r.B) / 2)
  if ([T]::GetAncestor([T]::WindowFromPoint($p), 2) -ne $h) { Write-Output "[!] $nom cachée : ramenée devant"; [T]::SetForegroundWindow($h) | Out-Null }
}
# Pixels sombres d'une zone (texte affiché) : attendre un état visuel plutôt qu'un délai fixe.
function Sombres([int]$x, [int]$y, [int]$w, [int]$h) {
  $bmp = New-Object System.Drawing.Bitmap $w, $h
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($x, $y, 0, 0, $bmp.Size)
  $n = 0
  for ($i = 0; $i -lt $w; $i += 2) { for ($j = 0; $j -lt $h; $j += 2) { if ($bmp.GetPixel($i, $j).GetBrightness() -lt 0.43) { $n++ } } }
  $g.Dispose(); $bmp.Dispose(); $n
}
function Pixel([int]$x, [int]$y) {
  $bmp = New-Object System.Drawing.Bitmap 1, 1
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($x, $y, 0, 0, $bmp.Size)
  $c = $bmp.GetPixel(0, 0); $g.Dispose(); $bmp.Dispose(); $c
}

# Décor : Téléchargements, fenêtre placée.
Start-Process explorer "$env:USERPROFILE\Downloads"
$dl = Attendre '^Téléchargements$'
[T]::MoveWindow($dl, 408, 210, 1122, 633, $true) | Out-Null
[T]::SetForegroundWindow($dl) | Out-Null
[T]::SetCursorPos(1300, 900) | Out-Null
Start-Sleep 2

# Enregistrement (q sur l'entrée standard pour finir proprement).
$info = New-Object System.Diagnostics.ProcessStartInfo "$base\ffmpeg\ffmpeg.exe"
$info.Arguments = "-hide_banner -loglevel error -f gdigrab -framerate 30 -draw_mouse 1 -i desktop -c:v libx264 -preset ultrafast -crf 16 -pix_fmt yuv420p -y `"$prise\tournage.mkv`""
$info.UseShellExecute = $false; $info.RedirectStandardInput = $true; $info.CreateNoWindow = $true
$ffmpeg = [System.Diagnostics.Process]::Start($info)
$ffmpeg.PriorityClass = 'High'
$horloge = [System.Diagnostics.Stopwatch]::StartNew()
try {
  Start-Sleep 2.5
  Marque 'installateur'
  Cliquer 675 368 -Double
  # SmartScreen : boîte bleue au centre de l'écran.
  $fin = (Get-Date).AddSeconds(20)
  do { Start-Sleep -Milliseconds 300; $c = Pixel 900 600 } while (-not ($c.B -gt 90 -and $c.R -lt 40) -and (Get-Date) -lt $fin)
  Start-Sleep 2
  Marque 'smartscreen'
  Cliquer 815 403; Start-Sleep 1.8
  Cliquer 957 711

  $assistant = Attendre '^Installation de Tresse$'
  $r = Rect $assistant
  Marque 'assistant'
  Start-Sleep 2.5; Cliquer ($r.L + 362) ($r.T + 365)
  Start-Sleep 3; Cliquer ($r.L + 362) ($r.T + 365)
  Start-Sleep 4; Cliquer ($r.L + 362) ($r.T + 365)
  Start-Sleep 3; Marque 'fin-assistant'; Cliquer ($r.L + 364) ($r.T + 365)

  $principale = Attendre '^Tresse$' 40
  Devant $principale 'Tresse'
  $r = Rect $principale
  Marque 'tresse'
  Start-Sleep 2.5
  Cliquer ($r.L + 1074) ($r.T + 55)
  $reglages = Attendre '^Réglages - Tresse'
  $r = Rect $reglages
  Start-Sleep 1.5
  Marque 'reglages'
  Cliquer ($r.L + 346) ($r.T + 130); Start-Sleep 3
  Cliquer ($r.L + 660) ($r.T + 386)
  Marque 'ajouter'

  $dossier = Attendre '^extension$' 20
  $chrome = Attendre 'Google Chrome' 30
  Start-Sleep 3.5
  Marque 'chrome'
  [T]::ShowWindow($chrome, 3) | Out-Null; [T]::SetForegroundWindow($chrome) | Out-Null; Start-Sleep 1.5
  Touche '^l'; Start-Sleep 0.4; Touche '^v'; Start-Sleep 0.8; Touche '{ENTER}'; Start-Sleep 2.5
  Cliquer 1895 115; Start-Sleep 1.5
  Marque 'charger'
  Cliquer 149 171
  $choix = Attendre 'pertoire de l.extension' 15
  $r = Rect $choix
  Start-Sleep 1
  Cliquer ($r.L + 472) ($r.T + 537); Touche '^a'
  Taper "$env:LOCALAPPDATA\Tresse\extension\chromium" 35
  Start-Sleep 0.8
  Cliquer ($r.L + 586) ($r.T + 566)
  Start-Sleep 3
  Marque 'relie'
  Cliquer 1770 63; Start-Sleep 3.5
  Cliquer 900 800; Start-Sleep 1

  Marque 'youtube'
  Touche '^l'; Start-Sleep 0.4; Taper 'youtube.com/watch?v=aqz-KE-bpKQ'; Start-Sleep 0.5; Touche '{ENTER}'
  Start-Sleep 8
  Cliquer 900 800; Start-Sleep 0.4; Touche 't'; Start-Sleep 2.5
  Aller 900 500; Aller 940 530 300; Start-Sleep 2
  Marque 'bouton'
  Cliquer 1502 168

  $video = Attendre '^Télécharger une vidéo$' 30
  Devant $video 'fenêtre vidéo'
  $r = Rect $video
  Marque 'analyse'
  $fin = (Get-Date).AddSeconds(180)
  while ((Sombres ($r.L + 270) ($r.T + 318) 180 24) -lt 20 -and (Get-Date) -lt $fin) { Start-Sleep 0.5 }
  Marque 'qualites'
  Start-Sleep 2
  Cliquer ($r.L + 340) ($r.T + 342); Start-Sleep 1.5
  Cliquer ($r.L + 602) ($r.T + 603)
  Marque 'suivi'

  $termine = Attendre '^Téléchargement terminé$' 300
  Devant $termine 'fenêtre Terminé'
  $r = Rect $termine
  Marque 'termine'
  Start-Sleep 3
  Cliquer ($r.L + 328) ($r.T + 303)
  $videos = Attendre '^Vidéos$' 20
  [T]::SetForegroundWindow($videos) | Out-Null
  Start-Sleep 1; Touche '^+2'; Start-Sleep 4
  Marque 'fin'
} finally {
  $ffmpeg.StandardInput.Write('q'); $ffmpeg.StandardInput.Close()
  if (-not $ffmpeg.WaitForExit(20000)) { $ffmpeg.Kill() }
  Write-Output "[+] prise : $prise\tournage.mkv"
}
