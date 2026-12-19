param(
    [ValidateSet('2021','2022','2023','2024','2025','2026')][string[]]$Years = @('2025','2026'),
    [string]$DotNet = 'dotnet',
    [string]$AutodeskRoot = (Join-Path $env:ProgramFiles 'Autodesk'),
    [switch]$AllowNuGetApi
)
$ErrorActionPreference = 'Stop'
foreach ($year in $Years) {
    $candidates = @(
        (Join-Path $AutodeskRoot "Revit $year"),
        "C:\Program Files\Autodesk\Revit $year",
        "D:\Program Files\Autodesk\Revit $year"
    ) | Select-Object -Unique
    $revitRoot = $candidates | Where-Object { Test-Path -LiteralPath (Join-Path $_ 'RevitAPI.dll') } | Select-Object -First 1
    if (!$revitRoot) {
        $revitRoot = Join-Path $AutodeskRoot "Revit $year"
        if (!$AllowNuGetApi) {
            throw "Revit $year API is missing: $revitRoot (pass -AllowNuGetApi to build against Nice3point.Revit.Api NuGet packages)"
        }
    }
    $destination = Join-Path $PSScriptRoot "server\bin\$year"
    & $DotNet build (Join-Path $PSScriptRoot 'bridge\RevitWorkspaceBridge.csproj') -c Release "-p:RevitYear=$year" "-p:RevitRoot=$revitRoot" "-p:PathMap=$PSScriptRoot=/_/" '-p:DebugType=None' '-p:RestoreIgnoreFailedSources=true' -o $destination --nologo
    if ($LASTEXITCODE -ne 0) { throw "Build failed for Revit $year" }
}
