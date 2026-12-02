# Verify the project using a single dependency resolution. Record full build output in build-errors.txt.
$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
Set-Location -LiteralPath $repoRoot
$target = 'x86_64-pc-windows-msvc'
$log = Join-Path $repoRoot 'build-errors.txt'
Set-Content -LiteralPath $log -Encoding utf8 -Value ("Screen Studio verification log - {0}" -f (Get-Date -Format 'o'))

function Write-Log {
    param([string]$Message)
    Write-Output $Message
    Add-Content -LiteralPath $log -Encoding utf8 -Value $Message
}

function Invoke-Logged {
    param(
        [Parameter(Mandatory = $true)][string]$Command,
        [Parameter(Mandatory = $true)][string[]]$Arguments
    )
    Write-Log ("> {0} {1}" -f $Command, ($Arguments -join ' '))
    $prev = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        & $Command @Arguments 2>&1 | ForEach-Object {
            $line = if ($_ -is [System.Management.Automation.ErrorRecord]) { $_.ToString() } else { "$_" }
            Write-Output $line
            Add-Content -LiteralPath $log -Encoding utf8 -Value $line
        }
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $prev
    }
    if ($code -ne 0) {
        throw ("{0} failed (exit {1}): {2}" -f $Command, $code, ($Arguments -join ' '))
    }
}

function Test-MsvcLinker {
    if (Get-Command link.exe -ErrorAction SilentlyContinue) { return $true }
    if ($env:VCToolsInstallDir) {
        $cand = Join-Path $env:VCToolsInstallDir 'bin\Hostx64\x64\link.exe'
        if (Test-Path -LiteralPath $cand) { return $true }
    }
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path -LiteralPath $vswhere) {
        $installs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null
        foreach ($inst in $installs) {
            if ($inst -and (Get-ChildItem -Path (Join-Path $inst 'VC\Tools\MSVC\*\bin\Host*\x64\link.exe') -ErrorAction SilentlyContinue)) {
                return $true
            }
        }
    }
    return $false
}

function Test-WindowsSdk {
    if ($env:LIB) {
        foreach ($dir in ($env:LIB -split ';')) {
            if ($dir -and (Test-Path -LiteralPath (Join-Path $dir 'kernel32.lib'))) { return $true }
        }
    }
    $kitsRoot = Get-ItemProperty -Path 'HKLM:\SOFTWARE\Microsoft\Windows Kits\Installed Roots' -ErrorAction SilentlyContinue
    foreach ($prop in @('KitsRoot10', 'KitsRoot81')) {
        $root = $kitsRoot.$prop
        if ($root -and (Get-ChildItem -Path (Join-Path $root 'Lib\*\um\x64\kernel32.lib') -ErrorAction SilentlyContinue)) {
            return $true
        }
    }
    $defaultSdk = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\Lib'
    if (Test-Path -LiteralPath $defaultSdk) {
        if (Get-ChildItem -Path (Join-Path $defaultSdk '*\um\x64\kernel32.lib') -ErrorAction SilentlyContinue) { return $true }
    }
    return $false
}

try {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue) -or -not (Get-Command rustc -ErrorAction SilentlyContinue)) {
        throw 'Install Rust stable MSVC and Visual Studio C++ Build Tools first.'
    }
    Invoke-Logged -Command 'rustc' -Arguments @('--version')
    Invoke-Logged -Command 'cargo' -Arguments @('--version')

    if (Get-Command rustup -ErrorAction SilentlyContinue) {
        $prev = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        try {
            $installedTargets = @(& rustup target list --installed 2>$null)
            $rustupCode = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = $prev
        }
        if ($rustupCode -ne 0 -or ($installedTargets -notcontains $target)) {
            throw "Rust target $target is missing. Run: rustup target add $target"
        }
    } else {
        $targetLibDir = (& rustc --print target-libdir --target $target 2>$null)
        if ($LASTEXITCODE -ne 0 -or -not $targetLibDir -or -not (Test-Path -LiteralPath $targetLibDir)) {
            throw "Rust target $target is unavailable."
        }
    }

    if (-not (Test-MsvcLinker)) {
        throw 'MSVC linker (link.exe) not found. Install Visual Studio 2017+ or Build Tools for Visual Studio with Desktop development with C++.'
    }
    if (-not (Test-WindowsSdk)) {
        throw 'Windows SDK (x64 kernel32.lib) not found. Install Windows 10/11 SDK via Visual Studio Installer.'
    }

    if (-not (Test-Path -LiteralPath 'Cargo.lock')) {
        Invoke-Logged -Command 'cargo' -Arguments @('generate-lockfile')
    }
    Invoke-Logged -Command 'cargo' -Arguments @('check', '--workspace', '--all-targets', '--target', $target, '--locked')
    Invoke-Logged -Command 'cargo' -Arguments @('test', '--workspace', '--target', $target, '--locked')
    Invoke-Logged -Command 'cargo' -Arguments @('clippy', '--workspace', '--all-targets', '--target', $target, '--locked')
    Invoke-Logged -Command 'cargo' -Arguments @('build', '--release', '-p', 'screen-studio', '--target', $target, '--locked')

    $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    $exe = Join-Path (Join-Path $targetDir "$target\release") 'screen-studio.exe'
    if (-not (Test-Path -LiteralPath $exe)) {
        throw "Built executable not found: $exe"
    }
    Invoke-Logged -Command $exe -Arguments @('--diagnostics')
    Write-Log 'Verification succeeded.'
} catch {
    Write-Log ("ERROR: {0}" -f $_.Exception.Message)
    throw
}
