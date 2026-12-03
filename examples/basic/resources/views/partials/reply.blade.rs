{{-- Recursive: a reply renders its own replies with this same partial. --}}
<li>{{ reply.text }}
@if(!reply.replies.is_empty())
<ul>
@foreach(reply.replies as child)
@include('partials.reply', { reply: child })
@endforeach
</ul>
@endif
</li>
