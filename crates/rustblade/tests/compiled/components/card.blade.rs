<section {{ attributes.merge([("class", "card")]) }}>
<h2>{{ title }}</h2>
{{ slot }}
@isset(footer)
<footer>{{ footer }}</footer>
@endisset
</section>
