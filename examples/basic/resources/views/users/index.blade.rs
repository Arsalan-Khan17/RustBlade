@extends('layouts.app')

@section('title', 'Members')

@section('content')
<h1>Members ({{ members.length }})</h1>
@forelse(members as member)
@include('partials.user-card', { compact: true })
@empty
<p>No members yet.</p>
@endforelse
@endsection

@pushOnce('styles')
<link rel="stylesheet" href="/css/members.css">
@endPushOnce
