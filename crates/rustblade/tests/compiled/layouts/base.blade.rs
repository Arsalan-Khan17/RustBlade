<!doctype html>
<title>@yield('title', "Site")</title>
<nav>
@section('nav')
<a href="/">Home</a>
@show
</nav>
@hasSection('aside')
<aside>@yield('aside')</aside>
@endif
@sectionMissing('footer')
<footer>default footer</footer>
@endif
<main>@yield('content')</main>
