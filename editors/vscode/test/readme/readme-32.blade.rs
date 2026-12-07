@production
<script src="/analytics.js"></script>
@endproduction
@env(['local', 'stag*'])
<p>Not live</p>
@else
<p>Live</p>
@endenv
