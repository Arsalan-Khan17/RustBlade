@extends('layouts.page')
@push('scripts')
<script src="/app.js"></script>
@endpush
@prepend('scripts')
<script src="/vendor.js"></script>
@endprepend
@section('content')
@foreach(charts as chart)
@pushOnce('scripts')
<script src="/chart.js"></script>
@endPushOnce
<canvas id="chart-{{ chart }}"></canvas>
@endforeach
@endsection
