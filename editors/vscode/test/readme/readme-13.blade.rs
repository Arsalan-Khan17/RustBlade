@extends('layouts.app')

@section('title', 'Dashboard')

@section('sidebar')
    @parent
    <a href="/reports">Reports</a>
@endsection

@section('content')
    <h1>Welcome back, {{ name }}</h1>
@endsection
