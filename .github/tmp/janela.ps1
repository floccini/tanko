$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
foreach ($n in 'a', 'b') {
    New-Item -ItemType Directory -Force "fonte-$n" | Out-Null
    foreach ($i in 1, 2) {
        $img = New-Object System.Drawing.Bitmap 600, 800
        $g = [System.Drawing.Graphics]::FromImage($img); $g.Clear('White'); $g.FillRectangle([System.Drawing.Brushes]::Gray, 100, 100, 400, 600)
        $img.Save("$PWD\fonte-$n\$i.jpg", [System.Drawing.Imaging.ImageFormat]::Jpeg); $g.Dispose(); $img.Dispose()
    }
    Compress-Archive "fonte-$n\*" "$n.zip" -Force
    Move-Item "$n.zip" "$n.cbz" -Force
}
function Instalar($pasta) {
    $setup = (Get-ChildItem $pasta -Filter '*-setup.exe' -Recurse)[0].FullName
    $p = Start-Process $setup -ArgumentList '/S' -Wait -PassThru
    if ($p.ExitCode -ne 0) { throw "instalador: $($p.ExitCode)" }
    $r = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Tankō'
    return (Get-ChildItem $r.InstallLocation.Trim('"') -Filter 'tanko.exe')[0].FullName
}
$chave = 'HKLM:\Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments'
New-Item $chave -Force | Out-Null
Set-ItemProperty $chave -Name 'tanko.exe' -Value '--remote-debugging-port=9222'
node .github/tmp/janela.cjs (Instalar 'build-da-main') antes nao
node .github/tmp/janela.cjs (Instalar 'build-corrigido') depois sim
if ($LASTEXITCODE -ne 0) { throw 'o build corrigido falhou' }
