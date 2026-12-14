<section class="card">
    <h2 {{ title.attributes }}>{{ title }}</h2>
    {{ slot }}
@isset(footer)
    <footer>{{ footer }}</footer>
@endisset
</section>
