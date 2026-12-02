# Build, test and package a portable Windows x64 release. No overwrites.
param([ValidateNotNullOrEmpty()][string]$OutputDirectory = 'dist')
$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$resolvedOutputDir = if ($PSBoundParameters.ContainsKey('OutputDirectory')) {
    if ([IO.Path]::IsPathRooted($OutputDirectory)) {
        [IO.Path]::GetFullPath($OutputDirectory)
    } else {
        [IO.Path]::GetFullPath((Join-Path (Get-Location).ProviderPath $OutputDirectory))
    }
} else {
    [IO.Path]::GetFullPath((Join-Path $repoRoot $OutputDirectory))
}
Set-Location -LiteralPath $repoRoot
if (-not [Environment]::Is64BitOperatingSystem -or $env:OS -ne 'Windows_NT') { throw 'Windows x64 required' }
function Run-Cargo { & cargo @args; if ($LASTEXITCODE -ne 0) { throw "cargo failed: $args" } }
$target = 'x86_64-pc-windows-msvc'
$release = Join-Path $resolvedOutputDir 'Screen-Studio-0.7.1-win-x64'
$zip = "$release.zip"
if ((Test-Path -LiteralPath $release) -or (Test-Path -LiteralPath $zip)) { throw 'Release already exists; choose another output folder.' }
if (-not (Test-Path -LiteralPath Cargo.lock)) {
    Write-Warning "Resolving dependencies for the first time; commit Cargo.lock before reproducible releases."
    Run-Cargo generate-lockfile
}
Run-Cargo check --workspace --all-targets --target $target --locked
Run-Cargo test --workspace --target $target --locked
Run-Cargo build --release -p screen-studio --target $target --locked
$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$exe = Join-Path (Join-Path $targetDir "$target/release") 'screen-studio.exe'
if (-not (Test-Path -LiteralPath $exe)) { throw "Built binary not found: $exe" }
& $exe --diagnostics
if ($LASTEXITCODE -ne 0) { throw 'Diagnostic smoke test failed' }
New-Item -ItemType Directory -Path $release | Out-Null
Copy-Item -LiteralPath $exe -Destination $release
Copy-Item -LiteralPath 'README.md' -Destination $release
Copy-Item -LiteralPath 'docs/phase7.md' -Destination $release
Copy-Item -LiteralPath 'Cargo.lock' -Destination $release
$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $release 'screen-studio.exe')).Hash.ToLowerInvariant()
Set-Content -Encoding ascii -LiteralPath (Join-Path $release 'SHA256SUMS.txt') -Value "$hash  screen-studio.exe"
Compress-Archive -LiteralPath $release -DestinationPath $zip
Get-FileHash -Algorithm SHA256 -LiteralPath $zip
Write-Host 'Portable package built. Native recording acceptance tests are still required.'
