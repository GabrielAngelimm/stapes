<#
.SYNOPSIS
Gera o instalador do Stapes em target\installer.

.DESCRIPTION
Compila a interface e os dois programas, junta as licenças de terceiros e chama o Inno Setup. Além do que o README pede
para compilar o Stapes, precisa do Inno Setup 6.7 ou mais novo da série 6: https://jrsoftware.org/isdl.php
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)

# O PowerShell não para quando um programa falha: aqui ele para.
function Invoke-Program([string] $Program, [string[]] $Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program $Arguments terminou com o código $LASTEXITCODE." }
}

$compiler = @(
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $compiler) { throw 'Falta o Inno Setup 6.7: https://jrsoftware.org/isdl.php' }

Invoke-Program npm @('run', 'ui:build')
Invoke-Program cargo @('build', '--release', '--locked', '-p', 'stapes-engine', '-p', 'stapes-ui')
Invoke-Program node @('tools/licenses.mjs', 'target/installer/THIRD-PARTY-LICENSES.txt')
Invoke-Program $compiler @('/Qp', 'installer\Stapes.iss')

Get-ChildItem target\installer\Stapes-*-setup.exe | Sort-Object LastWriteTime | Select-Object -Last 1 -ExpandProperty FullName
