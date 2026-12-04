@env("staging")
<p>staging</p>
@endenv
@env(["local", "stag*"])
<p>matched</p>
@else
<p>no</p>
@endenv
@env("local", "testing")
<p>wrong</p>
@endenv
@production
<p>prod</p>
@else
<p>not prod</p>
@endproduction
