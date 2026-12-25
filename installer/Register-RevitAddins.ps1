[CmdletBinding()]
param(
    [string]$InstallDir = '',
    [ValidateSet('perUser', 'perMachine')]
    [string]$Scope = 'perUser',
    [switch]$Remove,
    # Optional overrides for isolated/hermetic testing without touching user or machine Revit folders
    [string]$AddinsBaseOverride = '',
    [string]$AutodeskRootsOverride = ''
)

$ErrorActionPreference = 'Stop'

$SupportedYears   = @('2021', '2022', '2023', '2024', '2025', '2026', '2027')
$BridgeAddInId    = '6A8F42F6-AB89-4ED9-993E-A5DBF2C5C73D'
$ManifestFileName = 'RevitWorkspaceBridge.addin'
$Utf8NoBom        = [System.Text.UTF8Encoding]::new($false)

function Write-Utf8NoBom {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][string]$Content
    )
    $parent = Split-Path -Parent $Path
    if ($parent -and -not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    [System.IO.File]::WriteAllText($Path, $Content, $Utf8NoBom)
}

function Test-IsSystemContext {
    try {
        if ([System.Security.Principal.WindowsIdentity]::GetCurrent().IsSystem) {
            return $true
        }
    } catch { }
    if ([string]::IsNullOrWhiteSpace($env:LOCALAPPDATA) -or $env:LOCALAPPDATA -like '*\systemprofile\*') {
        return $true
    }
    return $false
}

function Test-ManifestMatchesBridgeAddInId {
    param([Parameter(Mandatory = $true)][string]$ManifestPath)
    try {
        [xml]$doc = [System.IO.File]::ReadAllText($ManifestPath)
        $addIns = @($doc.SelectNodes('/RevitAddIns/AddIn'))
        if ($addIns.Count -eq 0) {
            return $false
        }
        foreach ($node in $addIns) {
            $idNode = $node.SelectSingleNode('AddInId')
            if ($null -eq $idNode) {
                return $false
            }
            $idValue = $idNode.InnerText.Trim()
            if ($idValue -ine $BridgeAddInId) {
                return $false
            }
        }
        return $true
    } catch {
        return $false
    }
}

