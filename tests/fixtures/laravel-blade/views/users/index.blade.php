@extends('layouts.app')

@section('title', 'Users')

@section('content')
    <h1>{{ $title }}</h1>

    @isset($notice)
        <x-alert type="success" :dismissible="true" class="mb-4">{{ $notice }}</x-alert>
    @endisset

    <ul>
        @forelse ($users as $user)
            <li id="user-{{ $user['id'] }}">
                {{ $user['name'] }}
                @if ($user['role'] === 'admin')
                    <x-badge tone="warn">admin</x-badge>
                @elseif (count($user['teams']) > 1)
                    <x-badge>{{ count($user['teams']) }} teams</x-badge>
                @endif
                @unless ($user['verified'])
                    <em>unverified</em>
                @endunless
            </li>
        @empty
            <li>No users yet.</li>
        @endforelse
    </ul>

    <form method="POST" action="/users">
        @csrf
        <input name="email" value="{{ old('email') }}" @disabled($locked)>
        @error('email')
            <p class="error">{{ $message }}</p>
        @enderror
    </form>
@endsection

@push('scripts')
    <script>window.users = @json($users);</script>
@endpush
