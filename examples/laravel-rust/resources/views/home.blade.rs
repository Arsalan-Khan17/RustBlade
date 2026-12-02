@extends('layouts.app')

@section('title', 'Home')

@section('content')
<x-card>
    <x-slot:title>Hello, {{ name }}</x-slot>
    <p>This page is a RustBlade view rendered by Laravel Rust.</p>
    <form method="POST" action="{{ url('/greet') }}">
        @csrf
        <input name="name" value="{{ old('name', '') }}">
        @error('name') <p class="error">{{ message }}</p> @enderror
        <button>Greet</button>
    </form>
</x-card>
@endsection
