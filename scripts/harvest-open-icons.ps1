$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$SourcesDir = Join-Path $RepoRoot "target\icon-sources"
New-Item -ItemType Directory -Force $SourcesDir | Out-Null

function Fetch-GitHubZip {
    param(
        [string]$Name,
        [string]$Url
    )
    $ExtractRoot = Join-Path $SourcesDir $Name
    if (Test-Path $ExtractRoot) {
        Write-Host "Using cached source: $ExtractRoot"
        return $ExtractRoot
    }
    $ZipPath = Join-Path $SourcesDir "$Name.zip"
    Write-Host "Downloading $Name from $Url..."
    curl.exe -fSL $Url -o $ZipPath
    if ($LASTEXITCODE -ne 0) { throw "Failed to download $Name" }
    $TempExtract = Join-Path $SourcesDir "$Name-tmp"
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $TempExtract
    Expand-Archive -Path $ZipPath -DestinationPath $TempExtract -Force
    $Inner = Get-ChildItem -Directory $TempExtract | Select-Object -First 1
    Move-Item -Path $Inner.FullName -Destination $ExtractRoot
    Remove-Item -Recurse -Force $TempExtract
    Remove-Item -Force $ZipPath
    return $ExtractRoot
}

$BioiconsDir = Fetch-GitHubZip -Name "bioicons" -Url "https://github.com/duerrsimon/bioicons/archive/refs/heads/main.zip"
$HealthIconsDir = Fetch-GitHubZip -Name "healthicons" -Url "https://github.com/resolvetosavelives/healthicons/archive/refs/heads/main.zip"

$NihDir = Join-Path $SourcesDir "nih-bioart"
$SciDrawDir = Join-Path $SourcesDir "scidraw"

$ArgsList = @(
    "run", "--release", "-p", "sciplate-cli", "--",
    "icons", "build-pack",
    "--bioicons-dir", $BioiconsDir,
    "--healthicons-dir", $HealthIconsDir,
    "--manifest-dir", (Join-Path $RepoRoot "fixtures\open-svgs"),
    "--db", (Join-Path $RepoRoot "packs\sciplate-starter-pack.sqlite"),
    "--web-index", (Join-Path $RepoRoot "apps\desktop\public\starter-icons.json"),
    "--report", (Join-Path $RepoRoot "reports\icon-pack-report.json"),
    "--web-limit", "300"
)
if (Test-Path $NihDir) {
    $ArgsList += @("--nih-bioart-dir", $NihDir)
}
if (Test-Path $SciDrawDir) {
    $ArgsList += @("--scidraw-dir", $SciDrawDir)
}

Push-Location $RepoRoot
try {
    & cargo @ArgsList
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    Pop-Location
}
