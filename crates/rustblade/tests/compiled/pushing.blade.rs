@extends('layouts.stacked')
@push('head')
<link rel="a">
@endpush
<p>outside {{ title }}</p>
@section('content')
@push('head')
<link rel="b">
@endpush
<p>{{ title }}</p>
@endsection
@prepend('head')
<link rel="c">
@endprepend
