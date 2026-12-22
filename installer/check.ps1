<#
.SYNOPSIS
Instala, atualiza e desinstala o Stapes de verdade, e confere cada passo.

.DESCRIPTION
Mexe nos programas do usuário atual do Windows, então só roda no GitHub Actions.

.PARAMETER Setup
O instalador, como sai de installer\build.ps1.
#>
[CmdletBinding()]
param([Parameter(Mandatory)] [string] $Setup)

$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'Este teste instala e desinstala o Stapes: ele só roda no GitHub Actions.' }

$app = "$env:LOCALAPPDATA\Programs\Stapes"
$data = "$env:LOCALAPPDATA\Stapes"
$shortcut = "$([Environment]::GetFolderPath('Programs'))\Stapes.lnk"
$silent = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'

# Confere uma condição, esperando até $Seconds por ela.
function Assert([string] $What, [scriptblock] $Condition, [int] $Seconds = 20) {
    $until = (Get-Date).AddSeconds($Seconds)
    while (-not (& $Condition)) {
        if ((Get-Date) -ge $until) {
            Get-Content "$data\logs\engine.log" -ErrorAction SilentlyContinue | Select-Object -Last 40
            throw "Não passou: $What"
        }
        Start-Sleep -Milliseconds 200
    }
    Write-Host "Certo: $What"
}

# Espera só o programa, e não o que ele deixa aberto.
function Invoke-Setup([string] $Program) {
    $process = Start-Process $Program $silent -PassThru
    $null = $process.Handle
    if (-not $process.WaitForExit(120000)) { throw "$Program não terminou em dois minutos." }
    if ($process.ExitCode -ne 0) { throw "$Program terminou com o código $($process.ExitCode)." }
}

function Get-Engine { Get-Process stapes-engine -ErrorAction SilentlyContinue }

Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;

// A janela visível do Stapes, e o que o jogador faria com ela.
public static class Window {
    const int Maximized = 3, Minimized = 6, Restored = 9;
    const uint CloseMessage = 0x10, KeepSizeAndOrder = 0x5;

    delegate bool OnWindow(IntPtr window, IntPtr context);
    struct Edges { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] static extern bool EnumWindows(OnWindow onWindow, IntPtr context);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern bool IsZoomed(IntPtr window);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr window, int command);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Edges edges);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int width, int height, uint flags);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int length);

    static IntPtr Find() {
        var found = IntPtr.Zero;
        EnumWindows((window, context) => {
            var text = new StringBuilder(64);
            GetWindowText(window, text, text.Capacity);
            if (IsWindowVisible(window) && text.ToString() == "Stapes") found = window;
            return true;
        }, IntPtr.Zero);
        return found;
    }

    public static bool IsShown() { return Find() != IntPtr.Zero; }
    public static bool IsMaximized() { return IsZoomed(Find()); }
    public static void MoveTo(int x, int y) { SetWindowPos(Find(), IntPtr.Zero, x, y, 0, 0, KeepSizeAndOrder); }
    public static void Maximize() { ShowWindow(Find(), Maximized); }
    public static void Minimize() { ShowWindow(Find(), Minimized); }
    public static void Restore() { ShowWindow(Find(), Restored); }
    public static void Close() { PostMessage(Find(), CloseMessage, IntPtr.Zero, IntPtr.Zero); }
    public static string Place() {
        Edges edges;
        GetWindowRect(Find(), out edges);
        return edges.Left + "," + edges.Top + "," + edges.Right + "," + edges.Bottom;
    }
}
'@

# Abre o Stapes como o atalho do menu Iniciar. A janela só aparece depois que a página dela carregou, falou com o
# motor e desenhou a primeira tela.
function Open-Window {
    Start-Process "$app\stapes-engine.exe"
    Assert 'a janela do Stapes apareceu' { [Window]::IsShown() } 60
}

function Get-Startup {
    (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run').PSObject.Properties['Stapes'].Value
}

function Get-Uninstaller {
    Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' -ErrorAction SilentlyContinue |
        Where-Object { $_.PSObject.Properties['DisplayName'] -and $_.DisplayName -like 'Stapes*' }
}

Write-Host '::group::Instalar'
Invoke-Setup $Setup
foreach ($file in 'stapes-engine.exe', 'stapes-ui.exe', 'LICENSE.txt', 'THIRD-PARTY-LICENSES.txt') {
    Assert "$file foi instalado" { Test-Path "$app\$file" } 0
}
Assert 'o atalho está no menu Iniciar' { Test-Path $shortcut } 0
Assert 'o Windows sabe desinstalar' { (Get-Uninstaller).DisplayVersion -eq (Get-Item "$app\stapes-engine.exe").VersionInfo.ProductVersion } 0
Assert 'uma instalação silenciosa não abre o Stapes' { -not (Get-Engine) } 0
Write-Host '::endgroup::'

# Só existe um instalador para testar. Com um byte a mais, os programas passam por uma versão anterior.
$programs = 'stapes-engine.exe', 'stapes-ui.exe' | ForEach-Object { "$app\$_" }
$latest = (Get-FileHash $programs).Hash
foreach ($program in $programs) { [IO.File]::AppendAllText($program, ' ') }

Write-Host '::group::Abrir'
Open-Window
Assert 'ele vai abrir com o Windows' { (Get-Startup) -eq "`"$app\stapes-engine.exe`" --background" }
Write-Host '::endgroup::'

Write-Host '::group::Fechar a janela e abrir de novo'
[Window]::MoveTo(17, 9)
$place = [Window]::Place()
[Window]::Maximize()
Assert 'a janela ficou maximizada' { [Window]::IsMaximized() }
[Window]::Minimize()
[Window]::Close()
Assert 'a janela fechou' { -not [Window]::IsShown() }
Open-Window
Assert 'ela voltou maximizada' { [Window]::IsMaximized() }
[Window]::Restore()
Assert "ela voltou para onde estava ($place)" { [Window]::Place() -eq $place }
Write-Host '::endgroup::'

Write-Host '::group::Atualizar com a janela aberta'
[Window]::MoveTo(33, 21)
$place = [Window]::Place()
$before = (Get-Engine).Id
Invoke-Setup $Setup
Assert 'o Stapes voltou' { (Get-Engine) -and (Get-Engine).Id -ne $before }
Assert 'os programas foram trocados' { -not (Compare-Object (Get-FileHash $programs).Hash $latest) } 0
Assert 'ele voltou sem abrir a janela' { -not [Window]::IsShown() } 0
Open-Window
Assert "a janela voltou para onde a atualização a fechou ($place)" { [Window]::Place() -eq $place }
Write-Host '::endgroup::'

Write-Host '::group::Desinstalar com a janela aberta'
Invoke-Setup "$app\unins000.exe"
Assert 'o Stapes fechou' { -not (Get-Process stapes-engine, stapes-ui -ErrorAction SilentlyContinue) }
Assert 'a pasta do programa sumiu' { -not (Test-Path $app) }
Assert 'o atalho sumiu' { -not (Test-Path $shortcut) }
Assert 'ele não abre mais com o Windows' { -not (Get-Startup) }
Assert 'o Windows não lista mais o Stapes' { -not (Get-Uninstaller) }
Assert 'os volumes medidos e os ajustes ficaram' { Test-Path "$data\stapes.db" }
Write-Host '::endgroup::'
