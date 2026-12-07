<!-- SYNTAX TEST "text.html.rustblade" "Echoes, comments and expressions"
<h1>{{ title }}</h1>
<!--<~~~~-- meta.echo.rustblade punctuation.section.echo.begin.rustblade
<!--   ^^^^^ meta.echo.rustblade meta.embedded.expression.rustblade variable.other.rustblade
<!--         ^^ meta.echo.rustblade punctuation.section.echo.end.rustblade
<!--<~-- entity.name.tag.html
<div>{!! body !!}</div>
<!-- ^^^ meta.echo.raw.rustblade punctuation.section.echo.begin.rustblade
<!--     ^^^^ meta.echo.raw.rustblade meta.embedded.expression.rustblade variable.other.rustblade
<!--          ^^^ meta.echo.raw.rustblade punctuation.section.echo.end.rustblade
{{-- Comments are not rendered. --}}
<!--<---- comment.block.rustblade punctuation.definition.comment.begin.rustblade
<!-- ^^^^^^^^ comment.block.rustblade - meta.echo.rustblade
<!--                            ^^^^ comment.block.rustblade punctuation.definition.comment.end.rustblade
{{-- a comment over lines: @if(x)
<!--                       ^^^ comment.block.rustblade - meta.directive.rustblade
   {{ y }} <p> --}} after
<!--  ^ comment.block.rustblade - meta.echo.rustblade
<!--       ^^^ comment.block.rustblade - meta.tag.structure.p.start.html
<!--                ^^^^^ - comment.block.rustblade
<p>{{ user.nickname ?? 'Guest' }} {{ user.address?.city }}</p>
<!--  ^^^^ meta.embedded.expression.rustblade variable.other.rustblade
<!--      ^ meta.embedded.expression.rustblade punctuation.accessor.rustblade
<!--       ^^^^^^^^ meta.embedded.expression.rustblade variable.other.property.rustblade
<!--                ^^ meta.embedded.expression.rustblade keyword.operator.rustblade
<!--                   ^^^^^^^ meta.embedded.expression.rustblade string.quoted.single.rustblade
<!--                                             ^^ meta.embedded.expression.rustblade punctuation.accessor.rustblade
<!--                                               ^^^^ meta.embedded.expression.rustblade variable.other.property.rustblade
{{ user.name.to_uppercase() }} {{ user.posts[-1] }} {{ format('{:.2}', user.score) }}
<!--         ^^^^^^^^^^^^ meta.embedded.expression.rustblade entity.name.function.rustblade
<!--                                        ^ meta.embedded.expression.rustblade punctuation.section.brackets.begin.rustblade
<!--                                         ^ meta.embedded.expression.rustblade keyword.operator.rustblade
<!--                                          ^ meta.embedded.expression.rustblade constant.numeric.rustblade
<!--                                                   ^^^^^^ meta.embedded.expression.rustblade entity.name.function.rustblade
<!--                                                          ^^^^^^^ meta.embedded.expression.rustblade string.quoted.single.rustblade
{{ user.posts.len() > 2 && !user.banned }} {{ count > 1 ? 'many' : 'one' }} {{ nickname ?: 'Anonymous' }}
<!--                ^ meta.embedded.expression.rustblade keyword.operator.rustblade
<!--                    ^^ meta.embedded.expression.rustblade keyword.operator.rustblade
<!--                       ^ meta.embedded.expression.rustblade keyword.operator.rustblade
<!--                                                    ^ meta.embedded.expression.rustblade keyword.operator.rustblade
<!--                                                             ^ meta.embedded.expression.rustblade keyword.operator.rustblade
<!--                                                                                    ^^ meta.embedded.expression.rustblade keyword.operator.rustblade
{{ true }} {{ false }} {{ null }} {{ 2.50 }} {{ "double \" quoted" }}
<!--<~~~---- meta.embedded.expression.rustblade constant.language.rustblade
<!--                      ^^^^ meta.embedded.expression.rustblade constant.language.rustblade
<!--                                 ^^^^ meta.embedded.expression.rustblade constant.numeric.rustblade
<!--                                                    ^^ meta.embedded.expression.rustblade string.quoted.double.rustblade constant.character.escape.rustblade
<a href="{{ route('articles', { 'tag': 'rust' }) }}">Rust</a>
<!--     ^^ string.quoted.double.html meta.echo.rustblade punctuation.section.echo.begin.rustblade
<!--        ^^^^^ string.quoted.double.html meta.embedded.expression.rustblade entity.name.function.rustblade
<!--                          ^ meta.embedded.expression.rustblade punctuation.section.braces.begin.rustblade
<!--                            ^^^^^ meta.embedded.expression.rustblade string.quoted.single.rustblade
<!--                                             ^^ meta.echo.rustblade punctuation.section.echo.end.rustblade
<div {{ attributes.merge({ role: 'alert' }) }}>{{ slot }}</div>
<!-- ^^ meta.tag.structure.div.start.html meta.echo.rustblade punctuation.section.echo.begin.rustblade
<!--               ^^^^^ meta.embedded.expression.rustblade entity.name.function.rustblade
<!--                       ^^^^ meta.embedded.expression.rustblade variable.other.rustblade
<!--                                        ^^ meta.echo.rustblade punctuation.section.echo.end.rustblade
<!--                                              ^^^^ meta.echo.rustblade meta.embedded.expression.rustblade variable.other.rustblade
<ul class="menu-{{ color }}">
<!--               ^^^^^ string.quoted.double.html meta.echo.rustblade meta.embedded.expression.rustblade variable.other.rustblade
<p>{{-- RUSTBLADE-TODO: arithmetic --}}{{ $total + 1 }}</p>
<!--    ^^^^^^^^^^^^^^ comment.block.rustblade
<!--                                      ^^^^^^ meta.embedded.expression.rustblade variable.other.php.rustblade
<!--                                             ^ meta.embedded.expression.rustblade keyword.operator.rustblade
