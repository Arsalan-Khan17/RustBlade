@props(['kind' => "info", 'message' => None::<String>])
<div {{ attributes.class([("alert", true), ("alert-error", kind == "error")]).merge([("role", "alert")]) }}>{{ message.as_deref().unwrap_or("") }}{{ slot }}</div>
