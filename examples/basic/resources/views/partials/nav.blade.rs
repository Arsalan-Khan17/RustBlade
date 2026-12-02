<nav>
    @foreach(site.links as link)
    <a href="{{ link.url }}" @class({ 'active': link.url == current })>{{ link.label }}</a>
    @endforeach
    @isset(user)
    <span class="who">Signed in as {{ user.name }}</span>
    @else
    <a href="/login">Sign in</a>
    @endisset
</nav>
