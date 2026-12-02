@extends('layouts.app')

@section('title', 'Users')

@section('content')
<h1>Users</h1>
<ul id="results">
    @fragment('results')
    @foreach(users as user)
    <li>{{ user.name }}</li>
    @endforeach
    @endfragment
</ul>
@endsection
