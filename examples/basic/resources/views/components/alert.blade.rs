{{-- Takes its card's tone with @aware. --}}
@props({ type: 'info' })
@aware({ tone: 'default' })
<div class="alert" data-type="{{ type }}" data-tone="{{ tone }}">{{ slot }}</div>
