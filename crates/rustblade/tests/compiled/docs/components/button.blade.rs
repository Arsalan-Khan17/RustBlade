@props(['wide' => false])
<button {{ attributes.class([("btn", true), ("btn-wide", wide)]).merge([("type", "button")]) }}>{{ slot }}</button>