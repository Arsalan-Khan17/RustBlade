@auth
    <p>Signed in as {{ auth()->user()->name }}</p>
@else
    <a href="{{ route('login') }}">Sign in</a>
@endauth
