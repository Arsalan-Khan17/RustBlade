@component('alerts.box', { type: 'error' })
@slot('title', null, { 'class': 'big' })
Oops & more
@endslot
@slot('footer', 'Fix <it>')
Something went wrong.
@endcomponent
@componentFirst(['alerts.missing', 'alerts.box'], { type: 'info' })
@slot('title')
Note
@endslot
@slot('footer', 'ok')
Plain
@endComponentFirst
