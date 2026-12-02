@props(['label', 'value'])
<div @class({ 'stat': true, 'stat--zero': value == 0 })><span>{{ label }}</span> <strong>{{ value }}</strong></div>
