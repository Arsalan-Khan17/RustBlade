<!DOCTYPE html>
<html>
<head><title>@yield('title')</title></head>
<body>
<header>{{ user["company"] }}</header>
<main>
@yield('content')
</main>
<footer>@yield('footer', "Default footer")</footer>
</body>
</html>
