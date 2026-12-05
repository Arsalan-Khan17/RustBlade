<section>
@foreach(rows as row)
<x-card :title="&row.name">
<p>{{ row.email }}</p>
</x-card>
@endforeach
</section>
