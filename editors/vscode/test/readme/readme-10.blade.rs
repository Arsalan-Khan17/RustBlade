<h2>{{ team }}</h2>
@foreach(members as member)
@include('partials.member', { highlight: loop.first })
@endforeach
@includeWhen(is_admin, 'partials.admin-bar')
@includeIf('partials.does-not-exist')
