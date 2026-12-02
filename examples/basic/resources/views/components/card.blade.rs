{{-- A card with a title, optional actions and a tone. --}}
@props({ tone: 'default' })
<section {{ attributes.class({ 'card': true, 'card--warning': tone == 'warning' }) }}>
    <header>
        <h2>{{ title }}</h2>
        @isset(actions)
        <div class="card__actions">{{ actions }}</div>
        @endisset
    </header>
    {{ slot }}
</section>
