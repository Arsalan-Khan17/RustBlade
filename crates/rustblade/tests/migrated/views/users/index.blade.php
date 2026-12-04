@extends('layouts.app')

@section('title', 'Members of ' . $team->name)

@push('scripts')
<script>window.names = @json($names);</script>
@endpush

@section('content')
<h1>{{ $team->name }} has {{ count($users) }} members</h1>
@isset($notice)
<p class="notice">{{ $notice }}</p>
@endisset
<ul>
@foreach ($users as $user)
@include('partials.user-row', ['user' => $user])
@endforeach
</ul>
<p>{{ $team->postsTotal() * 10 }} points</p>
<x-badge tone="warn" class="ml-2">{{ $team->label() }}</x-badge>
@switch($team->plan)
@case('pro')
<p>Pro plan</p>
@break
@default
<p>Free plan</p>
@endswitch
<form method="POST" action="/teams/{{ $team->id }}">
@csrf
@method('PUT')
<input name="name" value="{{ $team->name }}" @disabled($team->isLocked())>
</form>
@endsection
