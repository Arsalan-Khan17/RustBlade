@props({ kind: 'info', message: null })
<div {{ attributes.class({ 'alert': true, 'alert-error': kind == 'error' }).merge({ role: 'alert' }) }}>{{ message ?? '' }}{{ slot }}</div>
