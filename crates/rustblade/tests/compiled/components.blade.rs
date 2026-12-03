<x-alert kind="error" :message="Some(message.clone())" class="mb-4" data-id="7" />
<x-alert>Saved for {{ name }} &amp; co</x-alert>
<x-alert title="Tom &amp; Jerry" data-n="{{ count }}" disabled />
<x-card class="shadow">
    <x-slot:title>Settings for {{ name }}</x-slot>
    <p>Body</p>
    <x-slot:footer>Foot</x-slot>
</x-card>
<x-card>
    <x-slot:title>No footer</x-slot>
</x-card>
