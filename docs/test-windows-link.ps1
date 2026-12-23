# Test only the installer URI handler without building/installing a production payload.
# The Rust tests use PID-specific test schemes and never register tonebox: or spotify:.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$setup = Get-Content -Raw -LiteralPath (Join-Path $root 'installer/src/setup.rs')
$win = [regex]::Match($setup,'(?ms)^#\[allow\(non_snake_case\)\]\r?\nmod win \{.*?^\}\r?\n')
$wide = [regex]::Match($setup,'(?ms)^pub fn wide\(s: &str\) -> Vec<u16> \{.*?^\}\r?\n')
if (!$win.Success -or !$wide.Success) { throw 'Cannot locate the unmodified installer platform declarations.' }
$module = (Resolve-Path -LiteralPath (Join-Path $root 'installer/src/protocol.rs')).Path.Replace('\','/')
$temp = New-Item -ItemType Directory -Path (Join-Path ([System.IO.Path]::GetTempPath()) ('tonebox-installer-qa-' + [guid]::NewGuid().ToString('N')))
$code = Join-Path $temp.FullName 'native_fixture.rs'
$exe = Join-Path $temp.FullName 'native_fixture.exe'
try {
    [System.IO.File]::WriteAllText($code, "#![allow(dead_code)]" + [Environment]::NewLine + $win.Value + $wide.Value + [Environment]::NewLine + '#[path=r"' + $module + '"] mod protocol;')
    & rustc --edition 2024 --test -C debuginfo=0 $code -o $exe
    if ($LASTEXITCODE -ne 0) {throw 'Protocol fixture did not compile.'}
    & $exe --test-threads=1
    if ($LASTEXITCODE -ne 0) {throw 'A Windows URI handler test failed.'}
} finally {
    # Never recursively clean temp or guess a user path; only remove files in the newly created fixture.
    foreach ($name in @('native_fixture.rs','native_fixture.exe','native_fixture.pdb')) {
        $p=Join-Path $temp.FullName $name
        if(Test-Path -LiteralPath $p -PathType Leaf){ Remove-Item -LiteralPath $p }
    }
    if(@(Get-ChildItem -LiteralPath $temp.FullName -Force).Count -eq 0){Remove-Item -LiteralPath $temp.FullName}
}
