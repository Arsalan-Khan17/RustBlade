@props(['tone' => 'info'])
<span {{ $attributes->class(['badge', 'badge-warn' => $tone === 'warn'])->merge(['role' => 'status']) }}>{{ $slot }}</span>
