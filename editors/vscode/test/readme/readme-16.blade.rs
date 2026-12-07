<h1>Users</h1>
@fragment('results')
<ul>
@foreach(users as user)
    <li>{{ user }}</li>
@endforeach
</ul>
@endfragment
