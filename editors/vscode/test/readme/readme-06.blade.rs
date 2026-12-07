<div @class({ 'card': true, 'active': user.active, 'disabled': !user.enabled })></div>
<p @style({ 'color: red': has_error, 'font-weight: bold': true })></p>
<input type="checkbox" @checked(user.subscribed)>
<button @disabled(!user.enabled)>Save</button>
