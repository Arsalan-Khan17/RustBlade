# RustBlade Syntax Specification

**Version:** 0.1-draft (Milestone 0 proposal)
**Status:** Approved by the project owner on 2026-12-02. Decisions **[D-n]** are recorded in §9.
**Canonical extension:** `.blade.rs`

The milestone named against each feature is the milestone that implements it. Nothing in this document is implemented yet. A feature counts as supported only once it has tests (COMPATIBILITY.md tracks this).

---

## 1. Lexical structure of a template

A template is UTF-8 text made of these constructs:

| Construct | Form | Notes |
|---|---|---|
| Text | anything else | Copied to the output unchanged. |
| Escaped echo | `{{ expr }}` | HTML-escaped unless the value is trusted HTML (§4). |
| Raw echo | `{!! expr !!}` | Trusted output only (§2.2). |
| Comment | `{{-- anything --}}` | Removed from the output. Does not nest. |
| Directive | `@name` or `@name(args)` | §5. Whitespace is allowed between the name and `(`. |
| Escaped `@` | `@@name` | Outputs `@name` literally. |
| Escaped echo | `@{{ … }}` | Outputs `{{ … }}` literally (for JavaScript frameworks). |
| Verbatim | `@verbatim … @endverbatim` | Contents are output unparsed. |
| Component tag | `<x-name …>`, `</x-name>`, `<x-name … />` | §7. |
| Slot tag | `<x-slot:name …>` or `<x-slot name="…">`, closed by `</x-slot>` or `</x-slot:name>` | §7.3. |

**Directive recognition.** `@` starts a directive only when all three hold:

1. the character before it is not alphanumeric, `_` or `.`, so `user@example.com` stays text. As in Blade, whose compiler matches `\B@`, this also means a directive glued to a word is text: `yes@endif` doesn't close anything, while `yes @endif`, `)@endif` and `}}@endif` do;
2. it is followed by an identifier `[A-Za-z_][A-Za-z0-9_]*`;
3. that identifier is a known directive (built in or registered).

An unknown `@word` is **text**. This keeps CSS `@media`, `@font-face`, Alpine `@click` and decorators intact. (`rustblade check` warns about an unknown `@word(…)` that looks like a directive call; see `docs/MIGRATION.md`.)

**Delimiters inside strings.** The lexer is string-aware inside echoes, directive arguments and bound attributes. `{{ '}}' }}` and `@if(name == ')')` lex correctly.

---

## 2. Output

### 2.1 Escaped output

```blade
<h1>{{ user.name }}</h1>
<p>{{ users[0].email }}</p>
```

Escaped output is the default. Strings are escaped as `&` → `&amp;`, `<` → `&lt;`, `>` → `&gt;`, `"` → `&quot;`, `'` → `&#039;`, as Laravel's `e()` writes them (since 0.7; before, `'` was `&#39;`). This is safe in element content and in **quoted** attribute values. It is not safe in unquoted attributes, `<script>`, `<style>` or URL contexts (see SECURITY.md §3).

How each value type prints:

| Value | Output |
|---|---|
| null | nothing (empty string) |
| bool | `1` / nothing, as PHP prints them **[D-4, revised 0.7]** |
| integer | decimal, e.g. `42`, `-7` |
| float | as PHP's `echo`: 14 significant digits, e.g. `1.5`, `1`, `0.3` for `0.1 + 0.2`, `1.0E+25`, `1.0E-5`; `NAN`, `INF`, `-INF` (0.7) |
| string | escaped text |
| trusted HTML | as is |
| list / map | **error**: "cannot print a list; use `@json(...)`" |

### 2.2 Raw output

```blade
{!! body !!}
```

**[D-1] Proposed (strict):** `{!! expr !!}` renders values that are **trusted HTML**. For any other value it is a render error:

> `{!! comment.body !!}` would print an untrusted string without escaping (users/show.blade.rs:12:5). Mark the value as trusted in Rust with `Html::trusted(..)`, or use `{{ }}`.

These values are trusted HTML:

- values the application wraps in `rustblade::Html` (standalone);
- markup passed with Laravel Rust's `View::with_html`;
- slots (`slot`, named slots);
- attribute bags;
- the output of `@json`, `@js` and helpers registered as returning HTML (`csrf_field()`, `vite(..)`);
- strings written in the template itself: a string literal, or a conditional choosing between string literals (`{!! on ? '<b>on</b>' : '' !!}`), which are as trusted as the template's own text (0.7, as Blade prints them).

Numbers and booleans print as `{{ }}` prints them. Blade's inline `@push('name', content)` prints its content by the same rule.

Escape hatch: `Engine::builder().raw_output(RawOutput::AllowStrings)` restores Blade's behaviour for migrated code. It is per engine, documented as dangerous, and reported by `rustblade check`.

---

## 3. Expression language

RustBlade expressions are deliberately small. They read data; they cannot change it, call methods on application data, or reach anything the application did not pass in or register. There is no `$` prefix.

### 3.1 Grammar

```ebnf
expression  = conditional ;
conditional = coalesce , { "?" , ( expression , ":" | ":" ) , coalesce } ;   (* PHP 8's rules, below *)
coalesce    = or_expr , { "??" , or_expr } ;              (* right-associative *)
or_expr     = and_expr , { "||" , and_expr } ;
and_expr    = equality , { "&&" , equality } ;
equality    = comparison , [ ( "==" | "!=" ) , comparison ] ;          (* non-associative *)
comparison  = unary , [ ( "<" | "<=" | ">" | ">=" ) , unary ] ;        (* non-associative *)
unary       = ( "!" | "-" ) , unary | postfix ;
postfix     = primary , { "." , ident | "?." , ident | "[" , expression , "]" | call_args } ;
call_args   = "(" , [ expression , { "," , expression } , [ "," ] ] , ")" ;
primary     = literal | ident | "(" , expression , ")" | list | map ;
list        = "[" , [ expression , { "," , expression } , [ "," ] ] , "]" ;
map         = "{" , [ entry , { "," , entry } , [ "," ] ] , "}" ;
entry       = ( ident | string ) , ":" , expression ;
literal     = string | integer | float | "true" | "false" | "null" ;
string      = "'" , { char | escape } , "'" | '"' , { char | escape } , '"' ;
escape      = "\\" , ( "\\" | "'" | '"' | "n" | "r" | "t" | "0" | "u{" , hex , { hex } , "}" ) ;
integer     = digit , { digit | "_" } ;                    (* fits i64 *)
float       = digit , { digit | "_" } , "." , digit , { digit | "_" } , [ exponent ] ;
ident       = ( letter | "_" ) , { letter | digit | "_" } ;
```

