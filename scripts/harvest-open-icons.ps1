$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$SourcesDir = Join-Path $RepoRoot "target\icon-sources"
New-Item -ItemType Directory -Force $SourcesDir | Out-Null
$UserAgent = "SciPlate-IconHarvester/2.0 (https://github.com/flexs2n/SciPlate)"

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

function Harvest-NihBioArt {
    param([int]$MaxItems = 120)
    $TargetDir = Join-Path $SourcesDir "nih-bioart"
    $MetaPath = Join-Path $TargetDir "metadata.json"
    if ((Test-Path $MetaPath) -and ((Get-ChildItem $TargetDir -Filter "*.svg").Count -ge 20)) {
        Write-Host "Using cached NIH BioArt source: $TargetDir"
        return $TargetDir
    }
    New-Item -ItemType Directory -Force $TargetDir | Out-Null
    Write-Host "Harvesting NIH BioArt Source (CC0-1.0) SVGs via Wikimedia Commons..."
    $Entries = @()
    $Offset = 0
    $Batch = 25
    while ($Entries.Count -lt $MaxItems) {
        $SearchUrl = "https://commons.wikimedia.org/w/api.php?action=query&generator=search&gsrsearch=incategory:PD_US_NIH_NIAID+filetype:drawing&gsrnamespace=6&gsrlimit=$Batch&gsroffset=$Offset&prop=imageinfo&iiprop=url%7Csize&format=json"
        $RawJson = curl.exe -fsSL -A $UserAgent --max-time 25 $SearchUrl
        if ($LASTEXITCODE -ne 0 -or -not $RawJson) { break }
        $Parsed = $RawJson | ConvertFrom-Json
        if (-not $Parsed.query -or -not $Parsed.query.pages) { break }
        $Pages = $Parsed.query.pages.PSObject.Properties.Value
        foreach ($Page in $Pages) {
            if ($Entries.Count -ge $MaxItems) { break }
            $ImgUrl = $Page.imageinfo[0].url
            $SizeBytes = [int]$Page.imageinfo[0].size
            if (-not $ImgUrl -or -not $Page.title.ToLower().EndsWith(".svg") -or $SizeBytes -gt 480000) { continue }
            $CleanTitle = $Page.title -replace "^File:", "" -replace "\.svg$", ""
            $BioartId = $null
            if ($CleanTitle -match "NIH BioArt\s+(\d+)") { $BioartId = $Matches[1] }
            $DisplayName = ($CleanTitle -replace "\s*\(NIH BioArt[^)]*\)\s*", "").Trim()
            if (-not $DisplayName) { $DisplayName = $CleanTitle }
            $SafeFile = ("nih_" + ($CleanTitle -replace "[^a-zA-Z0-9]+", "_").Trim("_").ToLower()) + ".svg"
            $OutFile = Join-Path $TargetDir $SafeFile
            if (-not (Test-Path $OutFile)) {
                Start-Sleep -Milliseconds 350
                curl.exe -fsSL -A $UserAgent --max-time 20 $ImgUrl -o $OutFile
                if ($LASTEXITCODE -ne 0) {
                    Remove-Item -Force -ErrorAction SilentlyContinue $OutFile
                    continue
                }
            }
            $Entries += [PSCustomObject]@{
                file = $SafeFile
                name = $DisplayName
                category = "NIH BioArt"
                bioart_id = $BioartId
                url = if ($BioartId) { "https://bioart.niaid.nih.gov/bioart/$BioartId" } else { "https://bioart.niaid.nih.gov" }
            }
        }
        if (-not $Parsed.continue) { break }
        $Offset += $Batch
    }
    $Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($MetaPath, ($Entries | ConvertTo-Json -Depth 4), $Utf8NoBom)
    Write-Host "Harvested $($Entries.Count) NIH BioArt SVGs."
    return $TargetDir
}

