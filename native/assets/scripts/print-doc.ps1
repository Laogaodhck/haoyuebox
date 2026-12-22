# Word(.docx/.doc) 直接打印：走本机 Office/WPS 的 COM 接口打印到指定打印机
# 由浩玥工具箱调用：-Src 输入文档 -Printer 打印机名 -Copies 份数
# 退出码：0 成功；4 未安装 Word/WPS；其它为打印失败
param(
  [Parameter(Mandatory = $true)][string]$Src,
  [string]$Printer = '',
  [int]$Copies = 1
)

$ErrorActionPreference = 'Stop'
$app = $null

foreach ($id in @('Word.Application', 'KWPS.Application', 'WPS.Application')) {
  try {
    $app = New-Object -ComObject $id
    break
  } catch {
    $app = $null
  }
}

if ($null -eq $app) {
  [Console]::Error.WriteLine('NO_WORD')
  exit 4
}

try {
  try { $app.Visible = $false } catch { }
  try { $app.DisplayAlerts = 0 } catch { }
  if ($Printer -ne '') { $app.ActivePrinter = $Printer }
  $doc = $app.Documents.Open($Src, $false, $true)
  for ($i = 0; $i -lt [Math]::Max(1, $Copies); $i++) {
    $doc.PrintOut()
  }
  try { $doc.Close([ref]$false) } catch { $doc.Close() }
  Write-Output 'OK'
} finally {
  try { $app.Quit(0) } catch { try { $app.Quit() } catch { } }
  try { [System.Runtime.InteropServices.Marshal]::ReleaseComObject($app) | Out-Null } catch { }
}
