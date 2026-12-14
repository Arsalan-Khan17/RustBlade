#!/usr/bin/env bash
# Renders the same Blade views with Laravel and with RustBlade (after `rustblade migrate`) and
# compares the HTML. Needs Docker, git and Python 3 (set PYTHON to choose the interpreter). See README.md.
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
# Docker on Windows (Git Bash) needs a Windows path for bind mounts.
ROOT_MOUNT="$( (cd "$ROOT" && pwd -W 2>/dev/null) || echo "$ROOT")"
BUILD="$HERE/build"
IN=/work/tests/laravel-conformance/build

LARAVEL_FRAMEWORK=13.46.0
LARAVELIO_COMMIT=8a95a7a6b2ee592a3aea37f025a9f0bec4cd9488
# Git Bash on Windows rewrites /paths for native programs; Docker needs them unchanged.

PYTHON="${PYTHON:-python3}"

# 1. laravel.io's views (MIT), at a fixed commit.
if [ ! -d "$BUILD/laravelio" ]; then
    git clone -q https://github.com/laravelio/laravel.io.git "$BUILD/laravelio"
fi
git -C "$BUILD/laravelio" -c advice.detachedHead=false checkout -q "$LARAVELIO_COMMIT"

# 2. The views and data: corpus.txt plus the laravel.io components the usage pages use.
rm -rf "$BUILD/views" "$BUILD/data" "$BUILD/out"
"$PYTHON" "$HERE/split.py" "$BUILD" "$HERE/corpus.txt" "$HERE/cases" "$BUILD/laravelio/resources/views"

# 3. RustBlade: convert every view with `rustblade migrate`, then render.
MSYS_NO_PATHCONV=1 docker run --rm -v "$ROOT_MOUNT":/work -w /work \
    -v rustblade-cargo:/usr/local/cargo/registry -v rustblade-target:/work/target \
    rust:1 bash -c "
        set -e
        cargo run -q -p rustblade-cli -- migrate --directive title --directive shout --if-directive disk $IN/views | tail -1
        if grep -rl RUSTBLADE-TODO $IN/views --include='*.blade.rs'; then
            echo 'the views above need manual work: the corpus must convert fully'; exit 1
        fi
        CARGO_TARGET_DIR=/work/target/laravel-conformance cargo run -q --release \
            --manifest-path tests/laravel-conformance/runner/Cargo.toml -- \
            $IN/views $IN/data $IN/out/rs
    "

# 4. Laravel: a fresh app (cached in a Docker volume) renders the original .blade.php views.
MSYS_NO_PATHCONV=1 docker run --rm -v rustblade-laravel-app:/app -v "$ROOT_MOUNT":/work composer:2 sh -c "
    set -e
    if [ ! -f /app/l/artisan ]; then
        composer create-project --no-interaction --prefer-dist -q laravel/laravel /app/l
    fi
    cd /app/l
    composer require --no-interaction -q -W laravel/framework:$LARAVEL_FRAMEWORK
    php $IN/../render.php /app/l $IN/views $IN/data $IN/out/php
"

# 5. Compare.
"$PYTHON" "$HERE/compare.py" "$BUILD/out"
