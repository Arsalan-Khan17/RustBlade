<h1>{{ title ?? 'Home' }}</h1>
@if(user.active && user.role == 'admin')
    <p>{{ items.len() }} items for {{ user.name }}</p>
@endif
@foreach(items as item)
    <x-item :item="item" class="row" />
@endforeach
<p>{{ total + 1 }} for {{-- RUSTBLADE-TODO: the method call `user->fullName()` runs PHP on application data; compute the value in Rust (decision D-6) --}}{{ $user->fullName() }}</p>
