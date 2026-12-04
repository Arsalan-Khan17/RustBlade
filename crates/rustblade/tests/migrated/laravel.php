<?php
// Renders views/users/index.blade.php in a real Laravel app, with the same data as
// tests/migrated.rs, into laravel.html. Run by run.sh.
// Usage: php laravel.php <laravel app> <this directory>
[$_, $app_dir, $here] = $argv;
require "$app_dir/vendor/autoload.php";
$app = require "$app_dir/bootstrap/app.php";
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();
app('view')->addLocation("$here/views");

class User
{
    public function __construct(
        public string $first,
        public string $last,
        public string $role,
        public int $posts_count,
    ) {}

    public function fullName(): string
    {
        return $this->first . ' ' . $this->last;
    }
}

class Team
{
    public function __construct(
        public int $id,
        public string $name,
        public string $plan,
        public array $users,
    ) {}

    public function label(): string
    {
        return strtoupper($this->plan) . ' & co';
    }

    public function postsTotal(): int
    {
        return array_sum(array_map(fn ($user) => $user->posts_count, $this->users));
    }

    public function isLocked(): bool
    {
        return $this->plan !== 'pro';
    }
}

$users = [
    new User('Ada', 'Lovelace', 'admin', 3),
    new User('Grace', 'Hopper <GH>', 'editor', 1),
];
$team = new Team(7, 'Analytical "Engines"', 'pro', $users);

// The session token is fixed so that both renders match.
session()->put('_token', 'test-token');
$html = view('users.index', [
    'team' => $team,
    'users' => $users,
    'names' => ['Ada', 'Grace <b>'],
    'notice' => 'Read-only until Friday',
])->render();
file_put_contents("$here/laravel.html", $html);
echo 'Laravel ' . app()->version() . ', PHP ' . PHP_VERSION . "\n";
