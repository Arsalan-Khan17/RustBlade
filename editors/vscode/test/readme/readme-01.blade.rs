@extends('layouts.app')

@section('content')
    @forelse(users as user)
        <x-user-card :user="user" class="mb-4" />
    @empty
        <p>No users yet.</p>
    @endforelse
@endsection
