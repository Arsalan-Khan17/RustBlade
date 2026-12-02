@extends('layouts.admin')

@section('admin_title', 'Dashboard')

@section('admin_content')
<x-card class="overview">
    <x-slot:title>Overview</x-slot>
    <x-slot:actions>
        <x-button href="/admin/reports" variant="secondary">Reports</x-button>
    </x-slot>
    <div class="stats">
        @foreach(stats as label => value)
        <x-stat :label="label" :value="value" />
        @endforeach
    </div>
</x-card>

<x-card tone="warning">
    <x-slot:title>Needs attention</x-slot>
    @forelse(alerts as alert)
    <x-alert :type="alert.type">{{ alert.message }}</x-alert>
    @empty
    <p>All clear.</p>
    @endforelse
    <x-button class="mt-2" disabled>Dismiss all</x-button>
</x-card>
@endsection

@push('scripts')
<script>window.stats = @json(stats);</script>
@endpush
