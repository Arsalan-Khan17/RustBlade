#!/usr/bin/env bash
# Regenerates laravel.json: Laravel's route() for each case in cases.json. Needs Docker.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../../.." && pwd)"
ROOT_MOUNT="$( (cd "$ROOT" && pwd -W 2>/dev/null) || echo "$ROOT")"
IN=/work/crates/rustblade/tests/routes
LARAVEL_FRAMEWORK=13.45.0
MSYS_NO_PATHCONV=1 docker run --rm -v rustblade-laravel-app:/app -v "$ROOT_MOUNT":/work composer:2 sh -c "
    set -e
    if [ ! -f /app/l/artisan ]; then
        composer create-project --no-interaction --prefer-dist -q laravel/laravel /app/l
    fi
    cd /app/l
    composer require --no-interaction -q -W laravel/framework:$LARAVEL_FRAMEWORK
    php $IN/laravel.php /app/l $IN
"
