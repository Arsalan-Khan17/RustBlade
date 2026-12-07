<!-- SYNTAX TEST "text.html.rustblade" "Components and slots"
<x-alert type="success" class="mb-4" data-id="7">
<!--<- meta.tag.component.rustblade punctuation.definition.tag.begin.html
<!--<~------- meta.tag.component.rustblade entity.name.tag.component.rustblade
<!--     ^^^^ meta.tag.component.rustblade entity.other.attribute-name.html
<!--          ^^^^^^^^^ meta.tag.component.rustblade string.quoted.double.html
<!--                                 ^^^^^^^ meta.tag.component.rustblade entity.other.attribute-name.html
<!--                                            ^ meta.tag.component.rustblade punctuation.definition.tag.end.html
</x-alert>
<!--<-- meta.tag.component.rustblade punctuation.definition.tag.begin.html
<!--<~~------- entity.name.tag.component.rustblade
<x-card><x-slot:title class="text-lg">Settings</x-slot></x-card>
<!--<~------ entity.name.tag.component.rustblade
<!--     ^^^^^^^^^^^^ entity.name.tag.component.rustblade
<!--                                  ^^^^^^^^ - meta.tag.component.rustblade
<!--                                            ^^^^^^ entity.name.tag.component.rustblade
<x-avatar :name="user.name" class="small" />
<!--      ^ meta.tag.component.rustblade meta.attribute.bound.rustblade punctuation.definition.attribute.bound.rustblade
<!--       ^^^^ meta.tag.component.rustblade entity.other.attribute-name.bound.rustblade
<!--             ^^^^ meta.tag.component.rustblade meta.embedded.expression.rustblade variable.other.rustblade
<!--                  ^^^^ meta.tag.component.rustblade meta.embedded.expression.rustblade variable.other.property.rustblade
<!--                        ^^^^^ entity.other.attribute-name.html
<!--                                      ^^ meta.tag.component.rustblade punctuation.definition.tag.end.html
<x-item :item='item' ::class="{ open: true }" />
<!--           ^^^^ meta.embedded.expression.rustblade variable.other.rustblade
<!--                 ^^^^^^^ entity.other.attribute-name.html - meta.attribute.bound.rustblade
<!--                            ^^^^ string.quoted.double.html - meta.embedded.expression.rustblade
<x-alert class="mb-{{ size }}"><x-menu-item>Home</x-menu-item> <x-forms.input/>
<!--                  ^^^^ meta.tag.component.rustblade meta.echo.rustblade variable.other.rustblade
<!--                            ^^^^^^^^^^^ entity.name.tag.component.rustblade
<!--                                                            ^^^^^^^^^^^^^ entity.name.tag.component.rustblade
<div>{{ attributes }}</div> <xylophone> <x->
<!--<~--- entity.name.tag.html - meta.tag.component.rustblade
<!--                         ^^^^^^^^^ - meta.tag.component.rustblade
<!--                                     ^^ - entity.name.tag.component.rustblade
