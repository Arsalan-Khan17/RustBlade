@props(['tone' => "info"])
<span {{ attributes.class([("badge", true), ("badge-warn", tone == "warn")]).merge([("role", "status")]) }}>{{ slot }}</span>
