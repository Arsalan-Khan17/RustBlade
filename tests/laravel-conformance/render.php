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
// `@can`/`@auth` (0.4): a signed-in user and three abilities. The RustBlade side gets the
// same answers in the case's data, as a `rustblade::Gate` (`__gate`).
Illuminate\Support\Facades\Auth::setUser(new Illuminate\Auth\GenericUser(['id' => 7]));
Illuminate\Support\Facades\Gate::define('update', fn ($user, $post) => $post->author_id === $user->id);
Illuminate\Support\Facades\Gate::define('delete', fn ($user, $post) => false);
Illuminate\Support\Facades\Gate::define('publish', fn ($user) => true);
// Custom directives (decision R-6), as applications register them; the RustBlade runner
// registers the same two.
Illuminate\Support\Facades\Blade::directive('title', fn ($expression) => "<?php \$title = $expression ?>");
Illuminate\Support\Facades\Blade::directive('shout', fn ($expression) => "<?php echo e(strtoupper($expression) . '!'); ?>");
// A custom condition (`Blade::if`); the runner registers the same with `if_directive`.
Illuminate\Support\Facades\Blade::if('disk', fn ($name, $fallback = null) => $name === 'local' || $fallback === 'local');
// Named routes (`route()`): a fixed root and a few routes. The RustBlade runner registers the
// same names and URIs with the same root, so the URLs match.
Illuminate\Support\Facades\URL::forceScheme('https');
Illuminate\Support\Facades\URL::forceRootUrl('https://example.com');
$router = app('router');
$router->get('/articles', fn () => '')->name('articles');
$router->get('/articles/{article}', fn () => '')->name('articles.show');
$router->get('/tags/{tag}/{page?}', fn () => '')->name('tags');
$router->get('/users/{user}/posts/{post}', fn () => '')->name('posts.show');
$router->getRoutes()->refreshNameLookups();
// A session with a fixed CSRF token, a `status` value and old input, plus a shared error bag,
// so `@csrf`, `@session`, `old()` and `@error` render deterministically. The RustBlade runner
// registers helpers (`csrf_token`, `csrf_field`, `session`, `old`, `error`) that return the
// same values.
$session = app('session')->driver();
$session->start();
$session->put('_token', 'TESTTOKEN123');
$session->put('status', 'Saved <b>ok</b>');
$session->put('_old_input', ['name' => 'Ada & co', 'nested' => ['city' => 'Oslo']]);
app('request')->setLaravelSession($session);
$errors = new Illuminate\Support\ViewErrorBag;
$errors->put('default', new Illuminate\Support\MessageBag(['email' => ['The email is invalid.']]));
app('view')->share('errors', $errors);
@mkdir($out, 0777, true);
foreach (glob("$data_dir/*.json") as $file) {
    $name = basename($file, '.json');
    // Objects stay objects, so `$user->name` works as it does on a model. A case whose data
    // has `"__arrays": true` gets PHP arrays instead, for maps a view counts or loops over as
    // an application's arrays.
    $data = (array) json_decode(file_get_contents($file));
    if (!empty($data['__arrays'])) {
        $data = json_decode(file_get_contents($file), true);
    }
    unset($data['__arrays']);
    // `__fragment` renders only that `@fragment(...)`, as `View::fragment` does; the RustBlade
    // runner renders the same fragment.
    $fragment = $data['__fragment'] ?? null;
    unset($data['__fragment']);
    // Each case starts from a clean view factory: a case that fails inside a loop would
    // otherwise leave its `$loop` behind for the next (flushState doesn't reset loops).
    $view = app('view');
    $view->flushState();
    (fn () => $this->loopsStack = [])->call($view);
    try {
        $rendered = view("cases.$name", $data);
        $html = $fragment === null ? $rendered->render() : $rendered->fragment($fragment);
    } catch (Throwable $e) {
        $html = 'ERROR: ' . get_class($e) . ': ' . $e->getMessage();
    }
    file_put_contents("$out/$name.html", $html);
}
echo 'Laravel ' . app()->version() . ', PHP ' . PHP_VERSION . "\n";
