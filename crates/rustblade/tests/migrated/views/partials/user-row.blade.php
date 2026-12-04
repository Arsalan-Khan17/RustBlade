<li>{{ $user->fullName() }}: {{ $user->posts_count }} {{ $user->posts_count === 1 ? 'post' : 'posts' }}, {{ strtoupper($user->role) }}</li>
