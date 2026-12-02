@extends('layouts.admin')

@section('admin_title', 'Dashboard')

@section('admin_content')
<h1>Dashboard</h1>
<ul class="stats">
    @foreach(stats as label => value)
    <li @class({ 'stat': true, 'stat--zero': value == 0 })>{{ label }}: {{ value }}</li>
    @endforeach
</ul>
@endsection

@push('scripts')
<script>window.stats = @json(stats);</script>
@endpush
