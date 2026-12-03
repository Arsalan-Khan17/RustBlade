@extends('layouts.admin')
@section('title', title)
@section('nav')
@parent
<a href="/users">Users</a>
@endsection
@section('content')
<h1>{{ title }}</h1>
@forelse(users as user)
@include('partials.user', { highlight: loop.first })
@empty
<p>No users</p>
@endforelse
@endsection
