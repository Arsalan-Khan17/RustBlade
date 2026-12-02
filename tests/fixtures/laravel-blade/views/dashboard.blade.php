@extends('layouts.app')

@section('title')
    Dashboard for {{ $user->name }}
@endsection

@section('content')
    @php
        $total = $orders->sum('amount');
    @endphp

    <h1>{{ __('Welcome back') }}, {{ $user->first_name . ' ' . $user->last_name }}</h1>
    <p>Joined @datetime($user->created_at)</p>

    {!! $user->bio_html !!}

    @include('partials.account')
    @include('partials.missing-sidebar')

    <x-user-card :user="$user" />
    <x-alert type="warning">{{ $orders->count() }} orders pending</x-alert>

    @for ($i = 0; $i < 3; $i++)
        <span>{{ $i }}</span>
    @endfor

    @can('manage-orders')
        <a href="/orders">Manage</a>
    @endcan

    <style>
        @media (max-width: 600px) { h1 { font-size: 1rem; } }
    </style>
    <button @click="open = !open">Toggle</button>
    <p>Contact: support@example.com, @@escaped, @{{ vue }}</p>
@endsection
