<!-- SYNTAX TEST "text.html.rustblade" "Directives"
@if(user.role == 'admin')
<!--<- meta.directive.rustblade punctuation.definition.directive.rustblade
<!--<~-- meta.directive.rustblade keyword.control.directive.rustblade
<!--<~~~- meta.directive.rustblade punctuation.section.arguments.begin.rustblade
<!--<~~~~---- meta.directive.rustblade meta.embedded.expression.rustblade variable.other.rustblade
<!--          ^^ meta.directive.rustblade meta.embedded.expression.rustblade keyword.operator.rustblade
<!--                    ^ meta.directive.rustblade punctuation.section.arguments.end.rustblade
@elseif (user.active && !user.banned)
<!--<~------ keyword.control.directive.rustblade
<!--    ^ punctuation.section.arguments.begin.rustblade
<!--          ^^^^^^ meta.embedded.expression.rustblade variable.other.property.rustblade
@else (not arguments) @endif
<!--<~---- keyword.control.directive.rustblade
<!--  ^ - meta.directive.rustblade
<!--       ^^^^^^^^^ - meta.embedded.expression.rustblade
<!--                   ^^^^^ keyword.control.directive.rustblade
@unless(user.verified) @isset(user.nickname) @switch(user.role) @case('admin') @break @default
<!--<~------ keyword.control.directive.rustblade
<!--                    ^^^^^ keyword.control.directive.rustblade
<!--                                          ^^^^^^ keyword.control.directive.rustblade
<!--                                                             ^^^^ keyword.control.directive.rustblade
<!--                                                                            ^^^^^ keyword.control.directive.rustblade
<!--                                                                                   ^^^^^^^ keyword.control.directive.rustblade
@foreach(settings as key => value) @forelse(posts as post) @empty @endforelse @continue(user.hidden)
<!--<~------- keyword.control.directive.rustblade
<!--              ^^ meta.embedded.expression.rustblade keyword.operator.as.rustblade
<!--                     ^^ meta.embedded.expression.rustblade punctuation.separator.key-value.rustblade
<!--                                ^^^^^^^ keyword.control.directive.rustblade
<!--                                                        ^^^^^ keyword.control.directive.rustblade
<!--                                                               ^^^^^^^^^^ keyword.control.directive.rustblade
<!--                                                                           ^^^^^^^^ keyword.control.directive.rustblade
<li>{{ user.name }}@if(loop.last) (last)@endif</li>
<!--               ^^^ meta.directive.rustblade
<!--                              ^^^^^^ - meta.directive.rustblade
<!--                                    ^^^^^^ meta.directive.rustblade
<div @class({ 'card': true, 'active': user.active })></div>
<!-- ^ meta.tag.structure.div.start.html meta.directive.rustblade punctuation.definition.directive.rustblade
<!--  ^^^^^ meta.tag.structure.div.start.html meta.directive.rustblade keyword.control.directive.rustblade
<!--          ^^^^^^ meta.directive.rustblade meta.embedded.expression.rustblade string.quoted.single.rustblade
<input type="checkbox" @checked(user.subscribed)> <button @disabled(!user.enabled)>
<!--                    ^^^^^^^ meta.tag.structure.input.void.html keyword.control.directive.rustblade
<!--                                                       ^^^^^^^^ meta.tag.structure.button.start.html keyword.control.directive.rustblade
<p @style({ 'color: red': has_error })></p>
<!--<~~~~----- keyword.control.directive.rustblade
<!--        ^^^^^^^^^^^^ string.quoted.single.rustblade
@method('PUT') @csrf
<!--<~------ keyword.control.directive.rustblade
<!--            ^^^^ keyword.control.directive.rustblade
<script>const user = @json(user);</script>
<!--                  ^^^^ meta.directive.rustblade keyword.control.directive.rustblade
<!--                       ^^^^ meta.embedded.expression.rustblade variable.other.rustblade
<div x-data="{ settings: @js(settings) }"></div>
<!--                      ^^ string.quoted.double.html meta.directive.rustblade keyword.control.directive.rustblade
@include('partials.member', { highlight: loop.first }) @includeWhen(is_admin, 'partials.admin-bar') @includeIf('x')
<!--<~------- keyword.control.directive.rustblade
<!--                                                    ^^^^^^^^^^^ keyword.control.directive.rustblade
<!--                                                                                                 ^^^^^^^^^ keyword.control.directive.rustblade
<!--                          ^^^^^^^^^ meta.embedded.expression.rustblade variable.other.rustblade
@extends('layouts.app') @section('title', 'Dashboard') @parent @endsection @yield('content') @show
<!--<~------- keyword.control.directive.rustblade
<!--                     ^^^^^^^ keyword.control.directive.rustblade
<!--                                      ^^^^^^^^^^^ string.quoted.single.rustblade
<!--                                                    ^^^^^^ keyword.control.directive.rustblade
<!--                                                            ^^^^^^^^^^ keyword.control.directive.rustblade
<!--                                                                        ^^^^^ keyword.control.directive.rustblade
<!--                                                                                          ^^^^ keyword.control.directive.rustblade
@sectionMissing('footer') @stack('scripts') @push('scripts') @endpush @prepend('scripts') @endprepend
<!--<~-------------- keyword.control.directive.rustblade
<!--                       ^^^^^ keyword.control.directive.rustblade
<!--                                         ^^^^ keyword.control.directive.rustblade
<!--                                                          ^^^^^^^ keyword.control.directive.rustblade
<!--                                                                   ^^^^^^^ keyword.control.directive.rustblade
<!--                                                                                       ^^^^^^^^^^ keyword.control.directive.rustblade
@pushOnce('scripts') @endPushOnce @fragment('results') @endfragment
<!--<~-------- keyword.control.directive.rustblade
<!--                  ^^^^^^^^^^^ keyword.control.directive.rustblade
<!--                               ^^^^^^^^ keyword.control.directive.rustblade
<!--                                                    ^^^^^^^^^^^ keyword.control.directive.rustblade
@props({ type: 'info' }) @aware({ color: 'gray' })
<!--<~----- keyword.control.directive.rustblade
<!--                      ^^^^^ keyword.control.directive.rustblade
<ul>@each('partials.user', users, 'user', 'raw|<li>No users</li>')</ul>
<!-- ^^^^ keyword.control.directive.rustblade
<!--                                           ^^^^ meta.embedded.expression.rustblade string.quoted.single.rustblade - meta.tag.inline.li.start.html meta.tag.structure.li.start.html
@production @endproduction @env(['local', 'stag*']) @endenv
<!--<~---------- keyword.control.directive.rustblade
<!--         ^^^^^^^^^^^^^ keyword.control.directive.rustblade
<!--                        ^^^ keyword.control.directive.rustblade
<!--                            ^ meta.embedded.expression.rustblade punctuation.section.brackets.begin.rustblade
<!--                                                 ^^^^^^ keyword.control.directive.rustblade
@auth @endauth @can('update', post) @endcan @cannot('delete', post) @endcannot
<!--<~---- keyword.control.directive.rustblade
<!--   ^^^^^^^ keyword.control.directive.rustblade
<!--            ^^^ keyword.control.directive.rustblade
<!--                                 ^^^^^^ keyword.control.directive.rustblade
<!--                                         ^^^^^^ keyword.control.directive.rustblade
<!--                                                                 ^^^^^^^^^ keyword.control.directive.rustblade
@component('alerts.box', { type: 'error' }) @slot('title') @endslot @endcomponent
<!--<~--------- keyword.control.directive.rustblade
<!--                                         ^^^^ keyword.control.directive.rustblade
<!--                                                        ^^^^^^^ keyword.control.directive.rustblade
<!--                                                                 ^^^^^^^^^^^^ keyword.control.directive.rustblade
@title('News & views') <p>@shout(name)</p>
<!--<~----- meta.directive.custom.rustblade entity.name.function.directive.custom.rustblade
<!--                       ^^^^^ entity.name.function.directive.custom.rustblade
<!--                             ^^^^ meta.embedded.expression.rustblade variable.other.rustblade
@php @endphp @lang('messages.welcome')
<!--<~--- invalid.illegal.unsupported-directive.rustblade
<!--  ^^^^^^ invalid.illegal.unsupported-directive.rustblade
<!--          ^^^^ invalid.illegal.unsupported-directive.rustblade
Not directives: user@example.com me@include(x) a.@if(x) @media (max-width: 600px) @click="open" @unknown
<!--                ^^^^^^^^ - meta.directive.rustblade
<!--                               ^^^^^^^^ - meta.directive.rustblade
<!--                                             ^^^ - meta.directive.rustblade
<!--                                                    ^^^^^^ - meta.directive.rustblade
<!--                                                                              ^^^^^^ - meta.directive.rustblade
<!--                                                                                            ^^^^^^^^ - meta.directive.rustblade
@ifx @endifx
<!--<---- - keyword.control.directive.rustblade
