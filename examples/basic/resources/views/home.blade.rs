@extends('layouts.app')

@section('title', 'Home')

@section('content')
<h1>Welcome, {{ user?.name ?? 'guest' }}</h1>
<p>Featured member:</p>
@include('partials.user-card', { member: featured })
@endsection
