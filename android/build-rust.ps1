# Builds the emulator library for Android and drops it, plus the NDK's
# libc++_shared.so, into the Gradle jniLibs folders.
#
# Needs the NDK: set ANDROID_NDK_HOME, or ANDROID_HOME / ANDROID_SDK_ROOT and
# the newest NDK under $sdk/ndk is used.
param(
    [string[]]$Targets = @('aarch64-linux-android', 'x86_64-linux-android'),
    [int]$Api = 26
)

$ErrorActionPreference = 'Stop'

function Resolve-Ndk {
    if ($env:ANDROID_NDK_HOME) { return $env:ANDROID_NDK_HOME }
    $sdk = $env:ANDROID_HOME
    if (-not $sdk) { $sdk = $env:ANDROID_SDK_ROOT }
    if (-not $sdk) {
        # Android Studio's default SDK location
        $sdk = if ($env:OS -eq 'Windows_NT') { Join-Path $env:LOCALAPPDATA 'Android\Sdk' } else { Join-Path $HOME 'Android/Sdk' }
    }
    if (-not (Test-Path $sdk)) { throw 'Set ANDROID_NDK_HOME or ANDROID_HOME' }
    $ndks = Join-Path $sdk 'ndk'
    if (-not (Test-Path $ndks)) { throw "No NDK under $ndks" }
    $newest = Get-ChildItem $ndks -Directory | Sort-Object { [version]($_.Name -replace '[^0-9.].*$', '') } -Descending | Select-Object -First 1
    return $newest.FullName
}

$ndk = Resolve-Ndk
$isWindows = $env:OS -eq 'Windows_NT'
$hostTag = if ($isWindows) { 'windows-x86_64' } elseif ($IsLinux) { 'linux-x86_64' } else { 'darwin-x86_64' }
$bin = Join-Path $ndk "toolchains\llvm\prebuilt\$hostTag\bin"
$ext = if ($isWindows) { '.cmd' } else { '' }
$env:PATH = "$bin;$env:PATH"
$lib = Join-Path $ndk "toolchains\llvm\prebuilt\$hostTag\sysroot\usr\lib"

$repo = Split-Path -Parent $PSScriptRoot
$jni = Join-Path $PSScriptRoot 'app\src\main\jniLibs'

foreach ($t in $Targets) {
    $arch = $t.Split('-')[0]
    $clang = Join-Path $bin "$arch-linux-android$Api-clang$ext"
    $clangxx = Join-Path $bin "$arch-linux-android$Api-clang++$ext"
    $ar = Join-Path $bin ('llvm-ar' + $(if ($isWindows) { '.exe' } else { '' }))
    if (-not (Test-Path $clang)) { throw "Missing $clang" }

    $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = $clang
    $env:CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER = $clang
    $env:CC_aarch64_linux_android = $clang
    $env:CXX_aarch64_linux_android = $clangxx
    $env:AR_aarch64_linux_android = $ar
    $env:CC_x86_64_linux_android = $clang
    $env:CXX_x86_64_linux_android = $clangxx
    $env:AR_x86_64_linux_android = $ar

    Push-Location $repo
    try {
        & cargo build --release --target $t -p appemulon-android
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed for $t" }
    } finally {
        Pop-Location
    }

    $abi = if ($arch -eq 'aarch64') { 'arm64-v8a' } else { 'x86_64' }
    $out = Join-Path $jni $abi
    New-Item -ItemType Directory -Force -Path $out | Out-Null
    Copy-Item (Join-Path $repo "target\$t\release\libappemulon.so") (Join-Path $out 'libappemulon.so') -Force
    Copy-Item (Join-Path $lib "$arch-linux-android\libc++_shared.so") (Join-Path $out 'libc++_shared.so') -Force
    Write-Host "built $t -> $out"
}
