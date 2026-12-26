[CmdletBinding()]
param(
    [string]$Version = '1.1.0',
    [switch]$SkipRustBuild,
    [switch]$SkipBridgeBuild,
    [ValidateSet('perUser', 'perMachine')]
    [string[]]$Scopes = @('perUser', 'perMachine')
)

$ErrorActionPreference = 'Stop'

$RepoRoot       = Split-Path -Parent $PSScriptRoot
$SupportedYears = @('2021', '2022', '2023', '2024', '2025', '2026', '2027')
$CleanVersion   = $Version.Trim().TrimStart('v', 'V')

if ($CleanVersion -match '^(\d+\.\d+\.\d+(?:\.\d+)?)') {
    $MsiVersion = $Matches[1]
} else {
    throw "Invalid Version '$Version'. Expected semantic version like '1.0.0'."
}

function Resolve-Tool {
    param(
        [Parameter(Mandatory = $true)][string]$Name,
        [string[]]$Candidates = @()
    )
    foreach ($candidate in $Candidates) {
        if (-not [string]::IsNullOrWhiteSpace($candidate) -and (Test-Path -LiteralPath $candidate)) {
            return (Resolve-Path -LiteralPath $candidate).Path
        }
    }
    $cmd = Get-Command $Name -ErrorAction SilentlyContinue
    if ($cmd) {
        return $cmd.Source
    }
    return $null
}

$dotnetExe = Resolve-Tool -Name 'dotnet' -Candidates @(
    'D:\Projects\AGENT LIBRARY\MCP\.dotnet\dotnet.exe'
)
if ($dotnetExe -eq 'D:\Projects\AGENT LIBRARY\MCP\.dotnet\dotnet.exe') {
    if ([string]::IsNullOrWhiteSpace($env:DOTNET_CLI_HOME)) {
        $env:DOTNET_CLI_HOME = 'D:\Projects\AGENT LIBRARY\MCP\.dotnet-home'
    }
    if ([string]::IsNullOrWhiteSpace($env:NUGET_PACKAGES)) {
        $env:NUGET_PACKAGES = 'D:\Projects\AGENT LIBRARY\MCP\.nuget'
    }
}

$cargoExe = Resolve-Tool -Name 'cargo' -Candidates @(
    (Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe')
)

$localWixDir = Join-Path $RepoRoot '.local\wix-tool'
$wixExe = Resolve-Tool -Name 'wix' -Candidates @(
    (Join-Path $localWixDir 'wix.exe')
)
if (-not $wixExe) {
    if (-not $dotnetExe) {
        throw "WiX CLI not found and dotnet SDK is unavailable to install it."
    }
    Write-Host "Installing WiX Toolset v5.0.2 CLI into $localWixDir..." -ForegroundColor Cyan
    New-Item -ItemType Directory -Path $localWixDir -Force | Out-Null
    & $dotnetExe tool install --tool-path $localWixDir wix --version 5.0.2
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to install WiX v5.0.2 CLI."
    }
    $wixExe = Join-Path $localWixDir 'wix.exe'
}

Write-Host "=== Revit Bridge MCP MSI Builder v$CleanVersion (MSI $MsiVersion) ===" -ForegroundColor Cyan
Write-Host "RepoRoot : $RepoRoot"
Write-Host "dotnet   : $dotnetExe"
Write-Host "cargo    : $cargoExe"
Write-Host "wix      : $wixExe ($(& $wixExe --version))"
Write-Host "Scopes   : $($Scopes -join ', ')"

# 1. Build Rust MCP server (revit-bridge.exe)
$rustExePath = Join-Path $RepoRoot 'target\release\revit-bridge.exe'
if (-not $SkipRustBuild) {
    if (-not $cargoExe) {
        throw "cargo.exe not found. Install Rust toolchain or pass -SkipRustBuild."
    }
    Write-Host "`n[1/5] Building Rust MCP server (release)..." -ForegroundColor Yellow
    Push-Location $RepoRoot
    try {
        & $cargoExe build --release --bin revit-bridge
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release failed with exit code $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }
} else {
    Write-Host "`n[1/5] Skipping Rust build (-SkipRustBuild)." -ForegroundColor DarkGray
}
if (-not (Test-Path -LiteralPath $rustExePath)) {
    throw "Missing Rust binary: $rustExePath"
}

