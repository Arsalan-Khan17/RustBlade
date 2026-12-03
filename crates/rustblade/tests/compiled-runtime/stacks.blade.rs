<head>
@stack('scripts')
</head>
@push('scripts')
<script src="/app.js"></script>
@endpush
@prepend('scripts')
<script src="/vendor.js"></script>
@endprepend
@foreach(charts as chart)
@pushOnce('scripts')
<script src="/chart.js"></script>
@endPushOnce
<canvas id="chart-{{ chart }}"></canvas>
@once
<p>once</p>
@endonce
@endforeach
@pushIf(admin, 'scripts')
<script src="/admin.js"></script>
@endPushIf
@switch(role)
    @case("admin")
        <p>Administrator</p>
        @break
    @case("editor")
    @case("author")
        <p>Writer</p>
        @break
    @default
        <p>Reader</p>
@endswitch
<script>var data = @json(data);</script>
@fragment('results')
<ul>
@foreach(charts as chart)
<li>{{ chart }}</li>
@endforeach
</ul>
@endfragment
