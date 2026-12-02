<h1>Invoice {{ number }}</h1>
@include('billing::partials.line', { item: 'Hosting' })
<x-billing::badge :paid="paid" />
