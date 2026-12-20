# PowerShell 7. Uses existing tools and cached dependencies only.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Loader,
    [switch]$TestUI
)
$ErrorActionPreference = 'Stop'
$loaderPath = (Resolve-Path -LiteralPath $Loader).Path
if ([IO.Path]::GetFileName($loaderPath) -ne 'WebView2Loader.dll') {
    throw 'Expected a trusted x64 WebView2Loader.dll'
}
function Invoke-CargoChecked {
    & cargo @args
    if ($LASTEXITCODE) { throw "Cargo failed ($LASTEXITCODE)" }
}
$oldPath = $env:PATH
Push-Location -LiteralPath $PSScriptRoot
try {
    $env:PATH = "$(Split-Path -LiteralPath $loaderPath);$oldPath"
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    Invoke-CargoChecked test --offline --locked
    Invoke-CargoChecked build --offline --release --locked
    $root = Join-Path $PSScriptRoot 'dist'
    $out = Join-Path $root 'Concord-v1.0'
    New-Item -ItemType Directory -Path $out -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $target 'release\Concord.exe'),$loaderPath -Destination $out
    Write-Output $out
    if ($TestUI) {
        Invoke-CargoChecked build --locked --offline --features ui-test
        $qa = Join-Path $root ('qa-' + [Guid]::NewGuid().ToString('N'))
        New-Item -ItemType Directory -Path $qa | Out-Null
        Copy-Item -LiteralPath (Join-Path $target 'debug\Concord.exe'),$loaderPath -Destination $qa
        New-Item -ItemType File -Path (Join-Path $qa '.isolated-ui-test') | Out-Null
        foreach ($mode in 'main','reader') {
            $params = @{
                FilePath = Join-Path $qa 'Concord.exe'
                WorkingDirectory = $qa
                PassThru = $true
                WindowStyle = 'Hidden'
            }
            if ($mode -eq 'reader') { $params.ArgumentList = '--reader' }
            $p = Start-Process @params
            if (!$p.WaitForExit(45000)) { throw "UI timed out ($mode)" }
            $log = Join-Path $qa 'ui.log'
            $result = Get-Content -Raw -LiteralPath $log
            if ($p.ExitCode -or $result -notmatch '^OK ') { throw "UI failed ($mode) $result" }
            Copy-Item -LiteralPath $log -Destination (Join-Path $qa "$mode.log")
            Write-Output "$mode $result"
        }
        Write-Output $qa
    }
}
finally {
    Pop-Location
    $env:PATH = $oldPath
}
