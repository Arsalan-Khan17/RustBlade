<title>@yield('title', 'My App')</title>
<nav>
@section('sidebar')
    <a href="/">Home</a>
@show
</nav>
<main>
@yield('content')
</main>
@sectionMissing('footer')
<footer>Default footer</footer>
@endif
