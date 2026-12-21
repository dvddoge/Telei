# Use apenas o runtime redistribuivel x64 do Visual Studio, nunca DLLs do PATH.
$pf = [Environment]::GetFolderPath('ProgramFilesX86')
$vs = & "$pf\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { throw 'Instale as ferramentas C++ x64 do Visual Studio.' }
$crt = Get-ChildItem -Path "$vs\VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT\vcruntime140.dll" |
    Sort-Object { $_.VersionInfo.FileVersionRaw } -Descending | Select-Object -First 1
if (-not $crt) { throw 'Instale os arquivos redistribuiveis x64 do Visual Studio.' }
$crt.FullName
