# Word(.docx/.doc) 转 PDF：走本机 Office/WPS 的 COM 接口另存为 PDF
# 由浩玥工具箱调用：-Src 输入文档 -Out 输出 PDF
# 退出码：0 成功；4 未安装 Word/WPS；其它为转换失败
param(
  [Parameter(Mandatory = $true)][string]$Src,
  [Parameter(Mandatory = $true)][string]$Out
)

$ErrorActionPreference = 'Stop'
$wdFormatPDF = 17
$app = $null
$used = $null

foreach ($id in @('Word.Application', 'KWPS.Application', 'WPS.Application')) {
  try {
    $app = New-Object -ComObject $id
    $used = $id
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
  $doc = $app.Documents.Open($Src, $false, $true)
  $doc.SaveAs([ref]$Out, [ref]$wdFormatPDF)
  try { $doc.Close([ref]$false) } catch { $doc.Close() }
  Write-Output "OK=$used"
} finally {
  try { $app.Quit(0) } catch { try { $app.Quit() } catch { } }
  try { [System.Runtime.InteropServices.Marshal]::ReleaseComObject($app) | Out-Null } catch { }
}

if (-not (Test-Path -LiteralPath $Out)) {
  [Console]::Error.WriteLine('NO_OUTPUT')
  exit 5
}