# Resolve and normalize InstallDir (handles MSI "[INSTALLFOLDER]." cleanly)
if ([string]::IsNullOrWhiteSpace($InstallDir)) {
    $InstallDir = Split-Path -Parent $PSScriptRoot
}
$InstallDir = [System.IO.Path]::GetFullPath($InstallDir).TrimEnd('\', '/')

# Resolve target Revit Addins base folder
if (-not [string]::IsNullOrWhiteSpace($AddinsBaseOverride)) {
    $addinsBase = [System.IO.Path]::GetFullPath($AddinsBaseOverride).TrimEnd('\', '/')
} elseif ($Scope -eq 'perMachine') {
    $addinsBase = Join-Path $env:ProgramData 'Autodesk\Revit\Addins'
} else {
    $addinsBase = Join-Path $env:APPDATA 'Autodesk\Revit\Addins'
}

$autodeskRoots = if (-not [string]::IsNullOrWhiteSpace($AutodeskRootsOverride)) {
    @($AutodeskRootsOverride -split ';' | ForEach-Object { $_.Trim() } | Where-Object { $_ -ne '' })
} else {
    @('C:\Program Files\Autodesk', 'D:\Program Files\Autodesk')
}

Write-Host "Revit Bridge Add-in Helper (Scope=$Scope, Remove=$($Remove.IsPresent))"
Write-Host "  InstallDir : $InstallDir"
Write-Host "  AddinsBase : $addinsBase"

if ($Remove) {
    $removedCount = 0
    foreach ($year in $SupportedYears) {
        $manifestPath = Join-Path (Join-Path $addinsBase $year) $ManifestFileName
        if (-not (Test-Path -LiteralPath $manifestPath)) {
            continue
        }
        if (Test-ManifestMatchesBridgeAddInId -ManifestPath $manifestPath) {
            Remove-Item -LiteralPath $manifestPath -Force
            Write-Host "  Removed manifest: $manifestPath"
            $removedCount++
        } else {
            Write-Warning "  Preserved $manifestPath (AddInId does not match $BridgeAddInId)"
        }
    }
    Write-Host "Unregistration complete ($removedCount manifest(s) removed; backups and user data preserved)."
    exit 0
}

# 1. Write config.json ONLY if not already present (preserves user config on upgrade)
$configPath = Join-Path $InstallDir 'config.json'
if (Test-Path -LiteralPath $configPath) {
    Write-Host "  Preserving existing config: $configPath"
} else {
    $isSystem = Test-IsSystemContext
    if ($isSystem) {
        $publicRoot = if (-not [string]::IsNullOrWhiteSpace($env:PUBLIC)) { $env:PUBLIC } else { 'C:\Users\Public' }
        $workspaceRoot = Join-Path $publicRoot 'Documents\RevitBridge\WORK'
        $stateRoot = Join-Path $env:ProgramData 'RevitBridge\state'
    } else {
        $desktop = [Environment]::GetFolderPath('Desktop')
        if ([string]::IsNullOrWhiteSpace($desktop)) {
            $desktop = Join-Path $env:USERPROFILE 'Desktop'
        }
        $workspaceRoot = Join-Path $desktop 'WORK'
        $stateRoot = Join-Path $env:LOCALAPPDATA 'RevitBridge\state'
    }

    $cfg = [ordered]@{
        workspaceRoot     = $workspaceRoot
        stateRoot         = $stateRoot
        autodeskRoots     = @($autodeskRoots)
        supportedVersions = @($SupportedYears)
    }

    $json = $cfg | ConvertTo-Json -Depth 4
    Write-Utf8NoBom -Path $configPath -Content ($json + "`r`n")
    Write-Host "  Created default config: $configPath"

    try {
        if (-not (Test-Path -LiteralPath $stateRoot)) {
            New-Item -ItemType Directory -Path $stateRoot -Force | Out-Null
        }
    } catch {
        Write-Warning "  Could not pre-create stateRoot '$stateRoot': $($_.Exception.Message)"
    }
}

# 2. Detect installed Revit 2021-2027 versions (C:\Program Files\Autodesk, D:\Program Files\Autodesk, existing Addins folders)
$detectedYears = [System.Collections.Generic.List[string]]::new()
$extraAddinsChecks = @($addinsBase)
if ([string]::IsNullOrWhiteSpace($AddinsBaseOverride)) {
    $userAddins = Join-Path $env:APPDATA 'Autodesk\Revit\Addins'
    $machineAddins = Join-Path $env:ProgramData 'Autodesk\Revit\Addins'
    if ($extraAddinsChecks -notcontains $userAddins) { $extraAddinsChecks += $userAddins }
    if ($extraAddinsChecks -notcontains $machineAddins) { $extraAddinsChecks += $machineAddins }
}

foreach ($year in $SupportedYears) {
    $found = $false
    foreach ($root in $autodeskRoots) {
        if ([string]::IsNullOrWhiteSpace($root)) { continue }
        $revitDir = Join-Path $root "Revit $year"
        if ((Test-Path -LiteralPath (Join-Path $revitDir 'Revit.exe')) -or
            (Test-Path -LiteralPath (Join-Path $revitDir 'RevitAPI.dll'))) {
            $found = $true
            break
        }
    }
    if (-not $found) {
        foreach ($checkBase in $extraAddinsChecks) {
            if (-not [string]::IsNullOrWhiteSpace($checkBase) -and
                (Test-Path -LiteralPath (Join-Path $checkBase $year))) {
                $found = $true
                break
            }
        }
    }
    if ($found) {
        $detectedYears.Add($year)
    }
}

if ($detectedYears.Count -eq 0) {
    Write-Warning "No installed Autodesk Revit 2021-2027 versions detected. Skipping .addin registration."
    exit 0
}

Write-Host "  Detected Revit versions: $($detectedYears -join ', ')"

# 3. Register RevitWorkspaceBridge.addin for each detected Revit version with a compiled DLL
$registeredCount = 0
foreach ($year in $detectedYears) {
    $dllPath = Join-Path $InstallDir "bin\$year\RevitWorkspaceBridge.dll"
    if (-not (Test-Path -LiteralPath $dllPath)) {
        Write-Warning "  Skipping Revit ${year}: missing $dllPath"
        continue
    }

    $yearAddinDir = Join-Path $addinsBase $year
    if (-not (Test-Path -LiteralPath $yearAddinDir)) {
        New-Item -ItemType Directory -Path $yearAddinDir -Force | Out-Null
    }

    $escapedDll = [System.Security.SecurityElement]::Escape($dllPath)
    $manifestXml = @"
<?xml version="1.0" encoding="utf-8"?>
<RevitAddIns>
  <AddIn Type="Application">
    <Name>Revit Workspace Bridge</Name>
    <Assembly>$escapedDll</Assembly>
    <AddInId>$BridgeAddInId</AddInId>
    <FullClassName>RevitWorkspace.Bridge</FullClassName>
    <VendorId>RWMC</VendorId>
    <VendorDescription>Local Revit Bridge MCP add-in</VendorDescription>
  </AddIn>
</RevitAddIns>
"@
    $manifestXml = $manifestXml.TrimEnd() + "`r`n"

    $manifestPath = Join-Path $yearAddinDir $ManifestFileName
    if (Test-Path -LiteralPath $manifestPath) {
        $existing = [System.IO.File]::ReadAllText($manifestPath)
        if ($existing -ne $manifestXml) {
            $backupPath = "$manifestPath.bak"
            if (Test-Path -LiteralPath $backupPath) {
                $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
                $backupPath = "$manifestPath.$stamp.bak"
            }
            Copy-Item -LiteralPath $manifestPath -Destination $backupPath -Force
            Write-Host "  Backed up previous manifest to: $backupPath"
        }
    }

    Write-Utf8NoBom -Path $manifestPath -Content $manifestXml
    Write-Host "  Registered add-in: $manifestPath -> $dllPath"
    $registeredCount++
}

Write-Host "Registration complete ($registeredCount add-in manifest(s) active)."
exit 0