# 2. Prepare clean staging directory
$stageDir = Join-Path $RepoRoot 'dist\msi-stage'
$msiObjDir = Join-Path $RepoRoot 'dist\msi-obj'
$outDir = Join-Path $RepoRoot 'dist\msi'

Write-Host "`n[2/5] Preparing staging directory: $stageDir" -ForegroundColor Yellow
if (Test-Path -LiteralPath $stageDir) {
    Remove-Item -LiteralPath $stageDir -Recurse -Force
}
New-Item -ItemType Directory -Path $stageDir -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $stageDir 'bin') -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $stageDir 'installer') -Force | Out-Null
New-Item -ItemType Directory -Path $outDir -Force | Out-Null

# 3. Build or stage all 7 C# Revit add-in versions (2021..2027)
$csprojPath = Join-Path $RepoRoot 'bridge\RevitWorkspaceBridge.csproj'
if (-not $SkipBridgeBuild) {
    if (-not $dotnetExe) {
        throw "dotnet.exe not found. Install .NET 8 & .NET 10 SDKs or pass -SkipBridgeBuild."
    }
    Write-Host "`n[3/5] Building C# Revit add-ins for Revit 2021-2027..." -ForegroundColor Yellow
    if (Test-Path -LiteralPath $msiObjDir) {
        Remove-Item -LiteralPath $msiObjDir -Recurse -Force
    }

    foreach ($year in $SupportedYears) {
        $yearOutDir = Join-Path $stageDir "bin\$year"
        $yearObjDir = ((Join-Path $msiObjDir $year) -replace '\\', '/') + '/'
        New-Item -ItemType Directory -Path $yearOutDir -Force | Out-Null

        $msbuildArgs = @(
            'build',
            $csprojPath,
            '-c', 'Release',
            "-p:RevitYear=$year",
            "-p:BaseIntermediateOutputPath=$yearObjDir",
            '-o', $yearOutDir,
            '--no-incremental'
        )

        # Prefer local Revit installation on C: or D: if present; otherwise csproj uses Nice3point NuGet packages
        foreach ($drive in @('C:', 'D:')) {
            $localRevitRoot = "$drive\Program Files\Autodesk\Revit $year"
            if (Test-Path -LiteralPath (Join-Path $localRevitRoot 'RevitAPI.dll')) {
                $msbuildArgs += "-p:RevitRoot=$localRevitRoot"
                break
            }
        }

        Write-Host "  Building Revit $year -> $yearOutDir"
        & $dotnetExe @msbuildArgs
        if ($LASTEXITCODE -ne 0) {
            throw "Failed to build RevitWorkspaceBridge for Revit $year (exit code $LASTEXITCODE)."
        }

        $builtDll = Join-Path $yearOutDir 'RevitWorkspaceBridge.dll'
        if (-not (Test-Path -LiteralPath $builtDll)) {
            throw "Expected add-in DLL missing after build: $builtDll"
        }
    }
} else {
    Write-Host "`n[3/5] Staging prebuilt C# Revit add-ins (-SkipBridgeBuild)..." -ForegroundColor Yellow
    $distBinRoot = Join-Path $RepoRoot 'dist\bin'
    foreach ($year in $SupportedYears) {
        $candidates = @(
            (Join-Path $distBinRoot $year),
            (Join-Path $distBinRoot "$year-v$CleanVersion")
        )
        $sourceDir = $null
        foreach ($cand in $candidates) {
            if (Test-Path -LiteralPath (Join-Path $cand 'RevitWorkspaceBridge.dll')) {
                $sourceDir = $cand
                break
            }
        }
        if (-not $sourceDir -and (Test-Path -LiteralPath $distBinRoot)) {
            $matched = Get-ChildItem -LiteralPath $distBinRoot -Directory -Filter "$year-*" |
                Sort-Object LastWriteTime -Descending |
                Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'RevitWorkspaceBridge.dll') } |
                Select-Object -First 1
            if ($matched) {
                $sourceDir = $matched.FullName
            }
        }
        if (-not $sourceDir) {
            throw "Prebuilt Revit $year add-in not found under '$distBinRoot'. Run without -SkipBridgeBuild."
        }
        $yearOutDir = Join-Path $stageDir "bin\$year"
        Copy-Item -LiteralPath $sourceDir -Destination $yearOutDir -Recurse -Force
        Write-Host "  Staged Revit $year from $sourceDir"
    }
}

