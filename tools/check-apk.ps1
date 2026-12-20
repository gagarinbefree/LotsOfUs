# Inspect the universal debug Apk without extracting device code.
# Print each verified ABI and throw on missing engines, mismatched ELF targets or missing FRB symbols.
param([string]$Apk = (Join-Path $PSScriptRoot '../client/build/app/outputs/flutter-apk/app-debug.apk'))
$ErrorActionPreference = 'Stop'
$targets = @{
    'arm64-v8a' = @(2, 183)
    'armeabi-v7a' = @(1, 40)
    'x86_64' = @(2, 62)
}
$archive = [IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $Apk).Path)
try {
    foreach ($abi in $targets.Keys) {
        $entry = $archive.GetEntry("lib/$abi/liblotsofus_bridge.so")
        if (!$entry -or !$archive.GetEntry("lib/$abi/libflutter.so")) {
            throw "Missing Flutter or Rust library for $abi"
        }
        $stream = $entry.Open()
        $buffer = [IO.MemoryStream]::new()
        try {
            $stream.CopyTo($buffer)
            $bytes = $buffer.ToArray()
        } finally {
            $buffer.Dispose()
            $stream.Dispose()
        }
        if ($bytes.Length -lt 20 -or [BitConverter]::ToString($bytes, 0, 4) -ne '7F-45-4C-46' -or
            $bytes[4] -ne $targets[$abi][0] -or $bytes[5] -ne 1 -or
            [BitConverter]::ToUInt16($bytes, 18) -ne $targets[$abi][1]) {
            throw "Incorrect ELF architecture for $abi"
        }
        $image = [Text.Encoding]::ASCII.GetString($bytes)
        foreach ($symbol in 'frb_get_rust_content_hash','frb_pde_ffi_dispatcher_primary','frb_pde_ffi_dispatcher_sync',
            'Java_io_crates_keyring_Keyring_00024Companion_initializeNdkContext') {
            if (!$image.Contains($symbol)) { throw "Missing $symbol for $abi" }
        }
        Write-Output "$abi verified ($($bytes.Length) bytes)"
    }
} finally {
    $archive.Dispose()
}
