<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="utf-8">
    <title>@yield('title', 'Acme')</title>
    @stack('styles')
</head>
<body>
    @include('partials.footer-links', ['year' => $year])
    <main>
        @yield('content')
    </main>
    @stack('scripts')
</body>
</html>
