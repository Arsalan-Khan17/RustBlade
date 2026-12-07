<!-- SYNTAX TEST "text.html.rustblade" "Escapes and @verbatim"
<p>@@if is printed as text, and @{{ name }} is left for JavaScript.</p>
<!--<~~~- meta.escaped.rustblade constant.character.escape.rustblade
<!--<~~~~--- meta.escaped.rustblade - keyword.control.directive.rustblade
<!--                            ^ meta.escaped.rustblade constant.character.escape.rustblade
<!--                             ^^ meta.escaped.rustblade - meta.echo.rustblade
<!--                                ^^^^ meta.escaped.rustblade - variable.other.rustblade
@{!! raw !!} stays text
<!-- ^^^ meta.escaped.rustblade - meta.echo.raw.rustblade
<!--         ^^^^^ - meta.escaped.rustblade
@verbatim
<!--<~-------- meta.directive.verbatim.rustblade keyword.control.directive.rustblade
<div id="app">{{ message }} @if(x)</div>
<!--<~--- meta.embedded.verbatim.rustblade entity.name.tag.html
<!--          ^^ meta.embedded.verbatim.rustblade - meta.echo.rustblade
<!--                        ^^^ meta.embedded.verbatim.rustblade - meta.directive.rustblade
@endverbatim {{ after }}
<!--<~----------- meta.directive.verbatim.rustblade keyword.control.directive.rustblade
<!--            ^^^^^ meta.echo.rustblade variable.other.rustblade
