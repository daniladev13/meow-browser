param([string]$TargetDirectory = 'target\meow-build-14')

$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$buildDirectory = Join-Path $repoRoot $TargetDirectory
$releaseDirectory = Join-Path $buildDirectory 'release'
$iconBuilder = Join-Path $PSScriptRoot 'Build-Icon.ps1'
$compiler = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
if (-not (Test-Path -LiteralPath $compiler)) {
    $compiler = Join-Path $env:WINDIR 'Microsoft.NET\Framework\v4.0.30319\csc.exe'
}

if (-not (Test-Path -LiteralPath $compiler)) {
    throw 'The .NET Framework C# compiler (csc.exe) was not found.'
}

& $iconBuilder
Push-Location $repoRoot
try {
    cargo build --locked --release --no-default-features --features webview --target-dir $buildDirectory --bin MeowBrowser --bin MeowEngine --bin MeowJsWorker
    if ($LASTEXITCODE -ne 0) {
        throw "Browser release build failed with exit code $LASTEXITCODE."
    }
}
finally {
    Pop-Location
}

$iconPath = Join-Path $repoRoot 'assets\icon.ico'
$noticesPath = Join-Path $buildDirectory 'ThirdPartyNotices.txt'
Get-ChildItem -LiteralPath (Join-Path $repoRoot 'licenses') -File | Sort-Object Name | ForEach-Object {
    "`n--- $($_.Name) ---`n"
    Get-Content -LiteralPath $_.FullName -Raw
} | Set-Content -LiteralPath $noticesPath -Encoding UTF8
$payload = @(
    @{ Path = (Join-Path $releaseDirectory 'MeowBrowser.exe'); Name = 'MeowBrowser.exe' },
    @{ Path = (Join-Path $releaseDirectory 'MeowEngine.exe'); Name = 'MeowEngine.exe' },
    @{ Path = (Join-Path $releaseDirectory 'MeowJsWorker.exe'); Name = 'MeowJsWorker.exe' },
    @{ Path = (Join-Path $repoRoot 'assets\meow.png'); Name = 'meow.png' },
    @{ Path = $iconPath; Name = 'MeowBrowser.ico' },
    @{ Path = (Join-Path $repoRoot 'LICENSE'); Name = 'License.txt' },
    @{ Path = $noticesPath; Name = 'ThirdPartyNotices.txt' }
)

foreach ($resource in $payload) {
    if (-not (Test-Path -LiteralPath $resource.Path)) {
        throw "Required installer payload is missing: $($resource.Path)"
    }
}

$outputPath = Join-Path $PSScriptRoot 'setup.exe'
$sourcePath = Join-Path $PSScriptRoot 'SetupWizard.cs'
$browserVersion = [Version](Get-Item (Join-Path $releaseDirectory 'MeowBrowser.exe')).VersionInfo.FileVersion
$versionSource = Join-Path $buildDirectory 'setup-version.cs'
$assemblyVersion = $browserVersion.ToString(3) + '.0'
@(
    '[assembly: System.Reflection.AssemblyTitle("Meow Browser Setup")]',
    '[assembly: System.Reflection.AssemblyProduct("Meow Browser")]',
    "[assembly: System.Reflection.AssemblyVersion(`"$assemblyVersion`")]",
    "[assembly: System.Reflection.AssemblyFileVersion(`"$assemblyVersion`")]"
) | Set-Content -LiteralPath $versionSource -Encoding UTF8
$arguments = @(
    '/nologo',
    '/target:winexe',
    '/optimize+',
    '/platform:anycpu',
    '/codepage:65001',
    "/out:$outputPath",
    "/win32icon:$iconPath",
    '/reference:System.Windows.Forms.dll',
    '/reference:System.Drawing.dll'
)

foreach ($resource in $payload) {
    $arguments += "/resource:$($resource.Path),$($resource.Name)"
}
$arguments += @($sourcePath, $versionSource)

& $compiler $arguments
if ($LASTEXITCODE -ne 0) {
    throw "C# compilation failed with exit code $LASTEXITCODE."
}

Write-Output "Standalone installer created: $outputPath"
foreach ($language in @('ru', 'en')) {
    $name = "whats-new.$language.html"
    Copy-Item -LiteralPath (Join-Path $repoRoot "release-notes\$name") -Destination (Join-Path $PSScriptRoot $name) -Force
}
