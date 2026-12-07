@props({ type: 'info' })
<div {{ attributes.class({ 'alert': true, 'alert-success': type == 'success' }).merge({ role: 'alert' }) }}>
    {{ slot }}
</div>
