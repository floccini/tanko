# Instala o que o build gerou e confere o resultado. Só para o CI: mexe no
# perfil do usuário de quem roda.
param([string]$Versao)

$ErrorActionPreference = 'Stop'

if (-not $Versao) {
    $Versao = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages |
        Where-Object name -eq 'tanko' | ForEach-Object version
}

# O GitHub troca o "ō" no nome dos arquivos de uma release.
$pasta = 'target/release/bundle/nsis'
$gerado = @(Get-ChildItem $pasta -Filter '*-setup.exe')
if ($gerado.Count -ne 1) { throw "Esperava um instalador em $pasta, achei $($gerado.Count)" }
$instalador = Join-Path $pasta "Tanko_${Versao}_x64-setup.exe"
Move-Item $gerado[0].FullName $instalador
# A assinatura da atualização só existe na release, e vale para o nome novo.
if (Test-Path "$($gerado[0].FullName).sig") {
    Move-Item "$($gerado[0].FullName).sig" "$instalador.sig"
}

function Instalar {
    $p = Start-Process $instalador -ArgumentList '/S' -Wait -PassThru
    if ($p.ExitCode -ne 0) { throw "O instalador saiu com código $($p.ExitCode)" }
}

Instalar

$registro = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Tankō'
if ($registro.DisplayVersion -ne $Versao) {
    throw "Versão instalada $($registro.DisplayVersion), esperada $Versao"
}
$destino = $registro.InstallLocation.Trim('"')

$programas = @(Get-ChildItem $destino -Recurse -Include *.exe, *.dll | ForEach-Object Name | Sort-Object)
if (($programas -join ' ') -ne 'tanko.exe uninstall.exe') {
    throw "Programas instalados: $($programas -join ', ')"
}

# Um Windows limpo não traz o runtime do Visual C++: ele tem de ir dentro do app.
$app = Join-Path $destino 'tanko.exe'
$texto = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($app))
if ($texto -match '(?i)vcruntime\d+\.dll') { throw "O app depende de $($Matches[0])" }

# Instalar por cima não pode apagar o que o app guardou.
$dados = Join-Path $env:APPDATA 'io.github.floccini.tanko'
New-Item -ItemType Directory -Force $dados | Out-Null
Set-Content (Join-Path $dados 'teste.txt') 'configuração'
Instalar
if (-not (Test-Path (Join-Path $dados 'teste.txt'))) { throw 'A reinstalação apagou os dados do app' }

$processo = Start-Process $app -PassThru
Start-Sleep -Seconds 10
if ($processo.HasExited) { throw "O app fechou sozinho (código $($processo.ExitCode))" }
Stop-Process -Id $processo.Id

Write-Host "Instalador da versão $Versao conferido."
