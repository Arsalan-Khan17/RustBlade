{{-- User listing: the Milestone 2 acceptance fixture. --}}
<section class="users">
    <h1>{{ title }} ({{ users.length }})</h1>

    @forelse(users as user)
    <article @class({ 'user': true, 'user--admin': user.role == 'admin', 'user--inactive': !user.active })>
        <h2>{{ loop.iteration }}/{{ loop.count }}: {{ user.name }}</h2>
        <p class="email">{{ user.email ?? 'no email' }}</p>

        @switch(user.role)
            @case('admin')
        <span class="badge">Administrator</span>
                @break
            @case('editor')
            @case('author')
        <span class="badge">Writer</span>
                @break
            @default
        <span class="badge">Member</span>
        @endswitch

        @unless(user.active)
        <p class="notice">This account is inactive.</p>
        @endunless

        @isset(user.manager)
        <p>Manager: {{ user.manager.name }}</p>
        @endisset

        @empty(user.teams)
        <p>No teams.</p>
        @else
        <ul class="teams">
            @foreach(user.teams as team)
            @continue(team.archived)
            <li @class({ 'first': loop.first, 'last': loop.last })>{{ team.name }} (team {{ loop.iteration }} of user {{ loop.parent.iteration }})</li>
            @endforeach
        </ul>
        @endempty

        <label><input type="checkbox" name="active" @checked(user.active) @disabled(!can_edit)> Active</label>
        @if(loop.last)
        <footer>End of list</footer>
        @endif
    </article>
    @empty
    <p>No users found.</p>
    @endforelse
</section>
<script>window.userCount = @json(users.length);</script>
