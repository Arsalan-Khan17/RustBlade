{{-- The admin area: a layout that extends the site layout. --}}
@extends('layouts.app')

@section('title')Admin · @yield('admin_title', 'Overview')@endsection

@section('content')
<div class="admin">
    <aside>@include('partials.admin-menu')</aside>
    <section>
        @yield('admin_content')
    </section>
</div>
@endsection

@section('footer')
    @parent
    <p class="admin-note">You are in the admin area.</p>
@endsection
