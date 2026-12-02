@props(['tone' => 'neutral'])

<span {{ $attributes->class(['badge', 'badge-warn' => $tone === 'warn']) }}>{{ $slot }}</span>
