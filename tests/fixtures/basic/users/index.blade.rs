{{-- The user listing (Milestone 1 has no loops yet). --}}
<h1>{{ title }}</h1>
<p>First: {{ users[0].name }} &lt;{{ users[0].email }}&gt;</p>
<p>Last: {{ users[-1].name }}</p>
<p>Total: {{ users.length }}</p>
