param([switch]$PublicRelease)
$ErrorActionPreference = 'Stop'
$feed = $env:OPENISLAND_RELEASE_REPO
if ($PublicRelease -and !$feed) { $feed = 'Hi9841/OpenIsland' }
if (!$feed) { Write-Warning 'Local package. Release checks are disabled.' }

$app = Join-Path $PSScriptRoot 'rune/Cargo.toml'
$release = Join-Path $PSScriptRoot '.release'
$downloads = Join-Path $PSScriptRoot 'site/downloads'
$platform = 'x86_64-pc-windows-msvc'
$target = Join-Path $release 'rune-local/target'

$compiler = (Get-Command makensis.exe -ErrorAction SilentlyContinue).Source
if (!$compiler) { $compiler = Join-Path ${env:ProgramFiles(x86)} 'NSIS\makensis.exe' }
if (!(Test-Path -LiteralPath $compiler)) { throw 'Install NSIS 3 to package OpenIsland Setup.' }

$metadataJson = cargo metadata --locked --format-version 1 --filter-platform $platform --manifest-path $app
if ($LASTEXITCODE -ne 0) { throw 'Could not read Cargo metadata.' }
$metadata = $metadataJson | ConvertFrom-Json
$package = $metadata.packages | Where-Object { $_.id -eq $metadata.resolve.root }
$version = $package.version
if ($version -cnotmatch '^([0-9]+)\.([0-9]+)\.([0-9]+)(?:[-+].+)?$') {
    throw "Cannot derive the installer version from '$version'."
}
$versionParts = $Matches[1], $Matches[2], $Matches[3]
foreach ($part in $versionParts) {
    if ([uint64]$part -gt 65535) { throw "Windows version components must be at most 65535. Cargo version is '$version'." }
}
$peVersion = ($versionParts -join '.') + '.0'

$previousFeed = $env:OPENISLAND_RELEASE_REPO
try {
    if ($feed) { $env:OPENISLAND_RELEASE_REPO = $feed }
    cargo build --release --locked --target $platform --manifest-path $app --target-dir $target
    if ($LASTEXITCODE -ne 0) { throw 'The Windows build failed.' }
} finally {
    $env:OPENISLAND_RELEASE_REPO = $previousFeed
}

$rune = $metadata.packages | Where-Object { $_.name -eq 'rune' } | Select-Object -First 1
$root = Split-Path -Parent $rune.manifest_path
while ($root -and !(Test-Path -LiteralPath (Join-Path $root 'LICENSE'))) { $root = Split-Path -Parent $root }
if (!$root) { throw 'Could not locate the Rune license.' }
$stage = Join-Path $release ("package-" + [guid]::NewGuid().ToString('N'))
$publish = Join-Path $stage 'payload'
$installer = Join-Path $stage 'OpenIsland-Setup.exe'
$binary = Join-Path $stage 'OpenIsland-win-x64.zip'
$source = Join-Path $stage 'OpenIsland-source.zip'
$checksums = Join-Path $stage 'SHA256SUMS.txt'
$artifacts = $installer, $binary, $source

