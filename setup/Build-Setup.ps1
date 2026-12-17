$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$releaseDirectory = Join-Path $repoRoot 'target\frontend-web-catengine-build\release'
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
    cargo build --locked --release --no-default-features --features webview --target-dir target\frontend-web-catengine-build --bin MeowBrowser --bin MeowEngine --bin MeowJsWorker
    if ($LASTEXITCODE -ne 0) {
        throw "Browser release build failed with exit code $LASTEXITCODE."
    }
}
finally {
    Pop-Location
}

$iconPath = Join-Path $repoRoot 'assets\icon.ico'
$payload = @(
    @{ Path = (Join-Path $releaseDirectory 'MeowBrowser.exe'); Name = 'MeowBrowser.exe' },
    @{ Path = (Join-Path $releaseDirectory 'MeowEngine.exe'); Name = 'MeowEngine.exe' },
    @{ Path = (Join-Path $releaseDirectory 'MeowJsWorker.exe'); Name = 'MeowJsWorker.exe' },
    @{ Path = (Join-Path $repoRoot 'assets\meow.png'); Name = 'meow.png' },
    @{ Path = $iconPath; Name = 'MeowBrowser.ico' },
    @{ Path = (Join-Path $repoRoot 'LICENSE'); Name = 'License.txt' }
)

foreach ($resource in $payload) {
    if (-not (Test-Path -LiteralPath $resource.Path)) {
        throw "Required installer payload is missing: $($resource.Path)"
    }
}

$outputPath = Join-Path $PSScriptRoot 'setup.exe'
$sourcePath = Join-Path $PSScriptRoot 'SetupWizard.cs'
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
$arguments += $sourcePath

& $compiler $arguments
if ($LASTEXITCODE -ne 0) {
    throw "C# compilation failed with exit code $LASTEXITCODE."
}

Write-Output "Standalone installer created: $outputPath"
