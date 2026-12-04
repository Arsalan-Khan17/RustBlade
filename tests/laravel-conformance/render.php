<?php
// Renders <views>/cases/<name>.blade.php with <data>/<name>.json in a real Laravel app.
// Usage: php render.php <laravel app> <views> <data> <out>
[$_, $app_dir, $views, $data_dir, $out] = $argv;
require "$app_dir/vendor/autoload.php";
$app = require "$app_dir/bootstrap/app.php";
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();
app('view')->addLocation($views);
// `@env` and `@production` test this; the RustBlade runner uses the same environment.
$app['env'] = 'staging';
// Custom directives (decision R-6), as applications register them; the RustBlade runner
// registers the same two.
Illuminate\Support\Facades\Blade::directive('title', fn ($expression) => "<?php \$title = $expression ?>");
Illuminate\Support\Facades\Blade::directive('shout', fn ($expression) => "<?php echo e(strtoupper($expression) . '!'); ?>");
@mkdir($out, 0777, true);
foreach (glob("$data_dir/*.json") as $file) {
    $name = basename($file, '.json');
    // Objects stay objects, so `$user->name` works as it does on a model.
    $data = (array) json_decode(file_get_contents($file));
    try {
        $html = view("cases.$name", $data)->render();
    } catch (Throwable $e) {
        $html = 'ERROR: ' . get_class($e) . ': ' . $e->getMessage();
    }
    file_put_contents("$out/$name.html", $html);
}
echo 'Laravel ' . app()->version() . ', PHP ' . PHP_VERSION . "\n";
