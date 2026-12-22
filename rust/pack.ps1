# Packt Clawd.exe mit Anleitung und Lizenzen in eine ZIP-Datei zum Herunterladen:
#
#   cargo build --release
#   .\pack.ps1            ->  target\pack\Clawd-windows-x64.zip (oder -arm64)
#
# Vorher prüft es, was auf einem fremden PC schiefginge: ob Clawd.exe etwas braucht, das dort vielleicht
# fehlt, und ob Symbol und Angaben drin sind.

param([string]$Exe = 'target\release\clawd.exe')

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2
Set-Location $PSScriptRoot

$exe = (Resolve-Path $Exe).Path
$bytes = [IO.File]::ReadAllBytes($exe)

# Für welche Prozessoren? Das steht am Anfang der Datei.
$machine = [BitConverter]::ToUInt16($bytes, [BitConverter]::ToInt32($bytes, 0x3C) + 4)
$arch = switch ($machine) {
    0x8664 { 'x64' }
    0xAA64 { 'arm64' }
    default { throw ('Clawd.exe ist für einen unbekannten Prozessor: 0x{0:X}' -f $machine) }
}

# Die Namen der gebrauchten DLLs stehen als Text in der Datei.
$text = [Text.Encoding]::GetEncoding(28591).GetString($bytes)
$dlls = @([regex]::Matches($text, '(?i)[a-z0-9_-]+\.dll') | ForEach-Object { $_.Value.ToLower() } | Sort-Object -Unique)
Write-Host "DLLs: $($dlls -join ', ')"
if ($dlls -notcontains 'kernel32.dll') { throw 'In Clawd.exe stehen keine DLL-Namen. Die Prüfung taugt so nichts.' }
$extra = @($dlls | Where-Object { $_ -match '^(vcruntime|msvcp|ucrtbase|api-ms-win-crt)' })
if ($extra) { throw "Clawd.exe braucht die Visual C++ Redistributable: $($extra -join ', ')" }

$version = (cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).packages[0].version
$info = (Get-Item $exe).VersionInfo
Write-Host "Angaben: $($info.ProductName) $($info.ProductVersion), $($info.LegalCopyright)"
if ($info.ProductName -ne 'Clawd' -or $info.ProductVersion -ne $version) {
    throw "In Clawd.exe fehlen Name oder Version ($version)."
}
Add-Type -Namespace Clawd -Name Shell -MemberDefinition @'
[DllImport("shell32.dll", CharSet = CharSet.Unicode)]
public static extern uint ExtractIconExW(string file, int index, IntPtr[] large, IntPtr[] small, uint count);
'@
if ([Clawd.Shell]::ExtractIconExW($exe, -1, $null, $null, 0) -lt 1) { throw 'Clawd.exe hat kein Symbol.' }

# Zusammenstellen
$pack = Join-Path $PSScriptRoot 'target\pack'
$name = "Clawd-windows-$arch"
$dir = Join-Path $pack $name
$zip = Join-Path $pack "$name.zip"
foreach ($old in $dir, $zip) { if (Test-Path $old) { Remove-Item $old -Recurse -Force } }
New-Item -ItemType Directory -Force (Join-Path $dir 'Lizenzen\Rust') | Out-Null
Copy-Item $exe (Join-Path $dir 'Clawd.exe')

# Texte so, dass auch ein älterer Editor sie richtig zeigt: Windows-Zeilenenden und UTF-8 mit Kennung.
function Copy-Text($from, $to) {
    $content = [IO.File]::ReadAllText((Join-Path $PSScriptRoot $from)) -replace "`r?`n", "`r`n"
    [IO.File]::WriteAllText((Join-Path $dir $to), $content, (New-Object Text.UTF8Encoding $true))
}
Copy-Text 'LIESMICH.txt' 'LIESMICH.txt'
Copy-Text '..\LICENSE' 'Lizenzen\Clawd.txt'
Copy-Text 'LIZENZEN.txt' 'Lizenzen\Bausteine.txt'

# Die Standardbibliothek von Rust steckt auch in Clawd.exe; ihre Lizenzen liegen jeder Rust-Version bei.
$rust = Join-Path (rustc --print sysroot) 'share\doc\rust'
Copy-Item (Join-Path $rust 'COPYRIGHT-library.html') (Join-Path $dir 'Lizenzen\Rust')
foreach ($license in 'MIT.txt', 'Unicode-3.0.txt') {
    Copy-Item (Join-Path $rust "licenses\$license") (Join-Path $dir 'Lizenzen\Rust')
}

Compress-Archive -Path (Join-Path $dir '*') -DestinationPath $zip
Write-Host ('{0}: {1:N0} KB' -f $zip, ((Get-Item $zip).Length / 1KB))
Get-FileHash $zip -Algorithm SHA256 | ForEach-Object { Write-Host "SHA-256: $($_.Hash.ToLower())" }
