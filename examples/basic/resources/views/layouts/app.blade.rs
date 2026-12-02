<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="utf-8">
    <title>@yield('title', 'Welcome') · {{ site.name }}</title>
    @stack('styles')
</head>
<body>
    @include('partials.nav')
    @include('partials.flash')
    <main>
        @yield('content')
    </main>
    @section('footer')
    <footer>&copy; {{ site.year }} {{ site.name }}</footer>
    @show
    @stack('scripts')
</body>
</html>
