#!/usr/bin/env bash
# Regenerates this directory's outputs (decision R-9's end-to-end check):
# 1. `rustblade migrate --compiled` converts views/**/*.blade.php to .blade.rs;
# 2. Laravel renders the original views/users/index.blade.php into laravel.html.
# tests/migrated.rs renders the .blade.rs views with `view!` and requires laravel.html.
# Needs Docker.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../../.." && pwd)"
ROOT_MOUNT="$( (cd "$ROOT" && pwd -W 2>/dev/null) || echo "$ROOT")"
IN=/work/crates/rustblade/tests/migrated
LARAVEL_FRAMEWORK=13.45.0

MSYS_NO_PATHCONV=1 docker run --rm -v "$ROOT_MOUNT":/work -w /work \
    -v rustblade-cargo:/usr/local/cargo/registry -v rustblade-target:/work/target \
    rust:1 cargo run -q -p rustblade-cli -- migrate --compiled --force $IN/views

MSYS_NO_PATHCONV=1 docker run --rm -v rustblade-laravel-app:/app -v "$ROOT_MOUNT":/work composer:2 sh -c "
    set -e
    if [ ! -f /app/l/artisan ]; then
        composer create-project --no-interaction --prefer-dist -q laravel/laravel /app/l
    fi
    cd /app/l
    composer require --no-interaction -q -W laravel/framework:$LARAVEL_FRAMEWORK
    php $IN/laravel.php /app/l $IN
"