`a < b < c` and `a == b == c` are syntax errors that ask for parentheses. Calls (`call_args`) are only valid on helper names and built-in methods (§3.8).

**[D-2, revised in 0.7] Arithmetic, as Rust computes it.** `+ - * / %` work on numbers: two integers give an integer, with overflow and division by zero as errors and `/` truncating (`7 / 2` is 3); two floats give a float; an integer and a float don't mix, as in Rust (write `2.0` beside a float). `+` also joins two strings. PHP's `.` stays out: `'alert-' . $type` is `'alert-' + type`, or `alert-{{ type }}` in markup. Until 0.7, runtime templates had no arithmetic.

### 3.2 Precedence (tightest first)

| Level | Operators | Associativity |
|---|---|---|
| 1 | `.`, `?.`, `[ ]`, calls | left |
| 2 | `!`, unary `-` | prefix |
| 3 | `*` `/` `%` (0.7) | left |
| 4 | `+` `-` (0.7) | left |
| 5 | `<` `<=` `>` `>=` | none |
| 6 | `==` `!=` | none |
| 7 | `&&` | left |
| 8 | `\|\|` | left |
| 9 | `??` | right |
| 10 | `? :`, `?:` | see below |

`??` binds tighter than the conditional and looser than everything else, so `a ?? b || c` means `a ?? (b || c)`, and `a ?? b ? c : d` means `(a ?? b) ? c : d`, as in PHP.

**[R-2] The conditional operator, as PHP 8 has it** (0.4):
- `cond ? a : b` evaluates only the chosen branch; the condition uses RustBlade's truthiness (§3.7, D-5).
- `value ?: fallback` (also written `? :`) gives `value` when it's truthy, else `fallback`.
- The middle operand may be any expression, including a conditional: `a ? (b ? c : d) : e` and `a ? b ? c : d : e`.
- `a ?: b ?: c` chains. Any other conditional directly after another, such as `a ? b : c ? d : e`, is a syntax error that asks for parentheses, as PHP 8's is.

### 3.3 Evaluation order

Evaluation is strictly left to right. `&&`, `||`, `??` and the conditional short-circuit. Expressions have no side effects, except helper calls, which hosts must keep side-effect free (documented contract).

### 3.4 Values and types

`null`, `bool`, `int` (i64), `float` (f64), `string`, `list`, `map` (insertion-ordered), and `html` (trusted markup). The engine also provides opaque built-in values: `loop`, attribute bags and slots.

Rust data enters through `serde::Serialize` (§6). `u64` values above `i64::MAX` become floats, and the conversion is documented.

### 3.5 Property access and indexing

- `a.b` reads key `b` of map `a`.
- `a[expr]` reads a map by string key or a list by integer index. A negative index counts from the end (`items[-1]`).
- `a?.b` is optional access: if `a` is null, or `b` is missing, the result is null.
- Property access on a list is an error. Sizes come from Rust's `len()` method (§3.8); RustBlade 0.1's `.length` pseudo-property was replaced by it.

### 3.6 Missing values and null **[D-3]**

**Proposed: strict by default, with explicit leniency**, consistent with Laravel Rust's own behaviour ("references a variable that wasn't passed → 500").

| Situation | `.` / `[ ]` | `?.` | Left of `??` | `@isset(expr)` |
|---|---|---|---|---|
| Undefined variable | error | error | → right side | false |
| Missing map key | error | null | → right side | false |
| Access on null | error | null | → right side | false |
| List index out of range | error | null* | → right side | false |
| Value is null | null | null | → right side | false |
| Type error (e.g. `.name` on an int) | error | error | **error** | error |

\* `a?.[i]` is not in the grammar. Optional indexing is written `a[i] ?? x`.

`??` behaves like PHP's: any *missing* condition on its left-hand side, at any depth, yields the right-hand side. Type errors are never hidden.

Example: `{{ user.nickname ?? 'Guest' }}`.

Errors name the template, line and column, and the full path that failed, e.g. ``map `user` has no key `nickname` ``.

### 3.7 Comparison and truthiness

- `==` / `!=` compare values of the same type structurally. `int` and `float` compare numerically (`1 == 1.0`). Trusted HTML compares equal to a string with the same text. Values of different types are **unequal**. There is no coercion: `'1' == 1` is false.
- `<` `<=` `>` `>=` are defined for number–number and string–string (lexicographic by Unicode scalar value). Anything else is a **render error**, never a silent `false`.
- `!`, `&&` and `||` take truthiness and return `bool`.
- **Truthiness [D-5, revised 0.7]:** PHP's. Falsy values are `false`, `null`, `0`, `0.0`, `""`, `"0"`, `[]` and `{}`. Everything else is truthy, including `NaN`, `"0.0"`, and trusted HTML, attribute bags and slots, which are objects in Blade.

### 3.8 Helper functions and built-in methods

- `name(args)` calls a **registered helper**. Helpers live in their own namespace: a data variable named `url` never shadows the `url(..)` helper, and data values can never be called. Calling an unregistered name is an error that lists the registered helpers.
- Helpers are registered from Rust (`Builder::helper("money", |args: &[Value]| …)`). They receive values, not engine internals.
- **Methods follow Blade [D-6].** The attribute bag and slots expose Blade's own methods, with Blade's names (camelCase), taken from `Illuminate\View\ComponentAttributeBag`, `ComponentSlot` and the `InteractsWithData` trait:
  - attribute names must be valid HTML names (no whitespace, quotes, `<`, `>`, `/`, `=` or control characters). An invalid one, which can only come from a data map given to `merge`, is a render error (0.7). Blade prints it as it is; RustBlade doesn't, because it could close the tag;
  - attribute bag: `merge(map)`, `class(list|map)`, `style(list|map)`, `only(name|list)`, `except(name|list)`, `get(name, default?)`, `has(name|list)`, `hasAny(name|list)`, `missing(name)`, `whereStartsWith(prefix|list)`, `whereDoesntStartWith(prefix|list)`, `thatStartWith(prefix|list)` (alias), `first(default?)`, `onlyProps(list)`, `exceptProps(list)`, `isEmpty()`, `isNotEmpty()`, `all()`, `toHtml()`; and calling the bag directly, `attributes({ ... })`, is `merge`;
  - slot: `isEmpty()`, `isNotEmpty()`, `hasActualContent()`, `toHtml()`, and the property `attributes`.

  `attributes.prepends(value)` works as Blade's, as a default in `merge`: `attributes.merge({ 'data-controller': attributes.prepends('profile') })` appends a given `data-controller` to `profile`, as `class` is appended (0.7). Not available, because they need PHP closures or change the bag: `filter(callback)`, `hasActualContent(callable)`, `setAttributes`, `withAttributes`, array-style writes. Blade allows arbitrary PHP method calls on application objects. RustBlade cannot, because the spec forbids executing application methods, and there is no reflection.
