<h1>{{ title ?? 'Home' }}</h1>
@if(user.active && user.role == 'admin')
    <p>{{ items.len() }} items for {{ user.name }}</p>
@endif
@foreach(items as item)
    <x-item :item="item" class="row" />
@endforeach
<p>{{-- RUSTBLADE-TODO: arithmetic (`+`) has no RustBlade equivalent (decision D-2) --}}{{ $total + 1 }}</p>
