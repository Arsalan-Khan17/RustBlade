@props(['title'])
<div {{ attributes.merge({ 'class': 'card' }) }}>
<h3>{{ title }}</h3>
<x-badge :label="title" />
{{ slot }}
</div>
