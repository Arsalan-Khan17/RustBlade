<li>{{ user.full_name() }}: {{ user.posts_count }} {{ if user.posts_count == 1 { "post" } else { "posts" } }}, {{ user.role.to_ascii_uppercase() }}</li>
