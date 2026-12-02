<nav class="links">
    @foreach ($links as $link)
        <a href="{{ $link['url'] }}" @class(['link', 'active' => $link['active']])>{{ $link['label'] }}</a>
    @endforeach
    <small>&copy; {{ $year }}</small>
</nav>
