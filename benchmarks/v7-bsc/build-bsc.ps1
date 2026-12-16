# Local Windows x64 research build, never used by QuarkFold release binaries.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$work = Join-Path $root 'artifacts/v7text'
$src = Join-Path $work 'libbsc'
$build = Join-Path $work 'build-msvc'
$out = Join-Path $work 'native'
$sha = '6542faafd0c235975e77e219c77f8227f770fe91'
$url = 'https://github.com/IlyaGrebnov/libbsc.git'
New-Item -ItemType Directory -Force -Path $out | Out-Null
if (!(Test-Path -LiteralPath $src)) {
    git init --quiet $src
    if ($LASTEXITCODE) { throw 'Git initialization failed' }
    git -C $src fetch --no-tags --depth=1 $url $sha
    if ($LASTEXITCODE) { throw 'Pinned source download failed' }
    git -C $src checkout --quiet --detach $sha
    if ($LASTEXITCODE) { throw 'Pinned source checkout failed' }
}
$head = git -C $src rev-parse HEAD
if ($LASTEXITCODE -or $head -ne $sha) { throw 'Unexpected libbsc revision' }
$status = git -C $src status --porcelain --ignored
if ($LASTEXITCODE -or $status) { throw 'Use an unmodified libbsc checkout' }
cmake -S $src -B $build -G 'Visual Studio 17 2022' -A x64 -DBSC_ENABLE_OPENMP=OFF -DBSC_ENABLE_CUDA=OFF -DBSC_ENABLE_NATIVE_COMPILATION=ON -DBSC_BUILD_SHARED_LIB=OFF
if ($LASTEXITCODE) { throw 'CMake configuration failed' }
cmake --build $build --config Release --target libbsc --parallel 4
if ($LASTEXITCODE) { throw 'Static library build failed' }
Copy-Item -LiteralPath (Join-Path $build 'Release/libbsc.lib') -Destination $out
Copy-Item -LiteralPath (Join-Path $src 'LICENSE') -Destination (Join-Path $out 'libbsc-LICENSE.txt')
Copy-Item -LiteralPath (Join-Path $src 'AUTHORS') -Destination (Join-Path $out 'libbsc-AUTHORS.txt')
Copy-Item -LiteralPath (Join-Path $src 'libbsc/bwt/libsais/LICENSE') -Destination (Join-Path $out 'libsais-LICENSE.txt')
Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $out 'libbsc.lib')