function Harvest-SciDraw {
    param([int]$MaxItems = 80)
    $TargetDir = Join-Path $SourcesDir "scidraw"
    $MetaPath = Join-Path $TargetDir "metadata.json"
    if ((Test-Path $MetaPath) -and ((Get-ChildItem $TargetDir -Filter "*.svg").Count -ge 20)) {
        Write-Host "Using cached SciDraw source: $TargetDir"
        return $TargetDir
    }
    New-Item -ItemType Directory -Force $TargetDir | Out-Null
    Write-Host "Harvesting SciDraw (CC-BY-4.0) SVGs via Zenodo REST API..."
    $Entries = @()
    $PageNum = 1
    while ($Entries.Count -lt $MaxItems -and $PageNum -le 10) {
        $ApiUrl = "https://zenodo.org/api/records?q=%22scidraw.io%22&size=25&page=$PageNum"
        $RawJson = curl.exe -fsSL -A $UserAgent --max-time 25 $ApiUrl
        if ($LASTEXITCODE -ne 0 -or -not $RawJson) { break }
        $Hits = ($RawJson | ConvertFrom-Json).hits.hits
        if (-not $Hits -or $Hits.Count -eq 0) { break }
        foreach ($Rec in $Hits) {
            if ($Entries.Count -ge $MaxItems) { break }
            $SvgFile = $Rec.files | Where-Object { $_.key.ToLower().EndsWith(".svg") -and $_.size -le 480000 } | Select-Object -First 1
            if (-not $SvgFile) { continue }
            $SafeFile = "scidraw_$($Rec.id).svg"
            $OutFile = Join-Path $TargetDir $SafeFile
            if (-not (Test-Path $OutFile)) {
                curl.exe -fsSL -A $UserAgent --max-time 20 $SvgFile.links.self -o $OutFile
                if ($LASTEXITCODE -ne 0) {
                    Remove-Item -Force -ErrorAction SilentlyContinue $OutFile
                    continue
                }
            }
            $AuthorName = if ($Rec.metadata.creators -and $Rec.metadata.creators.Count -gt 0) { $Rec.metadata.creators[0].name.Trim(", ") } else { "SciDraw Contributor" }
            if (-not $AuthorName) { $AuthorName = "SciDraw Contributor" }
            $Entries += [PSCustomObject]@{
                file = $SafeFile
                name = $Rec.metadata.title
                category = "SciDraw Illustrations"
                author = $AuthorName
                doi = $Rec.doi
                spdx = if ($Rec.metadata.license.id) { $Rec.metadata.license.id } else { "CC-BY-4.0" }
            }
        }
        $PageNum += 1
    }
    $Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($MetaPath, ($Entries | ConvertTo-Json -Depth 4), $Utf8NoBom)
    Write-Host "Harvested $($Entries.Count) SciDraw SVGs."
    return $TargetDir
}

$BioiconsDir = Fetch-GitHubZip -Name "bioicons" -Url "https://github.com/duerrsimon/bioicons/archive/refs/heads/main.zip"
$HealthIconsDir = Fetch-GitHubZip -Name "healthicons" -Url "https://github.com/resolvetosavelives/healthicons/archive/refs/heads/main.zip"
$NihDir = Harvest-NihBioArt -MaxItems 120
$SciDrawDir = Harvest-SciDraw -MaxItems 80

$ArgsList = @(
    "run", "--release", "-p", "sciplate-cli", "--",
    "icons", "build-pack",
    "--bioicons-dir", $BioiconsDir,
    "--healthicons-dir", $HealthIconsDir,
    "--nih-bioart-dir", $NihDir,
    "--scidraw-dir", $SciDrawDir,
    "--manifest-dir", (Join-Path $RepoRoot "fixtures\open-svgs"),
    "--db", (Join-Path $RepoRoot "packs\sciplate-starter-pack.sqlite"),
    "--web-index", (Join-Path $RepoRoot "apps\desktop\public\starter-icons.json"),
    "--report", (Join-Path $RepoRoot "reports\icon-pack-report.json"),
    "--web-limit", "360"
)

Push-Location $RepoRoot
try {
    & cargo @ArgsList
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    Pop-Location
}