# 4. Stage revit-bridge.exe, docs, and Register-RevitAddins.ps1
Write-Host "`n[4/5] Staging Rust binary, docs, and installer helper..." -ForegroundColor Yellow
Copy-Item -LiteralPath $rustExePath -Destination (Join-Path $stageDir 'revit-bridge.exe') -Force

foreach ($doc in @('LICENSE', 'THIRD_PARTY.md', 'README.md', 'README.ru.md')) {
    $srcDoc = Join-Path $RepoRoot $doc
    if (-not (Test-Path -LiteralPath $srcDoc)) {
        throw "Required documentation file missing: $srcDoc"
    }
    Copy-Item -LiteralPath $srcDoc -Destination (Join-Path $stageDir $doc) -Force
}

$registerScript = Join-Path $RepoRoot 'installer\Register-RevitAddins.ps1'
if (-not (Test-Path -LiteralPath $registerScript)) {
    throw "Missing installer helper: $registerScript"
}
Copy-Item -LiteralPath $registerScript -Destination (Join-Path $stageDir 'installer\Register-RevitAddins.ps1') -Force

# 5. Compile MSI packages with WiX v5 and write SHA256SUMS.txt
Write-Host "`n[5/5] Compiling MSI installers with WiX..." -ForegroundColor Yellow
$wxsPath = Join-Path $RepoRoot 'installer\RevitBridge.wxs'
$builtMsis = [System.Collections.Generic.List[string]]::new()

foreach ($scope in $Scopes) {
    $scopeLabel = if ($scope -eq 'perMachine') { 'PerMachine' } else { 'PerUser' }
    $msiName = "RevitBridge-v$CleanVersion-x64-$scopeLabel.msi"
    $msiPath = Join-Path $outDir $msiName

    if (Test-Path -LiteralPath $msiPath) {
        Remove-Item -LiteralPath $msiPath -Force
    }

    Write-Host "  Compiling $msiName (Scope=$scope)..."
    & $wixExe build `
        -arch x64 `
        -pdbtype none `
        -d "ProductVersion=$MsiVersion" `
        -d "InstallScope=$scope" `
        -d "StageDir=$stageDir" `
        -o $msiPath `
        $wxsPath
    if ($LASTEXITCODE -ne 0) {
        throw "WiX build failed for scope '$scope' (exit code $LASTEXITCODE)."
    }

    if (-not (Test-Path -LiteralPath $msiPath)) {
        throw "WiX did not produce expected MSI: $msiPath"
    }
    $sizeMb = [math]::Round((Get-Item -LiteralPath $msiPath).Length / 1MB, 2)
    Write-Host "  Built $msiPath ($sizeMb MB)" -ForegroundColor Green
    $builtMsis.Add($msiPath)
}

# Generate SHA256SUMS.txt
$checksumLines = [System.Collections.Generic.List[string]]::new()
foreach ($msiPath in $builtMsis) {
    $hash = (Get-FileHash -LiteralPath $msiPath -Algorithm SHA256).Hash.ToLowerInvariant()
    $name = [System.IO.Path]::GetFileName($msiPath)
    $checksumLines.Add("$hash  $name")
}

$sumsPath = Join-Path $outDir 'SHA256SUMS.txt'
$utf8NoBom = [System.Text.UTF8Encoding]::new($false)
[System.IO.File]::WriteAllText($sumsPath, (($checksumLines -join "`n") + "`n"), $utf8NoBom)

Write-Host "`n=== Build Complete ===" -ForegroundColor Green
Write-Host "Checksums written to: $sumsPath"
$checksumLines | ForEach-Object { Write-Host "  $_" }
