# The same on Windows: windows.ps1 WORK, with the releases of make.sh in WORK and its
# server running. Installs 333 Standard for this user, so for a computer nobody uses.
param([Parameter(Mandatory)][string]$Work)
$ErrorActionPreference = 'Stop'
$old, $new, $bad = '0.333.98', '0.333.99', '0.333.100'
$site = Join-Path $Work 'server\releases'
# The folder the installer looks after: it stops the node of this one and starts it again.
$h = Join-Path $env:USERPROFILE '.333-nano'
function Say($t) { Write-Output "-- $t" }
function Latest($v) { Remove-Item -Recurse -Force "$site\latest" -ErrorAction SilentlyContinue; New-Item -ItemType Directory "$site\latest" | Out-Null; Copy-Item -Recurse "$site\download\v$v" "$site\latest\download" }
function Run($file, [string[]]$words) {
  $p = [Diagnostics.ProcessStartInfo]::new($file); $words | ForEach-Object { $p.ArgumentList.Add($_) }
  $p.RedirectStandardInput = $p.RedirectStandardOutput = $p.RedirectStandardError = $true
  $r = [Diagnostics.Process]::Start($p); $r.StandardInput.Close()
  $e = $r.StandardError.ReadToEndAsync(); $out = $r.StandardOutput.ReadToEnd(); $r.WaitForExit()
  [pscustomobject]@{ Code = $r.ExitCode; Said = $out + $e.Result }
}
function Version { (Run "$app\333-nano.exe" @('version')).Said.Trim() -replace '333-nano ', '' }
function Is($v) { $n = Version; if ($n -ne $v) { throw "333-nano is $n, not $v" } }
function Until($v) { foreach ($i in 1..180) { try { if ((Version) -eq $v) { return } } catch {}; Start-Sleep 1 }; throw "$v did not come: $(Version)" }
# What leaves a node running, run as the app runs it: what it says goes to files, for the node goes on
# holding what it was given, and a pipe would never end.
function Leaves($file, [string[]]$words) {
  $p = Start-Process -PassThru -NoNewWindow -FilePath $file -ArgumentList $words -RedirectStandardOutput "$h.out" -RedirectStandardError "$h.err"
  $null = $p.Handle
  if (-not $p.WaitForExit(300000)) { throw "$words did not end" }
  if ($p.ExitCode) { throw "$words : $(Get-Content -Raw "$h.out") $(Get-Content -Raw "$h.err")" }
}
function Start-Node { Leaves "$app\333-nano.exe" @('--home', $h, 'start') }
function Runs($when) {
  foreach ($i in 1..60) { $r = Run "$app\333-nano.exe" @('--home', $h, 'status'); if (-not $r.Code) { Say "the node runs $when"; return }; Start-Sleep 1 }
  throw "the node does not run $when : $($r.Said) $(Get-Content -Raw "$h\log" -ErrorAction SilentlyContinue)"
}
function Refused($want, [string[]]$words) {
  $now = Version; $r = Run "$app\333-install.exe" $words
  if (-not $r.Code -or $r.Said -notmatch "trouble $want") { throw "$words : $($r.Said)" }
  Is $now; Say "refused: $want"
}
function Name { Get-ChildItem -Recurse -File "$h\identities*", "$h\backup*" | Sort-Object FullName | ForEach-Object { (Get-FileHash $_.FullName).Hash } }

Latest $old
$setup = Get-ChildItem "$site\download\v$old\*setup.exe" | Select-Object -First 1
Start-Process -Wait -FilePath $setup.FullName -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'
$app = (Get-ChildItem -Recurse -Filter 333-nano.exe "$env:LOCALAPPDATA\Programs" | Select-Object -First 1).DirectoryName
Is $old; Say "installed $old"
New-Item -ItemType Directory $h | Out-Null
$r = Run "$app\333-nano.exe" @('--home', $h, 'enter', '--direct'); if ($r.Code) { throw $r.Said }
Add-Content "$h\settings" "mod.update.mirror http://127.0.0.1:8333/releases/latest/download`n" -NoNewline
$module = (Get-ChildItem "$app\modules\333-mod-update-*").FullName
$r = Run "$app\333-nano.exe" @('--home', $h, 'module', 'add', $module); if ($r.Code) { throw $r.Said }
Add-Content "$h\modules\sources" "official off`n" -NoNewline
$before = Name; if (-not $before) { throw 'no name was made' }
# This computer's node tells nobody of itself: it is here for minutes.
Add-Content "$h\settings" "default-sources 0`nmainline-dht 0`nnearby 0`n" -NoNewline
Start-Node; Runs 'after its first start'
$r = Run "$app\333-nano.exe" @('--home', $h, 'stop'); if ($r.Code) { throw $r.Said }
Start-Node; Runs 'started again, with a log from before'
Latest $new
foreach ($w in 'look', 'get') { $r = Run "$app\333-nano.exe" @('--home', $h, 'update', '--lines', $w); if ($r.Code) { throw $r.Said } }
$d, $o = "$h\modules\update\app\$new", "$h\modules\update\app\$old"
$evil = "$h-evil"; Copy-Item -Recurse $d $evil
$f = (Get-ChildItem "$evil\*setup.exe").FullName; $b = [IO.File]::ReadAllBytes($f); $b[5000] = $b[5000] -bxor 1; [IO.File]::WriteAllBytes($f, $b)
Refused 'changed' @('put', $evil, '--home', $h, '--unseen')
Refused 'older' @('put', $o, '--home', $h, '--unseen')
Say 'by itself, with no window open: the app starts the installer and ends'
Leaves "$app\333-standard.exe" @('--home', $h, '--update-now')
Until $new; Say "$old to $new"
Runs "of $new"
$link = Get-ChildItem -Recurse "$env:APPDATA\Microsoft\Windows\Start Menu\Programs" -Filter '333 Standard.lnk' | Select-Object -First 1
if (-not $link) { throw 'the start menu lost its entry' }
if (@(Get-ChildItem "$app\modules\333-mod-update-*").Count -ne 1) { throw 'the module of the version before stayed' }
Leaves "$h\modules\update\app\333-install.exe" @('back', $o, '--home', $h, '--unseen')
Is $old; Say 'and back'
Runs "of $old again"
$r = Run "$app\333-nano.exe" @('--home', $h, 'stop'); if ($r.Code) { throw $r.Said }
if (Compare-Object $before (Name)) { throw 'the name changed' }
Write-Output 'PASSED: windows'
