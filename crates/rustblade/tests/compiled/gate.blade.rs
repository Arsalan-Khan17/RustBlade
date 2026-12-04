@auth
<p>in</p>
@endauth
@can("update", post)
<p>edit</p>
@elsecan("publish")
<p>publish</p>
@else
<p>no</p>
@endcan
@can("update", other)
<p>edit 2</p>
@elsecan("publish")
<p>publish instead</p>
@endcan
@cannot("delete", post)
<p>keep</p>
@endcannot
@canany(["delete", "update"], post)
<p>any</p>
@endcanany
