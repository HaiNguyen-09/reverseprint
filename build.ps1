$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $Root

Write-Host "1. Generating installer icon..." -ForegroundColor Cyan
python "$Root\scripts\gen_icon.py" "$Root\assets\reverse-print.ico"
if ($LASTEXITCODE -ne 0) { throw "Icon generation failed." }

Write-Host "2. Building release binary (x86_64-pc-windows-gnu)..." -ForegroundColor Cyan
cargo +stable-x86_64-pc-windows-gnu build --release
if ($LASTEXITCODE -ne 0) { throw "Cargo build failed." }

$ExePath = Join-Path $Root "target\release\reverse-print.exe"
if (-not (Test-Path $ExePath)) { throw "Built binary missing: $ExePath" }
$sizeKB = [math]::Round((Get-Item $ExePath).Length / 1KB, 1)
Write-Host "   Built $ExePath ($sizeKB KB)" -ForegroundColor Green

Write-Host "3. Locating Inno Setup compiler (ISCC.exe)..." -ForegroundColor Cyan
$Iscc = $null
$cmd = Get-Command "ISCC.exe" -ErrorAction SilentlyContinue
if ($cmd) { $Iscc = $cmd.Source }
if (-not $Iscc) {
    foreach ($candidate in @(
        "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
        "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
        "C:\Program Files\Inno Setup 6\ISCC.exe"
    )) {
        if (Test-Path $candidate) {
            $Iscc = $candidate
            break
        }
    }
}
if (-not $Iscc) { throw "Inno Setup 6 (ISCC.exe) not found." }

Write-Host "4. Compiling Windows installer..." -ForegroundColor Cyan
& $Iscc "$Root\installer\reverse-print.iss"
if ($LASTEXITCODE -ne 0) { throw "ISCC failed." }

$SetupExe = Join-Path $Root "dist\ReversePrintSetup.exe"
Write-Host "Done! Installer ready at: $SetupExe" -ForegroundColor Green
