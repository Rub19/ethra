param([string]$Fake = "C:\Claude\riftwatch\reprise\donnees-test\kairo_fake_wrap.json", [string]$Routes = "go:accueil;go:tierlist;go:champions;go:profil;go:collection;go:matchups;go:tierlist;game:valo;go:v-agents;game:tft;go:t-decks", [switch]$SkipBuild)
Set-Location $PSScriptRoot
if (Get-Process "League of Legends", "VALORANT-Win64-Shipping" -ErrorAction SilentlyContinue) { "Un jeu est ouvert : rien n'est fait."; exit 2 }
$env:RUST_MIN_STACK = "134217728"
if (-not $SkipBuild) {
    $env:CARGO_PROFILE_RELEASE_LTO = "off"
    $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = "32"
    $log = cmd /c "start `"`" /low /b /wait cargo build -j 10 --release --features e2e --target-dir target\bench 2>&1"
    $bad = $log | Select-String "^\s*error" -Context 0, 6
    if ($bad) { $bad | Select-Object -First 3; exit 1 }
}
$d = "$env:TEMP\kairo_bench"
New-Item -ItemType Directory -Force "$d\data" | Out-Null
Remove-Item "$d\data\store.json" -ErrorAction SilentlyContinue
$env:KAIRO_DATA_DIR = "$d\data"
$env:KAIRO_READONLY = "1"
$env:KAIRO_OFFSCREEN = "1"
$env:KAIRO_FAKE = $Fake
$env:KAIRO_BENCH = $Routes
$p = Start-Process "target\bench\release\ethra.exe" -PassThru -RedirectStandardOutput "$d\out.txt" -RedirectStandardError "$d\err.txt"
$null = $p.Handle
if (-not $p.WaitForExit(90000)) { Stop-Process -Id $p.Id; "trop long" }
Get-Content "$d\out.txt"
Get-Content "$d\err.txt" -Tail 3
"processeur : {0:N1} s, memoire max : {1:N0} Mo" -f $p.TotalProcessorTime.TotalSeconds, ($p.PeakWorkingSet64 / 1MB)
