<ul>
@foreach(users as user)
    @continue(user.hidden)
    <li>{{ loop.iteration }} of {{ loop.count }}: {{ user.name }}@if(loop.last) (last)@endif</li>
@endforeach
</ul>
@foreach(settings as key => value)
<p>{{ key }} = {{ value }}</p>
@endforeach
@forelse(posts as post)
<p>{{ post }}</p>
@empty
<p>No posts yet.</p>
@endforelse
