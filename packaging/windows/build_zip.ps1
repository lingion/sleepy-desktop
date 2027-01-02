# desktop-2 Windows portable zip 打包 (CI windows-latest 执行;
# 本机 -DryRun 只验证布局, 不要求 exe 存在)。
# 用法: powershell -File build_zip.ps1 -Exe <release.exe> -OutDir <dir> [-DryRun]
# portable 语义: 单 exe (fonts 内嵌已保证) + LICENSE + README;
# 不写注册表 (file_assoc.reg 片段仅安装器场景使用, zip 跳过注册)。
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$OutDir,
    [switch]$DryRun
)
$ErrorActionPreference = "Stop"
$Here = Split-Path -Parent $MyInvocation.MyCommand.Path
$Repo = Resolve-Path (Join-Path $Here "..\..")
$Stage = Join-Path ([System.IO.Path]::GetTempPath()) ("sleepy-zip-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $Stage | Out-Null

Copy-Item (Join-Path $Repo "LICENSE") (Join-Path $Stage "LICENSE.txt")
@"
Sleepy Desktop (portable)
=========================
Run sleepy-desktop.exe. Fonts are embedded; no runtime install needed.
Portable mode does not register file associations.
To open .sleepy/.sleepybackup/.ics files, use "Open with" and pick the exe,
or apply file_assoc.reg (replace {EXE_PATH} with the full exe path first).
"@ | Set-Content -Path (Join-Path $Stage "README.txt") -Encoding UTF8
Copy-Item (Join-Path $Here "file_assoc.reg") (Join-Path $Stage "file_assoc.reg")

if ($DryRun) {
    New-Item -ItemType File -Path (Join-Path $Stage "sleepy-desktop.exe") | Out-Null
    Write-Output "[dry-run] zip staging layout:"
    Get-ChildItem -Recurse -File $Stage | ForEach-Object { $_.FullName.Substring($Stage.Length + 1) } | Sort-Object
    Remove-Item -Recurse -Force $Stage
    exit 0
}

if (-not (Test-Path $Exe)) { throw "release exe not found: $Exe" }
Copy-Item $Exe (Join-Path $Stage "sleepy-desktop.exe")
New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
$Zip = Join-Path $OutDir "sleepy-desktop-0.1.0-windows-x64-portable.zip"
Compress-Archive -Path (Join-Path $Stage "*") -DestinationPath $Zip -Force
Remove-Item -Recurse -Force $Stage
Write-Output "built: $Zip"
