<?php
// Asks Laravel for route() of each case in cases.json, with the routes in routes.json, and
// writes laravel.json. Run by run.sh. Usage: php laravel.php <laravel app> <this directory>
[$_, $app_dir, $here] = $argv;
require "$app_dir/vendor/autoload.php";
$app = require "$app_dir/bootstrap/app.php";
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();

use Illuminate\Contracts\Routing\UrlRoutable;
use Illuminate\Support\Facades\Route;
use Illuminate\Support\Facades\URL;

// A model: its route key is `id`, and `{name:field}` reads `field`.
class Model implements UrlRoutable
{
    public function __construct(public array $attributes) {}
    public function __get($key) { return $this->attributes[$key] ?? null; }
    public function getRouteKey() { return $this->attributes['id'] ?? null; }
    public function getRouteKeyName() { return 'id'; }
    public function resolveRouteBinding($value, $field = null) { return null; }
    public function resolveChildRouteBinding($childType, $value, $field) { return null; }
}

// `{"__model": {...}}` is a model; the rest stays as decoded.
function models($value)
{
    if (is_array($value)) {
        if (array_keys($value) === ['__model']) {
            return new Model($value['__model']);
        }
        return array_map('models', $value);
    }
    return $value;
}

foreach (json_decode(file_get_contents("$here/routes.json"), true) as [$name, $uri]) {
    Route::get($uri, fn () => '')->name($name);
}
app('router')->getRoutes()->refreshNameLookups();
URL::forceRootUrl('http://localhost');

$results = [];
foreach (json_decode(file_get_contents("$here/cases.json"), true) as [$name, $parameters, $absolute]) {
    try {
        $results[] = route($name, models($parameters ?? []), $absolute);
    } catch (Throwable $e) {
        $results[] = 'ERROR: ' . $e->getMessage();
    }
}
file_put_contents("$here/laravel.json", json_encode($results, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE) . "\n");
echo 'Laravel ' . app()->version() . ', PHP ' . PHP_VERSION . "\n";
