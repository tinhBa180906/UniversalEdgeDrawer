$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot

function Invoke-Gate {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Name,
        [Parameter(Mandatory = $true)]
        [scriptblock]$Action
    )

    Write-Host ">>> [RUN] $Name" -ForegroundColor Cyan
    & $Action
    if ($LASTEXITCODE -ne 0) {
        Write-Host "!!! [FAIL] $Name (exit code $LASTEXITCODE)" -ForegroundColor Red
        exit $LASTEXITCODE
    }
    Write-Host "+++ [PASS] $Name" -ForegroundColor Green
}

Write-Host "========================================" -ForegroundColor DarkCyan
Write-Host " Universal Edge Drawer - Verification" -ForegroundColor DarkCyan
Write-Host " Repo: $RepoRoot" -ForegroundColor DarkCyan
Write-Host "========================================" -ForegroundColor DarkCyan

# -----------------------------------------------------------------------------
# 1. Frontend Check
# -----------------------------------------------------------------------------
$PackageJsonPath = Join-Path $RepoRoot "package.json"
if (-not (Test-Path $PackageJsonPath)) {
    Write-Host "[SKIP] Frontend Check: package.json not found." -ForegroundColor Yellow
} else {
    $Pkg = Get-Content -Path $PackageJsonPath -Raw | ConvertFrom-Json

    $HasTypeScript = $false
    if ($Pkg.dependencies -and ($Pkg.dependencies.PSObject.Properties.Name -contains "typescript")) {
        $HasTypeScript = $true
    }
    if ($Pkg.devDependencies -and ($Pkg.devDependencies.PSObject.Properties.Name -contains "typescript")) {
        $HasTypeScript = $true
    }

    $HasVitest = $false
    if ($Pkg.dependencies -and ($Pkg.dependencies.PSObject.Properties.Name -contains "vitest")) {
        $HasVitest = $true
    }
    if ($Pkg.devDependencies -and ($Pkg.devDependencies.PSObject.Properties.Name -contains "vitest")) {
        $HasVitest = $true
    }

    $Scripts = $Pkg.scripts
    $ScriptNames = @()
    if ($Scripts) {
        $ScriptNames = $Scripts.PSObject.Properties.Name
    }

    Push-Location $RepoRoot
    try {
        if ($HasTypeScript) {
            Invoke-Gate -Name "Frontend TypeScript (npx tsc --noEmit)" -Action {
                npx tsc --noEmit
            }
        } else {
            Write-Host "[SKIP] Frontend TypeScript: typescript not in dependencies/devDependencies." -ForegroundColor Yellow
        }

        if ($ScriptNames -contains "lint") {
            Invoke-Gate -Name "Frontend Lint (npm run lint)" -Action {
                npm run lint
            }
        } else {
            Write-Host "[SKIP] Frontend Lint: no 'lint' script in package.json." -ForegroundColor Yellow
        }

        if ($ScriptNames -contains "test") {
            $TestScriptValue = [string]$Scripts.test
            if ($HasVitest -or ($TestScriptValue -match "(?i)vitest")) {
                Invoke-Gate -Name "Frontend Test (npm test -- --run)" -Action {
                    npm test -- --run
                }
            } else {
                Invoke-Gate -Name "Frontend Test (npm test)" -Action {
                    npm test
                }
            }
        } else {
            Write-Host "[SKIP] Frontend Test: no 'test' script in package.json." -ForegroundColor Yellow
        }

        if ($ScriptNames -contains "build") {
            Invoke-Gate -Name "Frontend Build (npm run build)" -Action {
                npm run build
            }
        } else {
            Write-Host "[SKIP] Frontend Build: no 'build' script in package.json." -ForegroundColor Yellow
        }
    } finally {
        Pop-Location
    }
}

# -----------------------------------------------------------------------------
# 2. Rust / Tauri Check
# -----------------------------------------------------------------------------
$TauriCargoPath = Join-Path $RepoRoot "src-tauri\Cargo.toml"
$RootCargoPath = Join-Path $RepoRoot "Cargo.toml"
$CargoDir = $null

if (Test-Path $TauriCargoPath) {
    $CargoDir = Split-Path -Parent $TauriCargoPath
} elseif (Test-Path $RootCargoPath) {
    $CargoDir = Split-Path -Parent $RootCargoPath
}

if (-not $CargoDir) {
    Write-Host "[SKIP] Rust / Tauri Check: Cargo.toml not found (checked src-tauri/Cargo.toml and Cargo.toml)." -ForegroundColor Yellow
} else {
    # Ensure MSVC linker is available in PATH when running from restricted/sandboxed shells
    if (-not (Get-Command link.exe -ErrorAction SilentlyContinue)) {
        $VcVarsCandidates = @(
            "C:\Program Files\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat",
            "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat",
            "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat",
            "C:\Program Files\Microsoft Visual Studio\2022\Professional\VC\Auxiliary\Build\vcvars64.bat",
            "C:\Program Files\Microsoft Visual Studio\2022\Enterprise\VC\Auxiliary\Build\vcvars64.bat"
        )
        foreach ($candidate in $VcVarsCandidates) {
            if (Test-Path $candidate) {
                cmd /c "`"$candidate`" >nul && set" | ForEach-Object {
                    if ($_ -match '^([^=]+)=(.*)$') {
                        [System.Environment]::SetEnvironmentVariable($matches[1], $matches[2], 'Process')
                    }
                }
                break
            }
        }
    }

    Push-Location $CargoDir
    try {
        Invoke-Gate -Name "Rust Clippy (cargo clippy --all-targets -- -D warnings)" -Action {
            cargo clippy --all-targets -- -D warnings
        }
        Invoke-Gate -Name "Rust Tests (cargo test)" -Action {
            cargo test
        }
    } finally {
        Pop-Location
    }
}

Write-Host ""
Write-Host "=== ALL GATES PASSED ===" -ForegroundColor Green
exit 0
