@if(user.role == 'admin')
    <p>Administrator</p>
@elseif(user.active && !user.banned)
    <p>Member</p>
@else
    <p>Inactive</p>
@endif
@unless(user.verified)
    <p>Please verify your email.</p>
@endunless
@isset(user.nickname)
    <p>Hi {{ user.nickname }}</p>
@endisset
@switch(user.role)
    @case('admin')
        <p>Can do anything</p>
        @break
    @case('editor')
    @case('author')
        <p>Can write</p>
        @break
    @default
        <p>Can read</p>
@endswitch