- **Other values have Rust's standard methods [D-10].** Strings, numbers, lists and maps have a fixed set of Rust std methods, with Rust's names and Rust's behaviour, because each one calls the std method it is named after:

  | Value | Rust type | Methods |
  |---|---|---|
  | string | `str` | `len()` (bytes), `is_empty()`, `to_uppercase()`, `to_lowercase()`, `to_ascii_uppercase()`, `to_ascii_lowercase()`, `trim()`, `trim_start()`, `trim_end()`, `contains(s)`, `starts_with(s)`, `ends_with(s)`, `replace(from, to)`, `to_string()` |
  | integer | `i64` | `abs()`, `pow(n)`, `min(n)`, `max(n)`, `signum()`, `to_string()` |
  | float | `f64` | `abs()`, `round()`, `floor()`, `ceil()`, `trunc()`, `fract()`, `min(x)`, `max(x)`, `signum()`, `to_string()` |
  | list | `Vec` | `len()`, `is_empty()`, `first()`, `last()`, `get(i)`, `contains(x)`, `join(sep)` (a list of strings) |
  | map | map | `len()`, `is_empty()`, `contains_key(k)`, `get(k)` |

  - An `Option` result (`first()`, `get(..)`) is null when Rust would give `None`, so `items.first() ?? 'none'` works.
  - What Rust wouldn't compile is a render error: `round()` on an integer, `min` between an i64 and an f64, `join` on a list of numbers.
  - Overflow is an error, not a panic or wrap (`i64::MIN.abs()`).
  - Methods take no closures, so there is no `map`/`filter`; compute those in Rust.
  - An unknown method is an error that lists the type's methods.
- Core helpers that ship with the engine: `json(v)` (returns a string), `format(spec, args…)`, and PHP's `number_format(number, decimals?, decimal_separator?, thousands_separator?)` and `round(number, places?)` (0.7).
  - **`number_format` and `round` are PHP's**, with PHP 8.4's rounding (halves away from zero, decided in floating point, so `round(1.005, 2)` is `1.01`), checked against PHP 8.5 on 17,620 values (`tests/php-numbers`). An integer keeps all its digits in `number_format`, as in PHP; `round` returns a float, as in PHP.
  - **`format` is Rust's `format!` at render time [D-10]**, for example `format('{:.2}', price)` or `format('{:>8} {}', qty, unit)`.
  - It supports positional `{}` and `{0}`, fill and alignment, `+`, `#`, `0`, width, precision, and the types `x X o b e E`.
  - The value is formatted by std with the same flags, so the output is what `format!` prints: `tests/format.rs` checks every form against the macro.
  - Not supported: named or inline arguments, `width$` and `.*`, and `{:?}`. Width and precision are limited to 1,000.
  - Like `format!`, an unused argument is an error. Null is an error too: Rust has no null, so give a default with `??`.
- RustBlade 0.1's helpers `upper`, `lower` and `length` became `to_uppercase()`, `to_lowercase()` and `len()` in 0.2. Calling an old name is an error that names its replacement. (`number_format` was removed in 0.2 and is back in 0.7, as PHP's.)
- Framework helpers (`url`, `asset`, `config`, `old`, `csrf_token`, `vite`, …) are registered by the adapter (§5.10).

---

## 4. Contexts and data

