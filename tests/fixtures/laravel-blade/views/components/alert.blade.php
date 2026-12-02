@props(['type' => 'info', 'dismissible' => false])

<div {{ $attributes->merge(['class' => 'alert', 'role' => 'alert']) }} data-type="{{ $type }}">
    {{ $slot }}
    @if ($dismissible)
        <button type="button" aria-label="Close">&times;</button>
    @endif
</div>
