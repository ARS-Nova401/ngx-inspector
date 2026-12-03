# Read the image without mapping or executing it. Keep writes and replacement
# excluded while checking Authenticode, version resources and exported names.
$ErrorActionPreference = 'Stop'
$p = $env:NGX_VERIFY_DEBUG_LIBRARY
$f = [IO.File]::Open($p, 'Open', 'Read', 'Read')
try {
    if ($f.Length -lt 1024 -or $f.Length -gt 33554432) { throw 'Identity check 7 failed' }
    if (([IO.File]::GetAttributes($p) -band [IO.FileAttributes]::ReparsePoint) -ne 0) { throw 'Identity check 8 failed' }
    $v = [Diagnostics.FileVersionInfo]::GetVersionInfo($p)
    if ($v.OriginalFilename -ne 'dbghelp.dll' -or $v.CompanyName -ne 'Microsoft Corporation' -or $v.FileMajorPart -lt 1) { throw 'Identity check 10 failed' }
    $sig = Microsoft.PowerShell.Security\Get-AuthenticodeSignature -LiteralPath $p
    if ($sig.Status -ne 'Valid' -or !$sig.SignerCertificate) { throw 'Identity check 12 failed' }
    $cert = $sig.SignerCertificate
    if ($cert.GetNameInfo('SimpleName',$false) -notin @('Microsoft Windows','Microsoft Corporation','Microsoft Windows Publisher') -or
        $cert.Subject -notmatch '(?:^|,\s*)O=Microsoft Corporation(?:,|$)') { throw 'Identity check 15 failed' }
    $chain = New-Object System.Security.Cryptography.X509Certificates.X509Chain
    $chain.ChainPolicy.RevocationMode = 'NoCheck' # Secondary root inspection after Windows Authenticode trust validation.
    if ($cert.NotAfter -lt [DateTime]::Now) { $chain.ChainPolicy.VerificationTime = $cert.NotAfter.AddDays(-1) }
    if (!$chain.Build($cert)) { throw 'Identity check 19 failed' }
    if ($chain.ChainElements[$chain.ChainElements.Count - 1].Certificate.GetNameInfo('SimpleName',$false) -notlike 'Microsoft*Root*') { throw 'Identity check 20 failed' }

    $r = New-Object IO.BinaryReader($f)
    function U16([long]$pos) { $f.Position=$pos; $r.ReadUInt16() }
    function U32([long]$pos) { $f.Position=$pos; $r.ReadUInt32() }
    $nt = U32 60
    if ((U16 0) -ne 0x5a4d -or (U32 $nt) -ne 0x4550 -or (U16 ($nt+4)) -ne 0x8664 -or (U16 ($nt+24)) -ne 0x20b) { throw 'Identity check 26 failed' }
    $count = U16 ($nt+6)
    if ($count -gt 96) { throw 'Identity check 28 failed' }
    $sections = $nt+24+(U16 ($nt+20))
    function Offset([long]$rva, [long]$size) {
        for($j=0;$j -lt $count;$j++) {
            $sh=$sections+40*$j
            $delta=$rva-(U32 ($sh+12))
            if ($delta -ge 0 -and $delta+$size -le (U32 ($sh+16))) {
                $pos=(U32 ($sh+20))+$delta
                if ($pos+$size -le $f.Length) { return $pos }
            }
        }
        throw 'Invalid PE export range'
    }
    $ed=Offset (U32 ($nt+24+112)) 40
    $n=U32 ($ed+24)
    if ($n -eq 0 -or $n -gt 8192) {throw 'Identity check 43 failed'}
    $names=Offset (U32 ($ed+32)) (4*$n)
    $wanted=@('SymInitialize','SymCleanup','SymFromAddr','StackWalk64','MiniDumpWriteDump')
    for ($i=0;$i -lt $n -and $wanted.Count -gt 0;$i++) {
        $at=Offset (U32 ($names+4*$i)) 1
        $f.Position=$at
        $name=[Text.Encoding]::ASCII.GetString($r.ReadBytes(96)).Split([char]0)[0]
        $wanted=@($wanted | Where-Object {$_ -cne $name})
    }
    if ($wanted.Count) {throw 'Identity check 52 failed'}
    exit 0
} finally { $f.Dispose() }
