<article @class({ 'card': true, 'card--compact': compact ?? false })>
    <h2>{{ member.name }}</h2>
    @unless(compact ?? false)
    <p>{{ member.bio ?? 'No bio yet.' }}</p>
    @endunless
    @if(!member.replies.is_empty())
    <ul class="thread">
        @foreach(member.replies as reply)
        @include('partials.reply')
        @endforeach
    </ul>
    @endif
</article>
@pushOnce('styles')
<link rel="stylesheet" href="/css/card.css">
@endPushOnce
