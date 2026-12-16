# Project Re:Code - instalador de herramientas de compilacion (Windows 10/11)
#
# Descarga e instala con winget todo lo necesario para compilar el port desde el codigo:
#   Git, Python 3.12 (+ Pillow, NumPy), CMake, Ninja, MinGW-w64 UCRT (GCC 64-bit),
#   Rustup (toolchain stable + target x86_64-pc-windows-gnu).
# Ver docs/build-guide.md para los pasos de compilacion posteriores.
#
# Uso:  powershell -NoProfile -ExecutionPolicy Bypass -File tools\build-helpers\setup_build_env.ps1
#       (el lanzador lo ejecuta desde Herramientas -> "Descargar e instalar herramientas")

$ErrorActionPreference = "Continue"
$Host.UI.RawUI.WindowTitle = "Project Re:Code - Instalador de herramientas de compilacion"

function Write-Step($text) { Write-Host ""; Write-Host "==> $text" -ForegroundColor Cyan }
function Write-Ok($text)   { Write-Host "    [OK] $text" -ForegroundColor Green }
function Write-Warn2($text){ Write-Host "    [!]  $text" -ForegroundColor Yellow }

function Refresh-Path {
    $machine = [Environment]::GetEnvironmentVariable("Path", "Machine")
    $user    = [Environment]::GetEnvironmentVariable("Path", "User")
    $env:Path = "$machine;$user;$env:USERPROFILE\.cargo\bin"
}

function Test-Command($name) { return [bool](Get-Command $name -ErrorAction SilentlyContinue) }

$failed = @()

Write-Host "Project Re:Code - herramientas de compilacion" -ForegroundColor White
Write-Host "Se instalaran solo los componentes que falten. Puede tardar varios minutos." -ForegroundColor Gray

# ---------------------------------------------------------------- winget
Write-Step "Comprobando winget (Instalador de aplicaciones de Microsoft)"
if (-not (Test-Command "winget")) {
    Write-Warn2 "winget no esta disponible. Instala 'Instalador de aplicaciones' desde Microsoft Store:"
    Write-Warn2 "https://apps.microsoft.com/detail/9NBLGGH4NNS1  y vuelve a ejecutar este script."
    Start-Process "https://apps.microsoft.com/detail/9NBLGGH4NNS1"
    Read-Host "Pulsa Enter para salir"
    exit 2
}
Write-Ok "winget disponible"

# ---------------------------------------------------------------- paquetes
# (id winget, comando que demuestra que ya esta instalado, nombre)
$packages = @(
    @{ Id = "Git.Git";                           Cmd = "git";    Name = "Git" },
    @{ Id = "Python.Python.3.12";                Cmd = "python"; Name = "Python 3.12" },
    @{ Id = "Kitware.CMake";                     Cmd = "cmake";  Name = "CMake" },
    @{ Id = "Ninja-build.Ninja";                 Cmd = "ninja";  Name = "Ninja" },
    @{ Id = "BrechtSanders.WinLibs.POSIX.UCRT";  Cmd = "gcc";    Name = "MinGW-w64 UCRT (GCC)" },
    @{ Id = "Rustlang.Rustup";                   Cmd = "rustup"; Name = "Rustup" }
)

foreach ($p in $packages) {
    Write-Step "$($p.Name)"
    Refresh-Path
    $present = Test-Command $p.Cmd
    if ($p.Cmd -eq "python" -and $present) {
        # the Microsoft Store alias "python.exe" opens the Store instead of running Python
        $v = & python --version 2>&1
        if ("$v" -notmatch "Python 3\.(1[0-9])") { $present = $false }
    }
    if ($present) { Write-Ok "ya instalado"; continue }
    winget install --id $p.Id -e --silent --accept-package-agreements --accept-source-agreements --disable-interactivity
    Refresh-Path
    if (Test-Command $p.Cmd) { Write-Ok "instalado" }
    else {
        Write-Warn2 "no aparece en el PATH todavia (puede requerir abrir una consola nueva)"
        if ($LASTEXITCODE -ne 0 -and $LASTEXITCODE -ne -1978335189) { $failed += $p.Name }
    }
}

# ---------------------------------------------------------------- Rust toolchain
Write-Step "Toolchain de Rust (stable + x86_64-pc-windows-gnu)"
Refresh-Path
if (Test-Command "rustup") {
    rustup toolchain install stable --profile minimal --component rustfmt clippy
    rustup target add x86_64-pc-windows-gnu
    rustup default stable
    Write-Ok "rustc $((rustc --version) 2>&1)"
} else {
    Write-Warn2 "rustup no disponible en esta consola; abre una nueva y ejecuta: rustup target add x86_64-pc-windows-gnu"
    $failed += "Rust toolchain"
}

# ---------------------------------------------------------------- Python deps
Write-Step "Paquetes de Python (Pillow, NumPy) para las herramientas de traduccion y mods"
Refresh-Path
if (Test-Command "python") {
    python -m pip install --upgrade pip --quiet
    python -m pip install --upgrade pillow numpy --quiet
    if ($LASTEXITCODE -eq 0) { Write-Ok "pillow + numpy" } else { $failed += "pip (pillow/numpy)" }
} else {
    $failed += "Python (pip)"
}

# ---------------------------------------------------------------- resumen
Write-Step "Resumen"
foreach ($t in @("git", "python", "cmake", "ninja", "gcc", "rustc", "cargo")) {
    if (Test-Command $t) {
        $ver = (& $t --version 2>&1 | Select-Object -First 1)
        Write-Ok ("{0,-7} {1}" -f $t, $ver)
    } else {
        Write-Warn2 ("{0,-7} no encontrado en esta consola" -f $t)
    }
}

Write-Host ""
if ($failed.Count -eq 0) {
    Write-Host "Listo. Abre una consola NUEVA (para recargar el PATH) en la carpeta del proyecto y sigue docs\build-guide.md:" -ForegroundColor Green
    Write-Host "  python tools\build-helpers\recompile.py      (genera y compila el codigo del juego)" -ForegroundColor Gray
    Write-Host "  python tools\build-helpers\build_all.py      (compila el lanzador)" -ForegroundColor Gray
    Write-Host "  cd extern\runtime-engine\zakuro-src; cargo build --release --bin zakuro   (runtime)" -ForegroundColor Gray
    $code = 0
} else {
    Write-Host ("Termino con problemas en: " + ($failed -join ", ")) -ForegroundColor Yellow
    Write-Host "Vuelve a ejecutar el script tras abrir una consola nueva; los componentes ya instalados se saltan." -ForegroundColor Yellow
    $code = 1
}
Read-Host "Pulsa Enter para cerrar"
exit $code
