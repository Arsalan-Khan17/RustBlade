@extends('layouts.app')

@section('title', format!("Members of {}", team.name))

@push('scripts')
<script>window.names = @json(names);</script>
@endpush

@section('content')
<h1>{{ team.name }} has {{ users.len() }} members</h1>
@if(let Some(notice) = notice)
<p class="notice">{{ notice }}</p>
@endif
<ul>
@foreach(users as user)
@include('partials.user-row', { user })
@endforeach
</ul>
<p>{{ team.posts_total() * 10 }} points</p>
<x-badge tone="warn" class="ml-2">{{ team.label() }}</x-badge>
@switch(team.plan)
@case("pro")
<p>Pro plan</p>
@break
@default
<p>Free plan</p>
@endswitch
<form method="POST" action="/teams/{{ team.id }}">
<input type="hidden" name="_token" value="{{ csrf_token }}" autocomplete="off">
@method("PUT")
<input name="name" value="{{ team.name }}" @disabled(team.is_locked())>
</form>
@endsection
