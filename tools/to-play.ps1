# Puts the finished build from dist into Games\RCL, for playing it. Keeps user.cfg, maps and screenshots.
$play = Join-Path $env:USERPROFILE 'Games\RCL'
$new = Join-Path $PSScriptRoot '..\dist\rcl-rust'
$exe = Join-Path $play 'rcl.exe'
if (Get-Process rcl* -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$play\*" }) { 'The game is open: nothing changed.'; exit 1 }
New-Item -ItemType Directory -Force $play | Out-Null
if (Test-Path $exe) {
    if ((Get-FileHash $exe).Hash -eq (Get-FileHash "$new\rcl.exe").Hash) { 'Already the newest build.'; exit 0 }
    Copy-Item $exe (Join-Path $play 'rcl-previous.exe') -Force
}
Copy-Item "$new\rcl.exe", "$new\README.md", "$new\PLUGINS.md", "$new\COPYING" $play -Force
if ((Get-FileHash $exe).Hash -ne (Get-FileHash "$new\rcl.exe").Hash) { 'The copy is not the same as the build.'; exit 1 }
'Updated ' + $exe
