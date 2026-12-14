<a href="{{ route('articles', { 'tag': 'rust' }) }}">Rust</a>
<a href="{{ route('articles.show', [article]) }}">{{ article.title }}</a>
<a href="{{ route('articles.show', [article], false) }}">relative</a>
