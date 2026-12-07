<p>{{ user.nickname ?? 'Guest' }}</p>
<p>{{ user.address?.city ?? 'No city' }}</p>
<p>{{ user.name.to_uppercase() }} wrote {{ user.posts.len() }} posts; the latest is {{ user.posts[-1] }}.</p>
<p>{{ user.posts.len() > 2 && !user.banned }} {{ format('{:.2}', user.score) }} {{ user.score.round() }}</p>