- **Standalone:** `engine.render("users.index", &data)` where `data: impl Serialize` serialises to a map, or `context! { user, title => "Users" }`.
- **Laravel Rust:** the adapter builds the context from `Template::data_layers()`: shared < request < view < markup (markup becomes trusted HTML).
- **Scopes:** a stack. `@foreach` introduces `loop` and its loop variables. As in PHP, the loop variables keep their last values after `@endforeach` (0.7; compiled templates, where `@foreach` is a Rust `for` loop, don't). Includes see the caller's scope plus their extra data (§5.6). Components see only their own data plus globals (§7.6).
- **Reserved names:** `loop` (inside loops), `slot` and `attributes` (inside components). Method names on built-in values are Blade's camelCase names (§3.8). Data with these names is shadowed in those scopes.

---

## 5. Directives

### 5.1 Conditionals (M2)

```blade
@if(user.active && user.role == 'admin')
    …
@elseif(user.admin)
    …
@else
    …
@endif

@unless(user.verified) … @endunless
@isset(user.nickname) … @endisset      {{-- defined and not null --}}
@isset(user.nickname, user.email) …    {{-- every value, as PHP's isset(a, b) --}}
@empty(user.posts) … @endempty         {{-- missing or falsy --}}
```

`@empty` **with** arguments is a conditional. `@empty` **without** arguments is only valid as the `@forelse` separator.

```blade
@switch(user.role)
    @case('admin')
        Administrator
        @break
    @case('editor')
    @case('author')
        Writer
        @break
    @default
        Reader
@endswitch
```

**[D-7, revised 0.7] Fall-through, as in PHP.** A case without a final `@break` goes on into the next case's body, and the last case into `@default`'s; adjacent `@case`s therefore share a body. A `@break` inside a case (in an `@if`, say) leaves the switch. The first label must be a `@case`: Blade's compiled PHP fails when `@default` comes first, so RustBlade refuses it.

### 5.2 Loops (M2)

```blade
@foreach(users as user) … @endforeach
@foreach(settings as key => value) … @endforeach

@forelse(users as user)
    <li>{{ user.name }}</li>
@empty
    <li>No users</li>
@endforelse

@break            @break(loop.iteration > 10)
@continue         @continue(user.hidden)
```

- Iterating a list yields its elements. Iterating a map yields values, or `key => value` pairs, in insertion order. Iterating a string, number, bool or null is an **error**.
- `@for` and `@while` (0.7) are in §5.2a. Every loop counts toward the iteration budget below, so an endless one stops with an error.
- `@break` inside a `@case` leaves the `@switch`; `@continue` inside a `@switch` continues the enclosing loop. (In PHP, `continue` in a `switch` acts like `break`; RustBlade does what the template says.)
- Every iteration of every loop counts toward the render's iteration budget (default 1,000,000; `Builder::max_loop_iterations`).
- `loop` metadata follows Blade (verified against `ManagesLoops.php`):

| Field | Meaning |
|---|---|
| `loop.index` | **0-based** position |
| `loop.iteration` | **1-based** position |
| `loop.remaining` | items left after this one |
| `loop.count` | total items |
| `loop.first`, `loop.last` | bool |
| `loop.even`, `loop.odd` | by `iteration` (the first item is odd) |
| `loop.depth` | 1 for the outermost loop |
| `loop.parent` | the enclosing loop's `loop`, or null |

### 5.2a `@for` and `@while` (0.7)

`@for` has **Rust's syntax**, not Blade's C-style `@for($i = 0; $i < 10; $i++)` (`rustblade migrate` rewrites that):

```blade
@for(i in 0..3) {{ i }} @endfor                      {{-- 0 1 2 --}}
@for(i in 1..=n) … @endfor                           {{-- 1 to n --}}
@for(i in (1..=10).rev()) … @endfor                  {{-- 10 down to 1 --}}
@for(i in (0..10).step_by(3)) … @endfor              {{-- 0 3 6 9 --}}
@for(item in items) … @endfor                        {{-- each item of a list --}}
@for(_ in 0..3) … @endfor                            {{-- three times --}}
```

- A range's bounds are integers. `.rev()` and `.step_by(n)` (n positive) follow the range in parentheses, in any order, and apply in order, as in Rust. A range is counted, not built, so `0..10_000_000_000` stops at the iteration budget instead of using memory.
- The loop variable ends with the loop, as in Rust. `@for` has no `loop` variable; inside it, `loop` is the enclosing `@foreach`'s.
- `@while(condition) … @endwhile` tests the condition before each iteration, as in Blade. It ends when the condition is false, at `@break`, or with an error at the iteration budget.
- `@break` and `@continue`, with or without a condition, work in both.
- Compiled templates: `@for(pattern in iterable)` is Rust's `for` (a place such as `items` is borrowed, as `@foreach` borrows it), and `@while(condition)` is Rust's `while`.

### 5.2b `@code` (0.7)

`@code` is RustBlade's `@php`: `@code(…)` inline, or `@code … @endcode` as a block. In runtime templates it holds **assignments**, separated by `;` as in Rust:

```blade
@code(total = 0)
@foreach(items as item)
    @code(total += item.price * item.qty)
@endforeach
@code
    let mut shipping = 5;
    shipping *= 2;
@endcode
<p>{{ total + shipping }}</p>
```

- A statement is `name = value`, `let name = value` or `let mut name = value` (`let` is optional), or `name op= value` with `+=`, `-=`, `*=`, `/=` or `%=`. The value is any expression; `op=` applies the operator to the current value, as §3.1's arithmetic does.
- A loop variable of that name is updated in place. Any other name is set for the rest of the view: its layout and the views it includes afterwards see it, as a PHP variable set in `@php`. An included view gets a copy, as PHP's `include` does, so what it assigns stays inside it. A component's view has its own variables.
- `loop`, `attributes`, `slot` and the gate's variable can't be assigned.
- The block's code is read as it is, like `@verbatim`'s: `{{`, `@` and braces inside aren't template syntax.
- Compiled templates: `@code` holds **Rust statements**, checked by the compiler. A name a `let` binds is a variable for the rest of the block it is in (`@code(let mut total = 0)`, then `@code(total += price)` in a loop); with `#[derive(Template)]`, such a name is the variable, not `self.name`.

### 5.3 Conditional attributes (M2)

```blade
<div @class({ 'p-4': true, 'active': user.active, 'disabled': !user.enabled })></div>
<div @style({ 'color: red': has_error, 'font-weight: bold': true })></div>
<input type="checkbox" @checked(user.subscribed)>
<option @selected(role == 'admin')>   @disabled(x)   @readonly(x)   @required(x)
```

`@class` emits `class="…"` with the truthy keys in source order. If none are truthy it emits `class=""` (Blade's behaviour). `@style` joins its truthy keys with `; ` and ends with `;`. Keys are escaped. `@checked(x)` and the others emit the bare attribute name when `x` is truthy, and nothing otherwise.

### 5.4 Comments, escapes, verbatim (M2)

```blade
{{-- not rendered --}}
@@if           → @if
@{{ name }}    → {{ name }}
@verbatim {{ this.is.not.parsed }} @endverbatim
```

### 5.5 JSON (M2)

`@json(value)` outputs what Blade's `@json` outputs, byte for byte (0.7): PHP's `json_encode` with `<`, `>`, `&` and `'`, and `"` inside strings, written as `\u003C`-style escapes (`JSON_HEX_TAG | JSON_HEX_AMP | JSON_HEX_APOS | JSON_HEX_QUOT`), `/` as `\/`, characters outside ASCII as `\u00e9`-style escapes, and floats as PHP writes them. It is safe inside `<script>` and inside **single-quoted** attributes. It is **not** safe inside a double-quoted attribute, because the JSON's own quotes would end the attribute; use `@js` there. `@js(value)` outputs what Laravel's `Js::from` outputs (0.7; until then Laravel Rust's `` JSON.parse(`…`) `` form): a string as `'…'`, a list or map as `JSON.parse('…')` (`[]` and `{}` when empty), numbers, booleans and `null` as they are, with every quote and markup character escaped inside, so it is safe in `<script>` and in **double-quoted** attributes. It is **not** safe in a single-quoted attribute (`onclick='go(@js(x))'`): the `'` it writes around a string, or after `JSON.parse(`, ends the attribute value, and data with spaces and `=` can then add attributes such as `onfocus`. Laravel's `Js::from` writes the same quotes. `rustblade check` warns about it (0.7.1; until then this section wrongly said either quote style was safe). Both are verified in Chromium, Firefox and WebKit by `tests/browser` (SECURITY.md §10).

### 5.6 Includes (M3)

**`@each('view', items, 'item', 'empty')`** (0.4) renders `view` once per item, as Laravel's `renderEach`. The view sees only `key` (a list's index or a map's key), the item under the given name, and shared data, not the caller's variables. When `items` is empty it renders the `empty` view, or prints the text after `raw|` (`'raw|<p>None</p>'`) as it is; that text must be written in the template, because it isn't escaped.

```blade
@include('partials.header')
@include('partials.user-card', { user: user, compact: true })
@includeIf('partials.optional', { … })
@includeWhen(user.admin, 'partials.admin-bar', { … })
@includeUnless(user.admin, 'partials.guest-bar')
@includeFirst(['custom.header', 'partials.header'], { … })
```

- **Inheritance:** the included view sees the caller's whole current scope, including loop variables (as in Blade).
- **Precedence:** explicit data > caller scope > globals.
- **Isolation:** includes cannot write back into the caller's scope.
- **Data** must be a map. The view name must be a string (`@includeFirst`: a list of strings).
- **Missing template:** an error at the `@include`, naming the files tried, except for `@includeIf` (renders nothing) and `@includeFirst` (tries each name, then errors: "none of the views exist: a, b").
- **No layouts in includes:** an included view can't `@extends` a layout; that is an error. Sections and pushes defined in an included view do count, as in Blade.
- **Recursion:** recursion is allowed (useful for trees) but bounded by the render's nesting budget: blocks, includes and layouts **together**, default 64 (`Builder::max_depth`, SECURITY.md §6). Exceeding it is an error that lists the chain of views.
- **Errors** inside an included view point into that view and carry notes such as `included from users.index:12`.
- **Whitespace:** an included view's output is inserted as is, including its final line break (as in Blade).
- The view name may be any string expression; it is resolved through the same finder rules as top-level views (§10).

**`@component('view', data?) … @endcomponent`** and **`@componentFirst([views], data?) … @endComponentFirst`** (0.4), with **`@slot('name') … @endslot`**, `@slot('name', value)` and `@slot('name', null, { attributes })`: Blade's directive form of components, as Laravel's `ManagesComponents`. `view` is a view name (not under `components/`); it renders in a scope of its own with the data, `slot` (the trimmed content) and the named slots, which override data of the same name. A block slot is a slot with `attributes`; an inline slot is the value itself.

### 5.7 Layouts (M3)

Child:

```blade
@extends('layouts.app')

@section('title', 'Dashboard')

@section('sidebar')
    @parent
    <p>Extra link</p>
@endsection

@section('content')
    <h1>Dashboard</h1>
@endsection
```

Layout:

```blade
<title>@yield('title', 'My App')</title>
@section('sidebar')
    <a href="/">Home</a>
@show
@yield('content')

@hasSection('sidebar') … @endif
@sectionMissing('footer') … @endif
```

- `@extends` must appear at the top level of the template, not inside a directive block, at most once.
- `@extends('layouts.app', { shadow: true })` passes data to the layout, as Blade's second argument does. The map is evaluated after the child renders, in its scope, and its keys sit over the child's variables in the layout. Violations are parse errors (this fixes the hoisting problem seen in rustlavel-view).
- Child sections are rendered in the child's scope, eagerly, in source order. Sections inside `@if` therefore work at render time. The layout receives the same data as the child.
- **The first definition of a section wins**, as in Blade: the most derived template's content is kept, and a later definition (a parent layout's, or a repeat in a loop) only fills its `@parent`.
- Content outside sections in an extending template prints before the layout, as in Blade, which compiles `@extends` to a render of the layout at the end of the child (0.7; until then RustBlade discarded it). `rustblade check` warns when that content is not whitespace. Blank lines between sections print too, as in Blade.
- `@hasSection('x')` and `@sectionMissing('x')` test the section's content, as Blade's `! empty(trim(…))` does: a section that is empty, white space or `0` is missing (0.7).
- `@section('x', expr)`: the inline form is escaped like `{{ }}`.
- `@parent` inserts the parent layout's content for the same section. `@show` ends a section in a layout and yields it immediately. `@parent` produces output, so on its own line it keeps its line break, like `@yield`.
- `@parent` and `@stack` are structured markers in the output, not placeholder strings as in Blade, so template data can't forge them.
- Multi-level inheritance is supported (`page → layouts.admin → layouts.app`). Extends cycles are errors. Depth counts toward the render depth limit.
- Because sections render eagerly, a `@yield` inside the section it names just prints that section's earlier content (or the default). It can't recurse, so no detection is needed.

**`@stop`, `@append` and `@overwrite`** (0.4) are Blade's other ways to end a section block, with Laravel's meaning: `@stop` is `@endsection`; `@append` adds the content after the section's content so far; `@overwrite` replaces it, even a child's definition when it is in the layout. Compiled templates take `@stop` only.

### 5.8 Stacks and once (M3)

```blade
@push('scripts') <script src="/a.js"></script> @endpush
@prepend('scripts') <script src="/first.js"></script> @endprepend
@pushOnce('scripts') <script src="/chart.js"></script> @endPushOnce
@once … @endonce

@stack('scripts')
```

`@stack` prints what has been pushed **before** it, as in Blade (0.7; until then RustBlade filled stacks after the whole render). A page renders before its layout, so a layout's stacks hold the page's pushes, including those from its partials and components; a push from a view rendered after the `@stack` doesn't reach it.

`@push('name', content)` and `@prepend('name', content)`, Blade's inline form, push `content` without a closing directive; it prints as `{!! !!}` prints it (0.7).

- Order: prepends, newest first (as in Blade), then pushes in order.
- `@once` and `@pushOnce('stack')` are keyed by their source location, per render; `@pushOnce('stack', key)` and `@prependOnce('stack', key)` by the key.
- `@pushIf(condition, 'stack') … @endPushIf` pushes when the condition is truthy.
- A `@stack` nobody pushed to prints nothing.

### 5.9 Fragments (M5)

```blade
@fragment('results')
    @foreach(users as user) <li>{{ user.name }}</li> @endforeach
@endfragment
```

A normal render outputs the contents in place. Rendering only the fragment uses `RustBlade::render_fragment(view, "results", &context)` standalone, or Laravel Rust's `view(..).fragment("results")` / `fragment_if(..)`. The whole view still renders, including its layouts and sections, so the fragment sees the same data as in a full page; only the fragment's output is returned. The first matching fragment is used. A missing fragment is an error naming it.

### 5.10 Framework directives and helpers (M5, via the host's registered helpers)

The directives call helpers by name. `rustblade-laravel` registers the helpers for each render from Laravel Rust's `Template`; standalone, register your own with `Builder::helper` or `RenderRequest::helper`.

| Directive / helper | Output | Laravel Rust source |
|---|---|---|
| `@csrf` (calls `csrf_field()`), `csrf_token()` | hidden `_token` input (Laravel Rust's markup) / the token | `Template::session()`; without a session, an error worded as Laravel Rust's |
| `@method('PUT')` | hidden `_method` input | core, no helper |
| `@error('email') {{ message }} @enderror`, `@error('password', 'login')` | the field's first validation message, bound to `message`; supports `@else` | `errors` / `form_errors[form]` from the data layers (view, then request, then shared) |
| `old('email', default)` | old input | `Template::old_input()`, then `Session::old` |
| `@session('status') {{ value }} @endsession` | the session value, bound to `value`; supports `@else` | `Session::get` |
| `@vite(['resources/js/app.ts'])` (calls `vite(..)`), `vite_react_refresh()` | asset tags (trusted HTML) | `laravel::view::vite`, `vite_react_refresh` |
| `url(path)`, `vendor_asset(namespace, path)` | URLs | `laravel::url::to`, `vendor_asset` |
| `csp_nonce()` | the request's nonce, or null | `laravel::view::csp_nonce` |
| `head()` | head metadata tags | `laravel::head::render` |
| `app_name()`, `app_url()` | strings | `Template::config()` |
| `asset(path)` | the path's URL | `laravel::url::to`: Laravel Rust serves `public/` at the root and has no `ASSET_URL`, so this is Laravel's `asset()` without `ASSET_URL` |
| `config(key, default?)` | `app.name`, `app.url`, `app.env` (string) or `app.debug` (bool); for any other key, the default, or an error without one | `Template::config()`. Only these keys: the configuration also holds secrets such as `APP_KEY` |

**`route(name, parameters = [], absolute = true)` [R-7]** (0.4): Laravel's URL for a named route.
- **In Laravel Rust,** routes are named by their handlers, so Blade's names map to handlers: `BladeEngine::route_handlers(RouteHandlers::new().add("articles.show", handlers::articles::show))`. The URL is Laravel Rust's (`laravel::url::route`), from its own route table, on the request's scheme and host; Laravel Rust encodes a space in the query string as `+`.
- **Elsewhere,** the names are registered with their URIs: `Builder::routes(Routes::new().add("articles.show", "/articles/{article:slug}"))`, with the rules below.
- **Compiled templates** take `route(…)` with one to three arguments; parameters are written as Laravel Rust takes them: one value, a tuple `(a, b)`, or `[("tag", tag)]`; a model through `rustblade::compiled::model(&post)`. Routes come from `rustblade::compiled::set_routes(..)` or `RouteHandlers::use_in_compiled_templates`. A missing route fails the render (`compiled::last_error` has the message).
- The URL generation is a port of Laravel 13.45's `RouteUrlGenerator`: `{name}`, `{name?}` and `{name:field}` placeholders, named parameters, positional parameters filling the remaining placeholders, the query string for the rest (`http_build_query`, RFC 3986), the same encoding, relative URLs with `absolute = false`, and Laravel's error messages (`Route [x] not defined.`, `Missing required parameter for …`).
- Parameters: a list is positional, a map is named (PHP's array), and a scalar is one positional parameter (`Arr::wrap`). A map *inside* the parameters is a model: its `id` fills the placeholder, or the field `{name:field}` names. A model passed directly goes in a list, `route('articles.show', [article])`, which is what `rustblade migrate` writes for `route('…', $model)`.
- Not supported: domain routes, `URL::defaults`, route keys other than `id` (except through `{name:field}`), signed URLs.
- `crates/rustblade/tests/routes.rs` checks 43 cases against Laravel's output.

**`@can`, `@cannot`, `@canany`, `@auth`, `@guest`** (0.4), with `@elsecan`, `@elsecannot`, `@elsecanany`, `@elseauth`, `@elseguest`, `@else` and `@elseif`: Blade's authorization directives, answered by a `Gate` that the application fills in Rust before rendering (`RenderRequest::gate`, `rustblade_laravel::share_gate`, or `__gate` for `view!`). Laravel asks its gate while rendering; Rust policies are typed and, in Laravel Rust, asynchronous, so the application asks first. A question the gate wasn't asked (ability and arguments, arguments matched by value), or a missing gate, is a render error. The gate is read only from the render's shared data, where those three put it: a `__gate` in the template's own data, or in a map passed to `@include`, is ignored, because data can come from users (0.7). Arguments are wrapped as Laravel's `Arr::wrap` does. The `gate` conformance page is byte-identical with Laravel's.

**Not available in the adapter:**

- `feature(..)`, `date`/`for_humans` filters: not offered yet.

A framework directive whose helper isn't registered (for example `@csrf` standalone) is a render error that names the missing helper.

### 5.10b Environment (0.4)

`@env('local')`, `@env('staging', 'production')`, `@env(['local', 'dev*'])` and `@production` are conditionals on Laravel's `app()->environment()`, with `Str::is`'s `*` wildcard; `@else` and `@elseif` work inside them, and they end with `@endenv` and `@endproduction`. The environment is `Builder::environment(..)`, or the `APP_ENV` environment variable, or `production`, as in Laravel's `config/app.php`. The Laravel Rust adapter sets it from `app.env`.

### 5.10a Custom directives [R-6] (0.4)

Laravel applications register directives with `Blade::directive`, whose callback returns PHP code. RustBlade can't run that code, so the application registers what the directive does, in Rust, in one of the two ways applications use `Blade::directive`:

| Laravel | RustBlade | Template |
|---|---|---|
| `Blade::directive('svg', fn ($e) => "<?php echo svg($e); ?>")` | `Builder::directive("svg", \|args\| …)` | `@svg('logo', 'w-4')` prints the function's result as `{{ }}` does: escaped, unless it is trusted `Html`. `@svg` without parentheses calls it with no arguments. |
| `Blade::directive('title', fn ($e) => "<?php \$title = $e ?>")` | `Builder::assign_directive("title", "title")` | `@title('Articles')` sets `title` and prints nothing. The rest of the template, its layout and the views it includes afterwards see it, as they see a PHP variable in Blade. A line holding only it is removed (D-8). |
| `Blade::if('disk', fn ($name) => …)` (0.5) | `Builder::if_directive("disk", \|args\| Ok(…))` | `@disk('local')` … `@elsedisk('s3')` … `@else` … `@enddisk`, and `@unlessdisk('local')` … `@enddisk`: an `@if` on the function's `bool`. `@elseif` and `@else` work inside, as in Blade, where all four compile to PHP's `if`. Without parentheses the function gets no arguments. Lines holding only these directives are removed, as `@if`'s are (D-8). |

- As in Blade, `@name` is a directive only when it's registered; otherwise it's text. `@@name` prints `@name`.
- Names are case-sensitive. Blade's own directive names can't be registered.
- A variable set inside `@foreach` lasts until the loop ends (in PHP it outlives the loop).
- Compiled templates don't take custom directives: call a Rust function in `{{ }}` instead.
- A condition named `disk` also makes `@unlessdisk`, `@elsedisk` and `@enddisk`. A name for which one of these would be Blade's own (such as `ComponentFirst`, which would make `@endComponentFirst`) can't be registered. Unlike Blade, `@endif` doesn't close `@disk`: as with `@can` and `@auth`, only `@enddisk` does.
- An error from the function names the directive: ``"`@disk`: <message>"``.

### 5.11 Not supported (by design)

`@php`/`@endphp` and `<?php` are parse errors whose help points at `@code` (§5.2b). Also unsupported: `@inject`, `@use`, and `@lang`/`@choice` (Laravel Rust has no localisation to connect them to). The full list is in COMPATIBILITY.md.

---

## 6. Whitespace **[D-8]**

**Revised in 0.7: exactly Blade's whitespace**, byte for byte (checked against Laravel in `tests/laravel-conformance`, where every case that isn't a documented difference is byte-identical). Until 0.7, a line holding only structural directives was removed entirely. Blade's rules come from PHP:

- **The line break right after a directive or a component tag is removed**, as PHP removes the line break after Blade's compiled `?>`. Only one, and only directly after it: `@endif` followed by spaces and a line break keeps both. Indentation before a directive stays, so `    @if(x)` on its own line leaves its four spaces.
- **Exceptions, as Blade compiles them:** `@class` and `@style` end inside the attribute's quotes, `@extends` compiles to nothing, and an opening `<x-slot>` tag ends with a space, so each keeps the line break after it.
- **Echoes and comments keep theirs**: Blade compiles an echo so that its line break survives, and removes a comment without touching the line break after it. A comment between a directive and a line break is no text, so `@endif{{-- note --}}` followed by a line break loses it.
- **Every view's output starts without white space**: Laravel's PHP engine returns `ltrim()` of each view's output, so a page, layout, include or component never begins with spaces or line breaks.
- **A template that extends a layout** prints its output outside sections, then a line break, then the layout, as Blade appends the layout's render after a line break; the line break goes when the template ends with a directive and nothing after it (PHP drops it after `?>`).
- `@verbatim` blocks are copied as they are.

---

## 7. Components (M4)

### 7.1 Resolution

| Tag | View, first match wins |
|---|---|
| a Rust component registered under the name | its `Component::view()` (§7.7) |
| `<x-alert>` | `components.alert`, then `components.alert.index`, then `components.alert.alert` |
| `<x-forms.input>` | `components.forms.input` (then `….index`, `….input`) |
| `<x-billing::invoice>` | `billing::components.invoice` (then `….index`, `….invoice`) |
| `<x-dynamic-component :component="name">` | the same rules, with `name` computed at render time; `component="name"` (no colon) names it in the tag, as in Blade (0.7) |

An unknown component is an error at the tag that lists the views tried. A component's view can't `@extends` a layout. Both of Blade's prefixes are recognised: `<x-alert>` and `<x:alert>`, `<x-slot:title>` and `<x:slot:title>` (0.7). As in Blade, `<x-` followed by a letter is always read as a component tag, even inside `<script>`.

### 7.2 Attributes and props

```blade
<x-alert type="success" title="Hi {{ name }}" :user="user" class="mb-4" disabled ::class="{ open }" @click="go()" {{ attributes }} />
```

| Form | Meaning |
|---|---|
| `name="text {{ expr }}"` | as in Blade: the literal text as written, with each `{{ }}` part escaped (trusted HTML isn't). The value is a string that is already escaped ([`Html::escaped_text`](https://docs.rs/rustblade-core)): the bag and `{!! !!}` print it as it is, while `{{ title }}` escapes it again, so `title="Tom &amp; Jerry"` shows `Tom &amp;amp; Jerry` in the page source, exactly as on a Laravel page. Comparisons, methods and helpers treat it as the string it holds (0.7) |
| `:name="expr"` | the expression's value, of any type, as the prop. In the bag a string is escaped once, as Blade's `sanitizeComponentAttribute` does, so `{{ attributes.get('name') }}` escapes it again (0.7) |
| `::name="text"` | the literal attribute `:name="text"`, passed through for JavaScript frameworks |
| `name` (bare) | `true` |
| `@click="…"`, `wire:model="…"`, `x-on:click="…"` | ordinary literal attributes |
| `{{ attributes }}` inside the tag | forwards another attribute bag's attributes |

Values must be quoted. Attribute names may contain letters, digits, `_ - : . @`.

**[D-9] Prop names follow Blade:** every attribute is available in the component's view under its camelCase name (`user-id="1"` → `userId`; Blade's `Str::camel`). `@props` matches by that name. `<x-slot:user-info>` becomes the slot variable `userInfo`. Attributes that aren't props keep their original names in `attributes` (`data-id` stays `data-id`).

Inside the component:

```blade
@props(['user'], { type: 'info', message: null })

<div {{ attributes.class({ 'alert': true, 'alert-success': type == 'success' }).merge({ role: 'alert' }) }}>
    {{ message ?? slot }}
</div>
```

- `@props([required], { defaults })`: the forms are `@props({ … })`, `@props([…])` and `@props([…], { … })`. Declared props leave `attributes`; a missing prop takes its default (evaluated in the component). A missing required prop is an error at the `@props`, noting where the component was used. It must be at the top level of the view.
- Because there is no string concatenation **[D-2]**, Blade's `'alert-'.$type` is written with `class({ … })` conditions, as above, or as `class="alert alert-{{ type }}"` on an element.
- **Printing the bag** (`{{ attributes }}`, as Blade prints it): `name="value"`, trimmed (PHP's `trim`, as Blade does). Values from quoted and bound attributes are already escaped and print as they are; other strings (merge defaults) are escaped; trusted HTML only has its `"` escaped. `true` prints `name="name"` (`name=""` for `x-data` and `wire:` attributes). `false` and `null` are left out. A list or map is an error.
- **Merging** (`merge`, `class`, `style`, and calling the bag: `attributes({ … })`) follows Blade's `ComponentAttributeBag::merge`:
  - `class` and `style` append to their defaults, defaults first, with duplicates dropped as whole strings; style values end with `;`;
  - other attributes replace their defaults;
  - the defaults' keys come first, in their order, then the remaining attributes.
- **Methods** (D-6, Blade's names): `merge`, `class`, `style`, `only`, `except`, `onlyProps`, `exceptProps`, `whereStartsWith`, `thatStartWith`, `whereDoesntStartWith`, `get`, `has`, `hasAny`, `missing`, `first`, `isEmpty`, `isNotEmpty`, `all`, `toHtml`.
- **Appendable defaults** (0.7): a default written `attributes.prepends(value)` is appended to as `class` is: `default given`, a repeated value printed once. `prepends` anywhere else is an error that says where it goes.
- **Not available:** `filter` (needs a PHP closure) and `setAttributes`. Each is an error that says so.
- `attributes.name` and `attributes['data-id']` read one attribute. A missing one is an error (D-3); `attributes.get('name')` returns null instead.

### 7.3 Slots

```blade
<x-card>
    <x-slot:title class="text-lg">Dashboard</x-slot>
    <p>Card content</p>
    <x-slot name="footer">Footer</x-slot:footer>
</x-card>
```

- Inside `card`: `{{ title }}`, `{{ title.attributes }}`, `{{ slot }}`, `{{ footer }}`. Slots are trusted HTML, so they are not escaped twice.
- Slot methods: `isEmpty()`, `isNotEmpty()`, `hasActualContent()` (ignores whitespace and HTML comments) and `toHtml()`.
- A slot that wasn't passed is undefined: use `@isset(actions)` or `actions ?? …`.
- **Like Blade, slot content is trimmed.**
- Slot content renders in the **caller's** scope, before the component's view, so it sees the caller's variables (including `loop`). `<x-slot>` tags may sit inside `@if` and loops in the component's content.
- A slot opened with `name="x"` closes with `</x-slot>` or `</x-slot:x>`; `</x-slot:y>` is an error. Named slots nest: a slot may contain components with slots of their own.
- `@break` and `@continue` can't reach a loop outside the component.
- `@stack` and `@parent` markers inside slot content are dropped: the slot is plain markup. Pushes made inside slot content do reach their stacks.

### 7.4 `@aware`

`@aware({ color: 'gray' })` or `@aware(['color'])`. The value comes from, in order:

1. the attribute passed to this component;
2. otherwise, the nearest enclosing component that was **passed** that attribute;
3. otherwise, the default (or null).

As in Blade, a parent's `@props` defaults are not visible to `@aware`. Enclosing components include those whose slot content is rendering (Blade's component stack).

### 7.5 Nesting

Components nest within the render's nesting budget (64 levels across blocks, includes, layouts and components). Tested on a 1 MiB stack: a deeper chain ends with the depth error, not a stack overflow.

### 7.6 Scope

A component's view sees **only** its own variables (attributes, props, `attributes`, `slot`, named slots, `@aware` values) and data shared engine-wide with `Builder::share`. It does not see the caller's variables, as with Blade's anonymous components.

### 7.7 Rust-backed components

```rust
struct Avatar;

impl rustblade::Component for Avatar {
    fn view(&self) -> &str { "components.avatar" }
    fn props(&self) -> &[&str] { &["user"] }            // removed from `attributes`
    fn data(&self, attributes: &rustblade::Map) -> Result<rustblade::Context, String> {
        // compute the view's data from the tag's attributes (camelCase names)
        Ok(rustblade::context! { initials => "AL" })
    }
}

let engine = rustblade::RustBlade::builder().component("avatar", Avatar).build();
```

The view receives the attributes plus `data()`'s values. An `Err` from `data()` is a render error at the tag. There are no methods or reflection on the component; it is Blade's class component reduced to "compute data in Rust".

---

## 8. Diagnostics

Every parse and render error carries the template name, file path (or embedded path), and 1-based line and column (columns count Unicode scalar values). Errors show a source excerpt and, where applicable, the include, component and layout chain. Rendering stops at the first syntax error.

`rustblade check` (0.6) reports every syntax error it can find in a file, in order:
- **A bad expression or argument list** (in `{{ }}`, a directive, a `@foreach` head or a component attribute) is reported, and its block still parses, so the block's `@end…` or closing tag isn't reported as well.
- **Any other bad directive or tag** is reported and skipped.
- **Still reported as only one error:** a lexer error, such as an unterminated `{{` or string, because the rest of the file can't be split into tokens.
- **What can still produce a second error:** a block-level mistake can make later lines look wrong too. One example is an `@if` that is never closed, which swallows the rest of the file. Another is a `@php` block, where `@endphp` is reported as unsupported too.

---

## 9. Decisions (approved 2026-12-02)

| ID | Decision | Outcome |
|---|---|---|
| D-1 | Can `{!! !!}` print plain strings? | **No**: trusted HTML only, with a per-engine opt-out (`RawOutput::AllowStrings`); **0.7**: strings written in the template itself (`{!! '<br>' !!}`) print as they are |
| D-2 | Arithmetic / concatenation in v0.1 | **Left out**; **revised 0.7**: `+ - * / %` as Rust computes them, `+` joins strings; PHP's `.` stays out |
| D-3 | Missing variable / key | **Error**, located; `??`, `?.` and `@isset` provide leniency |
| D-4 | Printing booleans | `true` / `false`; **revised 0.7**: `1` / nothing, as PHP |
| D-5 | Is `"0"` falsy? | **Truthy**; **revised 0.7**: falsy, as PHP |
| D-6 | Method calls | **As in Blade**: Blade's attribute-bag and slot methods with Blade's camelCase names; no methods on application data (the spec forbids it) |
| D-7 | `@switch` fall-through | **None**; **revised 0.7**: falls through, as PHP |
| D-8 | Whitespace | Remove lines that hold only structural directives; **revised 0.7**: Blade's whitespace, byte for byte |
| D-9 | Prop naming | **As in Blade**: kebab-case attributes → camelCase props (`user-id` → `userId`) |
| D-11 (R-8) | Arbitrary Rust in templates (2026-12-04) | **Opt-in compiled templates** (`#[derive(Template)]`, feature `derive`): `{{ }}` and directive arguments are Rust, checked by the compiler. D-6 (no methods on application data) now applies to runtime templates only. See `docs/COMPILED.md` |
| D-10 | Functions on values (2026-12-03) | **Rust's**: Rust std methods on strings, numbers, lists and maps, and `format` as Rust's `format!`; no PHP-named helpers in the engine. Migration converts PHP functions to the Rust form, warning where Rust's behaviour differs and marking a TODO where Rust std has no equivalent |
