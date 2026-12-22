; O instalador do Stapes, para o Inno Setup 6.7. `installer/build.ps1` compila os programas e chama este script.
;
; Instala só para quem está usando o computador, sem pedir administrador: um clique em "Instalar" e pronto. Antes de
; trocar ou tirar os arquivos, pede ao Stapes para sair, e ele devolve o volume dos jogos abertos.

#ifndef Programs
  #define Programs "..\target\release"
#endif
#ifndef Licenses
  #define Licenses "..\target\installer\THIRD-PARTY-LICENSES.txt"
#endif
#define Engine "stapes-engine.exe"
#define Interface "stapes-ui.exe"
#define Version GetStringFileInfo(AddBackslash(Programs) + Engine, PRODUCT_VERSION)
#if Version == ""
  #error Falta o motor compilado, ou ele não diz a versão. Rode installer\build.ps1.
#endif
#define WebViewSetup "MicrosoftEdgeWebview2Setup.exe"
#define Repository "https://github.com/GabrielAngelimm/stapes"

[Setup]
AppId={{99CB918F-8A1E-4790-804B-B9FD86F48DCD}
AppName=Stapes
AppVersion={#Version}
AppVerName=Stapes {#Version}
AppPublisher=Stapes
AppCopyright=Copyright (c) 2026 Stapes
AppPublisherURL={#Repository}
AppSupportURL={#Repository}/issues
AppUpdatesURL={#Repository}/releases
VersionInfoVersion={#Version}
VersionInfoDescription=Instalador do Stapes

; Só para este usuário: em %LOCALAPPDATA%\Programs, sem administrador.
PrivilegesRequired=lowest
DefaultDirName={autopf}\Stapes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; O Windows só ouve um programa separado dos outros de um jeito confiável a partir do 11 (ADR 0016).
MinVersion=10.0.22000

; Uma tela, um botão. Quem quiser outra pasta usa /DIR= na linha de comando.
DisableWelcomePage=no
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes

; As cores e os desenhos do app, no tema claro ou escuro do Windows (installer/art.py).
WizardStyle=modern dynamic windows11 includetitlebar hidebevels
WizardResizable=no
WizardBackColor=#f2f2ee
WizardBackColorDynamicDark=#1a1d20
WizardImageFile=images\painel-*.png
WizardImageFileDynamicDark=images\painel-*.png
WizardImageBackColor=#131517
WizardImageBackColorDynamicDark=#131517
WizardSmallImageFile=images\icone-*.png
WizardSmallImageFileDynamicDark=images\icone-*.png
SetupIconFile=..\apps\ui\src-tauri\icons\icon.ico
UninstallDisplayIcon={app}\{#Engine}

Compression=lzma2/ultra64
SolidCompression=yes
SetupLogging=yes
OutputDir=..\target\installer
OutputBaseFilename=Stapes-{#Version}-setup

[Languages]
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Messages]
; A tradução do Inno é mais formal e mais longa que o app.
SetupWindowTitle=Instalar o %1
WelcomeLabel1=Instalar o Stapes
WelcomeLabel2=Ele baixa os jogos altos demais antes do primeiro som, só com o mixer de volume do Windows.%n%nFica ao lado do relógio e abre com o Windows. Dá para mudar isso nos Ajustes.
WinVersionTooLowError=O Stapes precisa do Windows 11.
ExitSetupTitle=Sair do instalador
ExitSetupMessage=O Stapes ainda não foi instalado. Sair mesmo assim?
WizardPreparing=Falta fechar o Stapes
PreparingDesc=Nada foi trocado ainda.
CannotContinue=Depois, clique em Voltar para tentar de novo.
WizardInstalling=Instalando
InstallingLabel=Isso leva poucos segundos.
StatusExtractFiles=Copiando os arquivos...
StatusCreateIcons=Criando os atalhos...
StatusRunProgram=Terminando...
ButtonStopDownload=&Parar de baixar
FinishedHeadingLabel=O Stapes está pronto
FinishedLabel=Ele fica ao lado do relógio e já cuida do próximo jogo que você abrir.
FinishedLabelNoIcons=Ele fica ao lado do relógio e já cuida do próximo jogo que você abrir.
ClickNext=
ClickFinish=
UninstallAppTitle=Desinstalar o Stapes
UninstallAppFullTitle=Desinstalar o %1
ConfirmUninstall=Remover o %1 deste computador? Os jogos abertos voltam ao volume de antes.
WizardUninstalling=Desinstalando
UninstallStatusLabel=Isso leva poucos segundos.
StatusUninstalling=Apagando os arquivos...
UninstalledAll=O %1 foi removido.%n%nO Windows guarda o último volume de cada jogo. Se algum abrir baixo demais, aumente-o no mixer de volume do Windows enquanto ele toca.

[CustomMessages]
DesktopShortcut=Criar um atalho na área de trabalho
OpenNow=Abrir o Stapes
UpdateTitle=Atualizar o Stapes
UpdateAbout=Esta é a versão {#Version}.%n%nOs volumes medidos e os seus ajustes continuam como estão. Se um jogo estiver aberto, ele volta ao volume original por um instante.
UpdateButton=&Atualizar
ClosingTitle=Fechando o Stapes
ClosingAbout=Antes de sair, ele devolve o volume dos jogos abertos.
StillOpen=Ele continua aberto. Saia pelo ícone do Stapes, ao lado do relógio.
WebViewTitle=Baixando o WebView2
WebViewAbout=É a peça da Microsoft que mostra as janelas do Stapes, e falta neste computador.
WebViewInstalling=Instalando o WebView2, da Microsoft...
WebViewFailed=Não deu para baixar o WebView2, da Microsoft, que mostra as janelas do Stapes. Confira a internet e tente de novo.
ForgetTitle=Apagar também os seus volumes?
ForgetAbout=São os volumes que o Stapes mediu e os seus ajustes. Guardados, eles voltam a valer se você instalar de novo.
Keep=Guardar
Forget=Apagar

[Files]
; Só o título do instalador usa esta fonte, a mesma dos títulos do app. Ela não é instalada no Windows.
Source: "fonts\archivo-title.ttf"; Flags: dontcopy
Source: "{#Programs}\{#Engine}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Programs}\{#Interface}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "{#Licenses}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
; O mesmo AppUserModelID da interface: fixar a janela na barra de tarefas fixa este atalho, que abre o Stapes inteiro.
Name: "{autoprograms}\Stapes"; Filename: "{app}\{#Engine}"; AppUserModelID: "app.stapes.desktop"
Name: "{autodesktop}\Stapes"; Filename: "{app}\{#Engine}"; AppUserModelID: "app.stapes.desktop"; Check: WantsDesktopShortcut

[InstallDelete]
Type: files; Name: "{autodesktop}\Stapes.lnk"; Check: not WantsDesktopShortcut

[Registry]
; O próprio Stapes cria a primeira, para abrir com o Windows, e o Windows cria a segunda, com o que o jogador escolheu
; no Gerenciador de Tarefas. Aqui elas só são apagadas, na desinstalação.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "Stapes"; Flags: dontcreatekey uninsdeletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"; ValueName: "Stapes"; Flags: dontcreatekey uninsdeletevalue

[Run]
Filename: "{tmp}\{#WebViewSetup}"; Parameters: "/silent /install"; StatusMsg: "{cm:WebViewInstalling}"; Check: not HasWebView2
Filename: "{app}\{#Engine}"; Description: "{cm:OpenNow}"; Flags: nowait postinstall skipifsilent
; Uma atualização silenciosa deixa o Stapes como estava.
Filename: "{app}\{#Engine}"; Parameters: "--background"; Flags: nowait skipifnotsilent; Check: WasOpen

[Code]
const
  { Existem enquanto o motor e a interface estão abertos (main.rs e o tauri-plugin-single-instance). }
  OpenMutexes = 'Local\StapesEngine,app.stapes.desktop-sim';
  { A janela invisível do ícone da bandeja: fechá-la é o mesmo que "Sair" (stapes-win/src/tray.rs). }
  TrayWindow = 'StapesTrayWindow';
  WM_CLOSE = $0010;
  { Ao sair, o Stapes leva alguns segundos para trazer os jogos de volta ao volume original. }
  LeavesInMs = 20000;
  LookEveryMs = 50;

  WebViewClient = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  WebViewUrl = 'https://go.microsoft.com/fwlink/p/?LinkId=2124703';

  { A fonte dos títulos, só para este programa (FR_PRIVATE). }
  TitleFontFile = 'archivo-title.ttf';
  TitleFont = 'Archivo Stapes';
  FR_PRIVATE = $10;

  { A barra de progresso são as luzes do medidor do app, deitadas. }
  LightCount = 30;

type
  TLights = array of TBitmapImage;

var
  DesktopShortcut: TNewCheckBox;
  CopyLights, ClosingLights: TLights;
  ClosingPage: TOutputProgressWizardPage;
  WebViewPage: TDownloadWizardPage;
  StapesWasOpen: Boolean;

function AddFontResourceEx(FileName: String; Flags, Reserved: DWORD): Integer;
external 'AddFontResourceExW@gdi32.dll stdcall';

function WantsDesktopShortcut: Boolean;
begin
  Result := DesktopShortcut.Checked;
end;

function WasOpen: Boolean;
begin
  Result := StapesWasOpen;
end;

function StapesIsOpen: Boolean;
begin
  Result := CheckForMutexes(OpenMutexes);
end;

{ Pede ao Stapes para sair e espera um pouco. Quem chama repete enquanto ele estiver aberto: um que acabou de abrir
  ainda não tem a janela que recebe o pedido, e pedir de novo não muda nada. }
procedure AskToLeave;
var
  Tray: HWND;
begin
  Tray := FindWindowByClassName(TrayWindow);
  if Tray <> 0 then
    PostMessage(Tray, WM_CLOSE, 0, 0);
  Sleep(LookEveryMs);
end;

function HasWebView2In(const Root: Integer; const Key: String): Boolean;
var
  Version: String;
begin
  Result := RegQueryStringValue(Root, Key, 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0');
end;

{ O Windows 11 já vem com ele. Falta só se alguém o tirou. }
function HasWebView2: Boolean;
begin
  Result := HasWebView2In(HKLM32, 'SOFTWARE\' + WebViewClient) or HasWebView2In(HKCU, 'Software\' + WebViewClient);
end;

function DownloadWebView2: Boolean;
begin
  WebViewPage.Clear;
  WebViewPage.Add(WebViewUrl, '{#WebViewSetup}', '');
  WebViewPage.Show;
  try
    try
      WebViewPage.Download;
      Result := True;
    except
      Log(GetExceptionMessage);
      Result := False;
      if not WebViewPage.AbortedByUser then
        SuppressibleMsgBox(CustomMessage('WebViewFailed'), mbError, MB_OK, IDOK);
    end;
  finally
    WebViewPage.Hide;
  end;
end;

function IsUpdate: Boolean;
begin
  Result := WizardForm.PrevAppDir <> '';
end;

{ Todas as telas têm o desenho à esquerda, e o texto se alinha a ele (installer/art.py): o título com a marca, o
  resto com a primeira luz. }
procedure AlignToPicture(const Title, About: TNewStaticText);
begin
  Title.Font.Name := TitleFont;
  Title.Font.Style := [];
  Title.Font.Size := 20;
  Title.Left := WizardForm.WelcomeLabel2.Left;
  Title.Top := ScaleY(42);
  Title.Width := WizardForm.WelcomeLabel2.Width;
  Title.Height := ScaleY(40);
  About.Font.Size := 10;
  About.Left := Title.Left;
  About.Top := ScaleY(105);
  About.Width := Title.Width;
end;

{ A escolha de cada ponta fica junto da última luz. }
procedure PutChoiceBelow(const About: TNewStaticText; const Choice: TWinControl);
begin
  Choice.Left := About.Left;
  Choice.Top := ScaleY(341);
  Choice.Width := About.Width;
  Choice.Height := ScaleY(22);
  About.Height := Choice.Top - About.Top - ScaleY(8);
end;

function NewLights(const Page: TWinControl): TLights;
var
  Index: Integer;
begin
  SetArrayLength(Result, LightCount);
  for Index := 0 to LightCount - 1 do
  begin
    Result[Index] := TBitmapImage.Create(WizardForm);
    Result[Index].Parent := Page;
    Result[Index].SetBounds(ScaleX(12 * Index), ScaleY(26), ScaleX(9), ScaleY(14));
  end;
end;

{ Acende as luzes de First a Last e apaga as outras. }
procedure LightUp(const Lights: TLights; const First, Last: Integer);
var
  Index: Integer;
  Color: String;
begin
  for Index := 0 to LightCount - 1 do
  begin
    if (Index >= First) and (Index <= Last) then
      Color := '#f5c02e'
    else if IsDarkInstallMode then
      Color := '#2a2f33'
    else
      Color := '#d9d9d2';
    Lights[Index].BackColor := StrToColor(Color);
  end;
end;

{ As telas do meio não têm desenho no Inno: aqui elas ganham o mesmo, no mesmo lugar, e só o texto muda. }
procedure BringPictureToInnerPages;
var
  Picture: TBitmapImage;
begin
  Picture := TBitmapImage.Create(WizardForm);
  Picture.Parent := WizardForm.InnerPage;
  Picture.SetBounds(WizardForm.WizardBitmapImage.Left, WizardForm.WizardBitmapImage.Top,
    WizardForm.WizardBitmapImage.Width, WizardForm.WizardBitmapImage.Height);
  Picture.Stretch := True;
  Picture.PngImage := WizardForm.WizardBitmapImage.PngImage;

  WizardForm.MainPanel.Visible := False;
  WizardForm.PageNameLabel.Parent := WizardForm.InnerPage;
  WizardForm.PageDescriptionLabel.Parent := WizardForm.InnerPage;
  AlignToPicture(WizardForm.PageNameLabel, WizardForm.PageDescriptionLabel);
  WizardForm.PageDescriptionLabel.Height := ScaleY(40);
  WizardForm.InnerNotebook.SetBounds(WizardForm.PageNameLabel.Left, ScaleY(160), WizardForm.PageNameLabel.Width,
    ScaleY(200));

  WizardForm.StatusLabel.SetBounds(0, 0, WizardForm.InnerNotebook.Width, WizardForm.StatusLabel.Height);
  WizardForm.FilenameLabel.Visible := False;
  WizardForm.ProgressGauge.Visible := False;
  CopyLights := NewLights(WizardForm.InstallingPage);
  LightUp(CopyLights, 0, -1);

  ClosingPage := CreateOutputProgressPage(CustomMessage('ClosingTitle'), CustomMessage('ClosingAbout'));
  ClosingLights := NewLights(ClosingPage.Surface);
end;

procedure InitializeWizard;
begin
  ExtractTemporaryFile(TitleFontFile);
  AddFontResourceEx(ExpandConstant('{tmp}\') + TitleFontFile, FR_PRIVATE, 0);

  DesktopShortcut := TNewCheckBox.Create(WizardForm);
  DesktopShortcut.Parent := WizardForm.WelcomePage;
  DesktopShortcut.Caption := CustomMessage('DesktopShortcut');
  DesktopShortcut.Checked := FileExists(ExpandConstant('{autodesktop}\Stapes.lnk'));
  AlignToPicture(WizardForm.WelcomeLabel1, WizardForm.WelcomeLabel2);
  PutChoiceBelow(WizardForm.WelcomeLabel2, DesktopShortcut);
  BringPictureToInnerPages;

  if IsUpdate then
  begin
    WizardForm.WelcomeLabel1.Caption := CustomMessage('UpdateTitle');
    WizardForm.WelcomeLabel2.Caption := CustomMessage('UpdateAbout');
  end;

  WebViewPage := CreateDownloadPage(CustomMessage('WebViewTitle'), CustomMessage('WebViewAbout'), nil);
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpWelcome then
  begin
    if IsUpdate then
      WizardForm.NextButton.Caption := CustomMessage('UpdateButton')
    else
      WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
    WizardForm.ActiveControl := WizardForm.NextButton;
  end;
  { O Inno arruma a última tela de novo ao chegar nela. }
  if CurPageID = wpFinished then
  begin
    AlignToPicture(WizardForm.FinishedHeadingLabel, WizardForm.FinishedLabel);
    PutChoiceBelow(WizardForm.FinishedLabel, WizardForm.RunList);
    { A lista começa com uma folga, e o último botão fica no canto, onde estava o "Cancelar". }
    WizardForm.RunList.Left := WizardForm.RunList.Left - ScaleX(4);
    WizardForm.NextButton.Left := WizardForm.CancelButton.Left;
  end;
end;

procedure CurInstallProgressChanged(CurProgress, MaxProgress: Integer);
begin
  LightUp(CopyLights, 0, CurProgress div (MaxProgress div LightCount + 1));
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := (CurPageID <> wpWelcome) or HasWebView2 or DownloadWebView2;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Waited: Integer;
begin
  StapesWasOpen := StapesIsOpen;
  if not StapesWasOpen then
    Exit;

  ClosingPage.Show;
  try
    Waited := 0;
    while StapesIsOpen and (Waited < LeavesInMs) do
    begin
      { Três luzes que correm: quanto falta depende dos jogos abertos. }
      LightUp(ClosingLights, Waited div LookEveryMs mod LightCount, Waited div LookEveryMs mod LightCount + 2);
      { Sem máximo, a página esconde a barra do Windows e só atualiza a tela. }
      ClosingPage.SetProgress(0, 0);
      AskToLeave;
      Waited := Waited + LookEveryMs;
    end;
  finally
    ClosingPage.Hide;
  end;
  if StapesIsOpen then
    Result := CustomMessage('StillOpen');
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Data, WebViewData: String;
  Waited: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    Waited := 0;
    while StapesIsOpen and (Waited < LeavesInMs) do
    begin
      AskToLeave;
      Waited := Waited + LookEveryMs;
    end;
  end;
  if (CurUninstallStep <> usPostUninstall) or UninstallSilent then
    Exit;

  Data := ExpandConstant('{localappdata}\Stapes');
  WebViewData := ExpandConstant('{localappdata}\app.stapes.desktop');
  if DirExists(Data) and (TaskDialogMsgBox(CustomMessage('ForgetTitle'), CustomMessage('ForgetAbout'), mbConfirmation,
    MB_YESNO, [CustomMessage('Keep'), CustomMessage('Forget')], 0) = IDNO) then
  begin
    DelTree(Data, True, True, True);
    DelTree(WebViewData, True, True, True);
  end;
end;
