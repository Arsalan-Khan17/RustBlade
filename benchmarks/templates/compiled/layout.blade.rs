@extends('layouts.app')
@section('title')
Profile of {{ user["name"] }}
@endsection
@section('content')
<p>Paragraph 0 for {{ user["name"] }}.</p>
<p>Paragraph 1 for {{ user["name"] }}.</p>
<p>Paragraph 2 for {{ user["name"] }}.</p>
<p>Paragraph 3 for {{ user["name"] }}.</p>
<p>Paragraph 4 for {{ user["name"] }}.</p>
<p>Paragraph 5 for {{ user["name"] }}.</p>
<p>Paragraph 6 for {{ user["name"] }}.</p>
<p>Paragraph 7 for {{ user["name"] }}.</p>
<p>Paragraph 8 for {{ user["name"] }}.</p>
<p>Paragraph 9 for {{ user["name"] }}.</p>
@endsection
