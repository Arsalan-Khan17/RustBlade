<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="utf-8">
    <title>@yield('title') · {{ app_name() }}</title>
</head>
<body>
    <nav><a href="{{ url('/') }}">Home</a> <a href="{{ url('/users') }}">Users</a> <a href="{{ url('/legacy') }}">Legacy (MiniJinja)</a></nav>
    <main>
        @yield('content')
    </main>
</body>
</html>
