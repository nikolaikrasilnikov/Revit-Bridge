param(
    [string]$WorkspaceRoot = (Join-Path ([Environment]::GetFolderPath('Desktop')) 'WORK'),
    [string]$InstallDir = '',
    [string[]]$Years = @('2021','2022','2023','2024','2025','2026'),
    [string[]]$ConnectClients = @(),
    [ValidateSet('code','full')][string]$Toolset = 'code',
    [switch]$SkipBuild,
    [switch]$AllowNuGetApi
)
$ErrorActionPreference = 'Stop'
$packageRoot = Split-Path -Parent $PSScriptRoot
if (!$InstallDir) { $InstallDir = $packageRoot }

Write-Host "=== Revit Bridge 0.9.0 Installer ===" -ForegroundColor Cyan
Write-Host "Package root: $packageRoot"

# 1. Detect installed Revit versions across C: and D:
$detected = @()
$autodeskRoots = @()
foreach ($drive in @('C:', 'D:')) {
    $root = "$drive\Program Files\Autodesk"
    if (Test-Path -LiteralPath $root) { $autodeskRoots += $root }
    foreach ($year in $Years) {
        $exe = "$root\Revit $year\Revit.exe"
        if (Test-Path -LiteralPath $exe) {
            $detected += [PSCustomObject]@{ Year = $year; Root = "$root\Revit $year"; Executable = $exe }
        }
    }
}
if ($detected.Count -eq 0) {
    Write-Warning "No local Autodesk Revit 2021-2026 installations detected."
} else {
    Write-Host "Detected Revit installations: $(($detected | ForEach-Object Year) -join ', ')"
}

# 2. Ensure Node dependencies exist
$serverDir = if (Test-Path -LiteralPath (Join-Path $packageRoot 'server\server.mjs')) { Join-Path $packageRoot 'server' } else { $packageRoot }
if (!(Test-Path -LiteralPath (Join-Path $serverDir 'node_modules\@modelcontextprotocol\sdk'))) {
    Write-Host "Installing Node.js dependencies..."
    Push-Location $serverDir
    try {
        & npm ci --omit=dev 2>&1 | Out-Host
        if ($LASTEXITCODE -ne 0) { & npm install --omit=dev 2>&1 | Out-Host }
    } finally { Pop-Location }
}

# 3. Build or locate prebuilt Revit add-in DLLs
$binBase = Join-Path $serverDir 'bin'
$buildYears = @($detected | ForEach-Object Year)
if (!$SkipBuild -and $buildYears.Count -gt 0) {
    Write-Host "Building Revit Bridge DLLs for: $($buildYears -join ', ')..."
    $buildArgs = @{ Years = $buildYears }
    if ($AllowNuGetApi) { $buildArgs.AllowNuGetApi = $true }
    & (Join-Path $packageRoot 'build.ps1') @buildArgs
    if ($LASTEXITCODE -ne 0) { throw "Build failed." }
}

# 4. Write config.json if absent
$configPath = Join-Path $serverDir 'config.json'
if (!(Test-Path -LiteralPath $configPath)) {
    New-Item -ItemType Directory -Path $WorkspaceRoot -Force | Out-Null
    $stateRoot = Join-Path $serverDir 'work\state'
    New-Item -ItemType Directory -Path $stateRoot -Force | Out-Null
    $cfg = [ordered]@{
        workspaceRoot = $WorkspaceRoot
        stateRoot = $stateRoot
        autodeskRoot = if ($autodeskRoots.Count -gt 0) { $autodeskRoots[0] } else { 'C:\Program Files\Autodesk' }
        autodeskRoots = if ($autodeskRoots.Count -gt 0) { $autodeskRoots } else { @('C:\Program Files\Autodesk') }
        supportedVersions = if ($buildYears.Count -gt 0) { $buildYears } else { @('2025','2026') }
    }
    $cfg | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $configPath -Encoding utf8
    Write-Host "Created config: $configPath"
}

# 5. Register Revit .addin manifests for every detected Revit version with a built DLL
foreach ($inst in $detected) {
    $dll = Join-Path $binBase "$($inst.Year)\RevitWorkspaceBridge.dll"
    if (!(Test-Path -LiteralPath $dll)) {
        Write-Warning "Skipping Revit $($inst.Year): missing $dll"
        continue
    }
    $addinDir = Join-Path $env:APPDATA "Autodesk\Revit\Addins\$($inst.Year)"
    New-Item -ItemType Directory -Path $addinDir -Force | Out-Null
    $manifestPath = Join-Path $addinDir 'RevitWorkspaceBridge.addin'
    $xml = @"
<?xml version="1.0" encoding="utf-8"?>
<RevitAddIns>
  <AddIn Type="Application">
    <Name>Revit Workspace Bridge</Name>
    <Assembly>$dll</Assembly>
    <AddInId>6A8F42F6-AB89-4ED9-993E-A5DBF2C5C73D</AddInId>
    <FullClassName>RevitWorkspace.Bridge</FullClassName>
    <VendorId>RWMC</VendorId>
    <VendorDescription>Local Revit Bridge MCP add-in</VendorDescription>
  </AddIn>
</RevitAddIns>
"@
    Set-Content -LiteralPath $manifestPath -Value $xml -Encoding utf8
    Write-Host "Registered add-in: $manifestPath"
}

# 6. Connect requested AI clients (or list available clients)
$connectScript = Join-Path $serverDir 'connect-ai.mjs'
if (Test-Path -LiteralPath $connectScript) {
    if ($ConnectClients.Count -gt 0) {
        foreach ($client in $ConnectClients) {
            Write-Host "Connecting AI client: $client ($Toolset mode)..."
            & node $connectScript --connect $client --toolset $Toolset
        }
    } else {
        Write-Host "`nAvailable AI clients (connect anytime via Revit ribbon -> Connect AI App):" -ForegroundColor Yellow
        & node $connectScript --list
    }
}

Write-Host "`nInstallation complete. Start Revit and open the 'Revit Bridge' ribbon tab." -ForegroundColor Green
