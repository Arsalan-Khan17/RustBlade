<ul>@each('partials.each-row', users, 'user', 'partials.each-empty')</ul>
<ul>@each('partials.each-row', none, 'user', 'partials.each-empty')</ul>
<p>@each('partials.each-row', none, 'user', 'raw|<em>none</em>')</p>
