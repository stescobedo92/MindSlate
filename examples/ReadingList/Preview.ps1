# Render a sample prompt without changing the user profile.
$ErrorActionPreference = "Stop"
$theme = Join-Path $PSScriptRoot "Slate.omp.json"
oh-my-posh print primary --shell pwsh --config $theme --escape=false
Write-Host "  dotnet build"
dotnet build --nologo --verbosity quiet --tl:off
if ($LASTEXITCODE -ne 0) { throw "Build failed." }
oh-my-posh print primary --shell pwsh --config $theme --escape=false
