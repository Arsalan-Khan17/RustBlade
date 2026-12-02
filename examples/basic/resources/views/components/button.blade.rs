{{-- A link when given `href`, otherwise a button. --}}
@props({ variant: 'primary', href: null })
@isset(href)
<a href="{{ href }}" {{ attributes.class({ 'btn': true, 'btn--secondary': variant == 'secondary' }) }}>{{ slot }}</a>
@else
<button {{ attributes.class({ 'btn': true, 'btn--secondary': variant == 'secondary' }).merge({ type: 'button' }) }}>{{ slot }}</button>
@endisset
