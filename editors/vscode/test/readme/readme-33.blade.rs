@auth
<p>Signed in</p>
@endauth
@can('update', post)
<a href="/posts/{{ post.id }}/edit">Edit</a>
@endcan
@cannot('delete', post)
<p>You can't delete this post.</p>
@endcannot
