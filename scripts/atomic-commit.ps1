param(
    [Parameter(Mandatory = $true)]
    [string]$Message,

    [Parameter(Mandatory = $true)]
    [string[]]$Files,

    [switch]$SkipVerify,

    [switch]$NoPush
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot

# 1. Validate Conventional Commit message
$CommitPattern = '^(feat|fix|docs|style|refactor|perf|test|build|ci|chore)(\([a-z0-9._-]+\))?!?: .{5,}$'
if ($Message -cnotmatch $CommitPattern) {
    Write-Host "!!! [FAIL] Commit message does not follow Conventional Commits:" -ForegroundColor Red
    Write-Host "    Expected: ^(feat|fix|docs|style|refactor|perf|test|build|ci|chore)(\([a-z0-9._-]+\))?!?: .{5,}$" -ForegroundColor Yellow
    exit 1
}

# 2. Validate file list & block forbidden files
if (-not $Files -or $Files.Count -eq 0) {
    Write-Host "!!! [FAIL] -Files must specify at least one file." -ForegroundColor Red
    exit 1
}

$NormalizedFiles = @()
$ExpandedFiles = @()
foreach ($rawItem in $Files) {
    if ($null -ne $rawItem) {
        foreach ($part in ($rawItem -split ',')) {
            $ExpandedFiles += $part
        }
    }
}

foreach ($rawPath in $ExpandedFiles) {
    $trimmed = $rawPath.Trim()
    if ([string]::IsNullOrWhiteSpace($trimmed)) {
        Write-Host "!!! [FAIL] Empty path found in -Files." -ForegroundColor Red
        exit 1
    }

    $norm = ($trimmed -replace '\\', '/') -replace '^\./', ''
    $leaf = Split-Path -Path $norm -Leaf

    $isForbidden = $false
    if ($leaf -ieq ".env") {
        $isForbidden = $true
    } elseif (($leaf -ilike ".env.*") -and ($leaf -ine ".env.example")) {
        $isForbidden = $true
    } elseif ($leaf -ieq "mcp_config.json") {
        $isForbidden = $true
    } elseif ($leaf -imatch '\.(db|db-wal|db-shm|sqlite|sqlite3|sqlite-wal|sqlite-shm)$' -or $leaf -imatch '\.db[^/]*$' -or $leaf -imatch '\.sqlite[^/]*$') {
        $isForbidden = $true
    } elseif ($leaf -imatch '\.(pfx|p12|key|pem)$') {
        $isForbidden = $true
    } elseif ($norm -imatch '(^|/)target(/|$)' -or $norm -imatch '(^|/)node_modules(/|$)') {
        $isForbidden = $true
    }

    if ($isForbidden) {
        Write-Host "!!! [FAIL] Forbidden file blocked from staging: $norm" -ForegroundColor Red
        exit 1
    }

    $NormalizedFiles += $norm
}

# 3. Verification gate (default ON; -SkipVerify only allowed for pure docs/chore non-code commits)
if ($SkipVerify) {
    $isDocsOrChore = $Message -cmatch '^(docs|chore)(\([a-z0-9._-]+\))?!?: '
    $touchesCodeOrScript = $false
    foreach ($f in $NormalizedFiles) {
        if ($f -imatch '\.(rs|ts|tsx|js|jsx|mjs|cjs|ps1|py|sh|bat|cmd|toml|json|sql)$' -and $f -ine '.gitignore') {
            $touchesCodeOrScript = $true
            break
        }
    }
    if (-not $isDocsOrChore -or $touchesCodeOrScript) {
        Write-Host "!!! [FAIL] -SkipVerify is only allowed for pure docs:/chore: commits without code or script changes." -ForegroundColor Red
        exit 1
    }
    Write-Host "[SKIP] scripts/verify.ps1 skipped via -SkipVerify (pure docs/chore commit)." -ForegroundColor Yellow
} else {
    $VerifyScript = Join-Path $PSScriptRoot "verify.ps1"
    Write-Host ">>> [RUN] Verification gate ($VerifyScript)" -ForegroundColor Cyan
    powershell -ExecutionPolicy Bypass -File $VerifyScript
    if ($LASTEXITCODE -ne 0) {
        Write-Host "!!! [FAIL] verify.ps1 failed (exit code $LASTEXITCODE). Aborting commit." -ForegroundColor Red
        exit $LASTEXITCODE
    }
}

Push-Location $RepoRoot
try {
    # 4. Stage exact list of files
    foreach ($f in $NormalizedFiles) {
        $fullPath = Join-Path $RepoRoot ($f -replace '/', '\')
        if (Test-Path -LiteralPath $fullPath) {
            git add -- $f
        } else {
            git add -u -- $f
        }
        if ($LASTEXITCODE -ne 0) {
            Write-Host "!!! [FAIL] Failed to stage file: $f" -ForegroundColor Red
            exit $LASTEXITCODE
        }
    }

    $stagedList = git diff --cached --name-only
    if ($LASTEXITCODE -ne 0) {
        Write-Host "!!! [FAIL] Unable to inspect staged files." -ForegroundColor Red
        exit $LASTEXITCODE
    }
    if (-not $stagedList -or $stagedList.Count -eq 0) {
        Write-Host "!!! [FAIL] No staged changes found for the specified -Files." -ForegroundColor Red
        exit 1
    }

    # 5. Secret scan on staged diff (added lines only; never print secret values)
    $diffLines = git diff --cached --unified=0
    if ($LASTEXITCODE -ne 0) {
        Write-Host "!!! [FAIL] Unable to read staged diff for secret scan." -ForegroundColor Red
        exit $LASTEXITCODE
    }

    $secretRules = @(
        @{ Name = "Google API key (AIza...)"; Pattern = 'AIza[0-9A-Za-z_-]{20,}' },
        @{ Name = "Google/Vertex API key (AQ....)"; Pattern = 'AQ\.[0-9A-Za-z._-]{20,}' },
        @{ Name = "GitHub Personal Access Token (ghp_...)"; Pattern = 'ghp_[0-9A-Za-z]{20,}' },
        @{ Name = "Hardcoded GEMINI_API_KEY assignment"; Pattern = 'GEMINI_API_KEY\s*=\s*["''][^"'']+["'']' }
    )

    foreach ($line in $diffLines) {
        if ($line -match '^\+' -and $line -notmatch '^\+\+\+') {
            foreach ($rule in $secretRules) {
                if ($line -cmatch $rule.Pattern) {
                    Write-Host "!!! [BLOCKED] Potential secret detected in staged changes ($($rule.Name))." -ForegroundColor Red
                    Write-Host "    Unstaging all changes with 'git reset' (secret value suppressed)." -ForegroundColor Yellow
                    git reset | Out-Null
                    exit 1
                }
            }
        }
    }

    # 6. Commit
    Write-Host ">>> [COMMIT] $Message" -ForegroundColor Cyan
    git commit -m $Message
    if ($LASTEXITCODE -ne 0) {
        Write-Host "!!! [FAIL] git commit failed (exit code $LASTEXITCODE)." -ForegroundColor Red
        exit $LASTEXITCODE
    }

    # 7. Auto-push (unless -NoPush)
    if ($NoPush) {
        Write-Host "[SKIP] Auto-push disabled via -NoPush." -ForegroundColor Yellow
        exit 0
    }

    $currentBranch = (git rev-parse --abbrev-ref HEAD).Trim()
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($currentBranch)) {
        Write-Host "!!! [FAIL] Could not determine current Git branch." -ForegroundColor Red
        exit 1
    }

    if ($currentBranch -eq "main" -or $currentBranch -eq "master" -or $currentBranch -eq "HEAD") {
        Write-Host "!!! [BLOCKED] Refusing to auto-push directly to '$currentBranch'." -ForegroundColor Red
        Write-Host "    Create a feature/chore branch first (e.g. git checkout -b feat/phase-1 or chore/...)." -ForegroundColor Yellow
        exit 1
    }

    $remotes = git remote
    if ($LASTEXITCODE -ne 0 -or -not ($remotes -contains "origin")) {
        Write-Host "!!! [FAIL] Remote 'origin' is not configured. Re-run with -NoPush or add remote 'origin'." -ForegroundColor Red
        exit 1
    }

    Write-Host ">>> [PUSH] git push -u origin $currentBranch" -ForegroundColor Cyan
    git push -u origin $currentBranch
    if ($LASTEXITCODE -ne 0) {
        Write-Host "!!! [FAIL] git push failed (exit code $LASTEXITCODE)." -ForegroundColor Red
        exit $LASTEXITCODE
    }

    Write-Host "+++ [DONE] Atomic commit and push succeeded on '$currentBranch'." -ForegroundColor Green
    exit 0
} finally {
    Pop-Location
}