try {
    New-Item -ItemType Directory -Path $downloads,$publish -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination (Join-Path $publish 'LICENSE-Rune.txt')
    Copy-Item -LiteralPath (Join-Path $target "$platform/release/openisland.exe") -Destination (Join-Path $publish 'OpenIsland.exe')
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'LICENSE') -Destination (Join-Path $publish 'LICENSE-OpenIsland.txt')
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'README.md') -Destination $publish
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'hooks') -Destination $publish -Recurse -Force
    Copy-Item -LiteralPath (Join-Path $target "$platform/release/oi.exe") -Destination $publish
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'rune/marks/LICENSE.txt') -Destination (Join-Path $publish 'LICENSE-LobeHub.txt')
    $files = 'OpenIsland.exe','LICENSE-LobeHub.txt','oi.exe','LICENSE-OpenIsland.txt','LICENSE-Rune.txt','README.md','hooks' | ForEach-Object { Join-Path $publish $_ }
    Compress-Archive -LiteralPath $files -DestinationPath $binary -Force

    & $compiler /V2 "/DVERSION=$version" "/DPE_VERSION=$peVersion" "/DPAYLOAD=$publish" "/DOUTPUT=$installer" (Join-Path $PSScriptRoot 'installer/setup.nsi')
    if ($LASTEXITCODE -ne 0) { throw 'Windows installer build failed.' }

    Add-Type -AssemblyName System.IO.Compression,System.IO.Compression.FileSystem
    $sourceFiles = @('.gitignore', 'LICENSE', 'README.md', 'DESIGN.md', 'docs/showcase.jpg', '.gitattributes', 'AGENTS.md', 'artwork/wallpaper.py', 'artwork/OpenIsland-3840.png', 'artwork/OpenIsland-1920.png', 'artwork/OpenIsland-960.png', 'release.ps1', 'rune/build.rs', 'rune/Cargo.toml', 'rune/Cargo.lock', 'verify/rune-cua.py', 'verify/rune-hover.json', 'verify/desktop-cua.py')
    $sourceFiles += @('verify/gallery.py','verify/gallery_checks.py','oploop/measure.py','oploop/compact.py','oploop/report.py','oploop/JOURNEYS.md')
    $sourceFiles += Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'verify/goldens') -Recurse -Filter '*.png' -File | ForEach-Object { $_.FullName.Substring($PSScriptRoot.Length + 1).Replace('\','/') }
    $sourceFiles += @('verify/spotify-cua.py','verify/hover-sweep.py','GUIDE.md','verify/grid-native.py','verify/stress.py','verify/stress-fixtures.rs','verify/stress-template.html')
    $sourceFiles += Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'rune/src') -Recurse -Filter '*.rs' -File | ForEach-Object { $_.FullName.Substring($PSScriptRoot.Length + 1).Replace('\','/') }
    $sourceFiles += Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'hooks') -File | ForEach-Object { "hooks/$($_.Name)" }
    $sourceFiles += Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'site') -File | ForEach-Object { "site/$($_.Name)" }
    $sourceFiles += Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'site/assets') -File | ForEach-Object { "site/assets/$($_.Name)" }
    $sourceFiles += 'verify/marks.py'
    $sourceFiles += @('installer/setup.nsi', 'installer/setup.ico', 'installer/horizon.png', 'installer/art.py', 'verify/installer.py')
    $sourceFiles += Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'rune/marks') -File | ForEach-Object { "rune/marks/$($_.Name)" }
    $archive = [IO.Compression.ZipArchive]::new([IO.File]::Open($source, [IO.FileMode]::CreateNew), [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($relative in ($sourceFiles | Sort-Object -Unique)) {
            [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, (Join-Path $PSScriptRoot $relative), "OpenIsland/$relative", [IO.Compression.CompressionLevel]::Optimal) | Out-Null
        }
    }
    finally {
        $archive.Dispose()
    }

    $artifacts | ForEach-Object {
        $hash = Get-FileHash -LiteralPath $_ -Algorithm SHA256
        '{0}  {1}' -f $hash.Hash.ToLowerInvariant(), (Split-Path -Leaf $_)
    } | Set-Content -LiteralPath $checksums -Encoding Ascii

    foreach ($artifact in ($artifacts + $checksums)) {
        $destination = Join-Path $downloads (Split-Path -Leaf $artifact)
        if (Test-Path -LiteralPath $destination) {
            [IO.File]::Replace($artifact, $destination, (Join-Path $stage ((Split-Path -Leaf $artifact) + '.bak')))
        }
        else {
            [IO.File]::Move($artifact, $destination)
        }
        Get-Item -LiteralPath $destination | Select-Object FullName, Length
    }
}
finally {
    if (Test-Path -LiteralPath $stage) {
        # Delete only the staging directory created for this release.
        $resolvedStage = (Resolve-Path -LiteralPath $stage).ProviderPath
        $resolvedRelease = (Resolve-Path -LiteralPath $release).ProviderPath
        if ((Split-Path -Parent $resolvedStage) -eq $resolvedRelease -and
            (Split-Path -Leaf $resolvedStage) -match '^package-[0-9a-f]{32}$') {
            Remove-Item -LiteralPath $resolvedStage -Recurse -Force
        }
    }
}
