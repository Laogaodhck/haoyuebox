# 浩玥工具箱 Rust 原生版：本地一键打包
#
# 产物：
#   release-rust/haoyue-toolbox.exe              便携版主程序
#   release-rust/haoyue-toolbox-<ver>-portable.zip
#   release-rust/haoyue-toolbox-Setup-<ver>.exe  NSIS 安装包（需本机有 makensis）
#
# 用法：powershell -ExecutionPolicy Bypass -File native\build-release.ps1

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$stage = Join-Path $root 'release-rust'

# 版本号以 workspace Cargo.toml 为准（与 package.json 保持一致）
$cargoToml = Get-Content (Join-Path $PSScriptRoot 'Cargo.toml') -Raw
$version = [regex]::Match($cargoToml, 'version\s*=\s*"([^"]+)"').Groups[1].Value
if (-not $version) { throw '未取到版本号' }
Write-Host "打包版本：$version"

Push-Location $PSScriptRoot
try {
    # Windows PowerShell 5.1 会把原生命令的 stderr（cargo 的 Finished 提示）当错误终止脚本
    $eap = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    cargo build --release -p haoyue-app 2>&1 | ForEach-Object { Write-Host $_ }
    $buildCode = $LASTEXITCODE
    $ErrorActionPreference = $eap
    if ($buildCode -ne 0) { throw 'cargo build 失败' }
} finally {
    Pop-Location
}

if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Path $stage | Out-Null
New-Item -ItemType Directory -Path (Join-Path $stage 'models') | Out-Null
New-Item -ItemType Directory -Path (Join-Path $stage 'bin') | Out-Null

Copy-Item (Join-Path $PSScriptRoot 'target\release\haoyue-toolbox.exe') $stage
Copy-Item (Join-Path $PSScriptRoot '..\assets\icon.ico') $stage -ErrorAction SilentlyContinue
# 压缩包图标关联用的图标资源
Copy-Item (Join-Path $PSScriptRoot 'assets\archive.ico') $stage -ErrorAction SilentlyContinue

# 人像抠图模型（缺失时给出提示，安装包仍可构建）
$model = Join-Path $PSScriptRoot 'assets\models\hivision_modnet.onnx'
if (Test-Path $model) {
    Copy-Item $model (Join-Path $stage 'models')
} else {
    Write-Warning "缺少抠图模型：$model（抠图功能将不可用）"
    Set-Content -Path (Join-Path $stage 'models\说明.txt') -Value '把 hivision_modnet.onnx 放到此目录即可启用 AI 抠图。' -Encoding UTF8
}

# 7-Zip 命令行（沿用 Electron 版随包二进制）
$sevenZip = Join-Path $root 'electron\bin\7z.exe'
if (Test-Path $sevenZip) {
    Copy-Item $sevenZip (Join-Path $stage 'bin')
} else {
    Write-Warning "缺少 7z.exe：$sevenZip（压缩功能将不可用）"
    Set-Content -Path (Join-Path $stage 'bin\说明.txt') -Value '把 7z.exe 放到此目录即可启用压缩工具。' -Encoding UTF8
}

# OCR 引擎（可选，按需分发）
$ocrDir = Join-Path $root 'electron\bin\umi-ocr'
if (Test-Path $ocrDir) {
    Copy-Item $ocrDir (Join-Path $stage 'bin') -Recurse
} else {
    Write-Warning "未找到 OCR 引擎目录：$ocrDir（文字识别将不可用）"
}

$zip = Join-Path $stage "haoyue-toolbox-$version-portable.zip"
Compress-Archive -Path (Join-Path $stage 'haoyue-toolbox.exe'), (Join-Path $stage 'archive.ico'), (Join-Path $stage 'models'), (Join-Path $stage 'bin') -DestinationPath $zip -Force
Write-Host "便携包：$zip"

# 查找 makensis：PATH → 官方安装目录 → electron-builder 缓存（本地曾打包过 Electron 版时已存在）
$makensisPath = $null
$makensisCmd = Get-Command makensis -ErrorAction SilentlyContinue
if ($makensisCmd) { $makensisPath = $makensisCmd.Source }
if (-not $makensisPath) {
    $pf86 = [Environment]::GetFolderPath('ProgramFilesX86')
    $pf = [Environment]::GetFolderPath('ProgramFiles')
    $candidates = @()
    if ($pf86) { $candidates += (Join-Path $pf86 'NSIS\makensis.exe') }
    if ($pf) { $candidates += (Join-Path $pf 'NSIS\makensis.exe') }
    $cache = Join-Path $env:LOCALAPPDATA 'electron-builder\Cache\nsis'
    if (Test-Path $cache) {
        $found = Get-ChildItem $cache -Recurse -Filter 'makensis.exe' -ErrorAction SilentlyContinue |
            Sort-Object FullName -Descending | Select-Object -First 1
        if ($found) { $candidates += $found.FullName }
    }
    foreach ($c in $candidates) {
        if ($c -and (Test-Path $c)) { $makensisPath = $c; break }
    }
}

if ($makensisPath) {
    Write-Host "NSIS：$makensisPath"
    Push-Location (Join-Path $PSScriptRoot 'packaging')
    try {
        $eap = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        & $makensisPath "/DVERSION=$version" 'installer.nsi' 2>&1 | ForEach-Object { Write-Host $_ }
        $nsisCode = $LASTEXITCODE
        $ErrorActionPreference = $eap
        if ($nsisCode -ne 0) { throw 'makensis 失败' }
    } finally {
        Pop-Location
    }
    Write-Host "安装包：$stage\haoyue-toolbox-Setup-$version.exe"
} else {
    Write-Warning '未找到 NSIS（makensis），跳过安装包构建；可 choco install nsis 后重试'
}

Write-Host '打包完成。'
