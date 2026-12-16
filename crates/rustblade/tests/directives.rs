//! Directives and expressions (Milestone 2): conditionals, switch, loops and `loop` metadata,
//! attribute directives, JSON, escapes, whitespace, helpers and errors.

use rustblade::{Context, ErrorKind, Html, RustBlade, Value, context};

fn render(source: &str, context: &Context) -> String {
    match RustBlade::builder().build().render_source(source, context) {
        Ok(html) => html,
        Err(error) => panic!("{error}"),
    }
}

fn fail(source: &str, context: &Context) -> rustblade::Error {
    RustBlade::builder()
        .build()
        .render_source(source, context)
        .unwrap_err()
}

#[test]
fn if_elseif_else() {
    let source = "@if(role == 'admin') A @elseif(role == 'editor') E @else - @endif";
    assert_eq!(render(source, &context! { role => "admin" }).trim(), "A");
    assert_eq!(render(source, &context! { role => "editor" }).trim(), "E");
    assert_eq!(render(source, &context! { role => "guest" }).trim(), "-");
}

/// As in Blade, whose compiler matches directives with `\B@`: an `@` right after a letter or
/// digit is part of a word, so `yes@endif` is text. After `)`, `}` or a space it is a directive.
#[test]
fn directives_glued_to_words_are_text() {
    let error = fail("@if(a) yes@endif", &context! { a => true });
    assert_eq!(error.message(), "`@if` is never closed: expected `@endif`");
    assert_eq!(render("@if(a)yes @endif", &context! { a => true }), "yes ");
    assert_eq!(render("@if(a){{ a }}@endif", &context! { a => 1 }), "1");
}

#[test]
fn the_specification_example() {
    let source = "@if(user.active && user.role == 'admin')<p>Administrator</p>@endif{{ user.nickname ?? 'Guest' }}";
    let user = context! { active => true, role => "admin" };
    assert_eq!(
        render(source, &context! { user }),
        "<p>Administrator</p>Guest"
    );
}

#[test]
fn unless_isset_and_empty() {
    let ctx = context! { off => false, name => "Ada", nothing => Option::<i32>::None, items => Vec::<i32>::new(), zero => "0" };
    let check = |source: &str| render(source, &ctx).trim().to_owned();
    assert_eq!(check("@unless(off) shown @endunless"), "shown");
    assert_eq!(check("@unless(name) x @else y @endunless"), "y");
    assert_eq!(check("@isset(name) set @endisset"), "set");
    assert_eq!(check("@isset(nothing) set @else unset @endisset"), "unset");
    assert_eq!(
        check("@isset(missing.deep) set @else unset @endisset"),
        "unset"
    );
    // Several values, as PHP's `isset($a, $b)`: all of them set.
    assert_eq!(check("@isset(name, off) set @endisset"), "set");
    assert_eq!(
        check("@isset(name, nothing) set @else unset @endisset"),
        "unset"
    );
    assert_eq!(
        check("@isset(missing, name) set @else unset @endisset"),
        "unset"
    );
    assert_eq!(check("@empty(items) empty @endempty"), "empty");
    assert_eq!(check("@empty(missing) empty @endempty"), "empty");
    assert_eq!(
        check("@empty(zero) empty @else full @endempty"),
        "empty",
        "\"0\" is falsy, as in PHP"
    );
}

#[test]
fn switch_falls_through_as_php_does() {
    // A case without `@break` goes on into the next case's body, as in PHP's `switch`.
    let source = "@switch(role) @case('admin') Admin @case('editor') @case('author') Writer @break @default Reader @endswitch";
    let squash = |html: String| html.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(
        squash(render(source, &context! { role => "admin" })),
        "Admin Writer"
    );
    assert_eq!(
        squash(render(source, &context! { role => "author" })),
        "Writer"
    );
    assert_eq!(
        squash(render(source, &context! { role => "editor" })),
        "Writer"
    );
    assert_eq!(
        squash(render(source, &context! { role => "guest" })),
        "Reader"
    );
    // The last case falls into `@default`.
    let into_default = "@switch(n) @case(1) one @default other @endswitch";
    assert_eq!(
        squash(render(into_default, &context! { n => 1 })),
        "one other"
    );
    // Cases compare with `==`: no coercion between strings and numbers.
    let numbers = "@switch(n) @case(1) one @break @case('1') string @endswitch";
    assert_eq!(render(numbers, &context! { n => 1 }).trim(), "one");
    assert_eq!(render(numbers, &context! { n => "1" }).trim(), "string");
    assert_eq!(render(numbers, &context! { n => 2 }).trim(), "");
}

#[test]
fn a_switch_starts_with_a_case() {
    // Blade's compiled PHP fails when `@default` comes first.
    let error = fail(
        "@switch(n) @default x @case(1) one @endswitch",
        &context! { n => 1 },
    );
    assert!(
        error.message().contains("must start with a `@case`"),
        "{error}"
    );
}

#[test]
fn break_inside_a_case_leaves_only_the_switch() {
    let source = "@foreach(items as item)
@switch(item)
@case(2)
two
@break
@default
{{ item }}
@endswitch
@endforeach
";
    assert_eq!(
        render(source, &context! { items => vec![1, 2, 3] }),
        "1
two
3
"
    );
}

#[test]
fn continue_inside_a_switch_continues_the_loop() {
    let source = "@foreach(items as item)
@switch(item)
@case(2)
@continue
@endswitch
{{ item }}
@endforeach
";
    assert_eq!(
        render(source, &context! { items => vec![1, 2, 3] }),
        "1
3
"
    );
}

#[test]
fn foreach_over_lists_and_maps() {
    assert_eq!(
        render(
            "@foreach(items as item){{ item }} @endforeach",
            &context! { items => vec!["a", "b"] }
        ),
        "a b "
    );
    assert_eq!(
        render(
            "@foreach(items as i => item){{ i }}={{ item }} @endforeach",
            &context! { items => vec!["a", "b"] }
        ),
        "0=a 1=b "
    );
    let settings = context! { theme => "dark", size => 12 };
    assert_eq!(
        render(
            "@foreach(settings as key => value){{ key }}:{{ value }};@endforeach",
            &context! { settings }
        ),
        "theme:dark;size:12;"
    );
}

#[test]
fn loop_metadata_matches_blade() {
    let source = "@foreach(items as item)[{{ loop.index }} {{ loop.iteration }} {{ loop.remaining }} {{ loop.count }} {{ loop.first }} {{ loop.last }} {{ loop.even }} {{ loop.odd }} {{ loop.depth }}]@endforeach";
    assert_eq!(
        render(source, &context! { items => vec!["a", "b", "c"] }),
        // Booleans print as PHP prints them: `1`, or nothing.
        "[0 1 2 3 1   1 1][1 2 1 3   1  1][2 3 0 3  1  1 1]"
    );
}

#[test]
fn nested_loops_see_their_parent() {
    let source = "@foreach(rows as row)@foreach(row as cell){{ loop.parent.index }}.{{ loop.index }}/{{ loop.depth }} @endforeach @endforeach{{ loop ?? 'out' }}";
    let rows = vec![vec![1, 2], vec![3]];
    assert_eq!(
        render(source, &context! { rows }),
        "0.0/2 0.1/2  1.0/2  out"
    );
    assert_eq!(
        render(
            "@foreach(a as x){{ loop.parent ?? 'top' }}@endforeach",
            &context! { a => vec![1] }
        ),
        "top"
    );
}

#[test]
fn loop_variables_keep_their_last_value_as_in_php() {
    let source = "{{ item }}|@foreach(items as item){{ item }}@endforeach|{{ item }}";
    assert_eq!(
        render(
            source,
            &context! { item => "outer", items => vec!["a", "b"] }
        ),
        "outer|ab|b"
    );
    assert_eq!(
        render(
            "@foreach(map as k => v)@endforeach{{ k }}={{ v }}",
            &context! { map => context! { x => 1, y => 2 } }
        ),
        "y=2"
    );
    // After `@break`, the item it broke on; after no iteration, the variable is unchanged.
    assert_eq!(
        render(
            "@foreach(items as n)@break(n == 2)@endforeach{{ n }}",
            &context! { items => vec![1, 2, 3] }
        ),
        "2"
    );
    let error = fail(
        "@foreach(items as item)@endforeach{{ item }}",
        &context! { items => Vec::<i32>::new() },
    );
    assert_eq!(error.message(), "undefined variable `item`");
}

#[test]
fn forelse_renders_its_empty_branch() {
    let source = "@forelse(users as user){{ user }},@empty none @endforelse";
    assert_eq!(
        render(source, &context! { users => vec!["a", "b"] }),
        "a,b,"
    );
    assert_eq!(
        render(source, &context! { users => Vec::<String>::new() }),
        "none "
    );
}

#[test]
fn break_and_continue_with_and_without_conditions() {
    let items = vec![1, 2, 3, 4, 5];
    assert_eq!(
        render(
            "@foreach(items as i)@continue(i == 2){{ i }}@break(i >= 4)@endforeach",
            &context! { items }
        ),
        "134"
    );
    let items = vec![1, 2, 3];
    assert_eq!(
        render(
            "@foreach(items as i)
@if(i == 2)
@break
@endif
{{ i }}
@endforeach
",
            &context! { items }
        ),
        "1
"
    );
}

#[test]
fn looping_over_non_iterables_is_an_error() {
    let error = fail(
        "@foreach(name as c){{ c }}@endforeach",
        &context! { name => "Ada" },
    );
    assert_eq!(error.message(), "can't loop over `name`, which is a string");
    assert_eq!((error.line(), error.column()), (Some(1), Some(10)));
    let error = fail(
        "@foreach(nothing as c)@endforeach",
        &context! { nothing => Option::<i32>::None },
    );
    assert_eq!(error.message(), "can't loop over `nothing`, which is null");
}

#[test]
fn class_and_style() {
    let ctx = context! { active => true, disabled => false };
    assert_eq!(
        render(
            "<div @class({ 'p-4': true, 'active': active, 'disabled': disabled })>",
            &ctx
        ),
        r#"<div class="p-4 active">"#
    );
    assert_eq!(
        render("<div @class({ 'a': false })>", &ctx),
        r#"<div class="">"#
    );
    assert_eq!(
        render(
            "<p @style({ 'color: red': active, 'font-weight: bold;': true, 'x: y': disabled })>",
            &ctx
        ),
        r#"<p style="color: red; font-weight: bold;">"#
    );
    // Keys are escaped.
    assert_eq!(
        render("<div @class({ '\"><x': true })>", &ctx),
        r#"<div class="&quot;&gt;&lt;x">"#
    );
    let error = fail("@class('a b')", &ctx);
    assert!(
        error.message().starts_with("`@class` expects a map like"),
        "{error}"
    );
}

#[test]
fn boolean_attributes() {
    let ctx = context! { yes => true, no => false };
    assert_eq!(
        render(
            "<input @checked(yes) @selected(yes) @disabled(no) @readonly(yes) @required(no)>",
            &ctx
        ),
        "<input checked selected  readonly >"
    );
}

#[test]
fn json_js_and_method() {
    let ctx = context! { data => context! { name => "</script>", n => 1 }, verb => "PUT" };
    let (lt, gt) = (format!("{}u003C", '\\'), format!("{}u003E", '\\'));
    assert_eq!(
        render("@json(data)", &ctx),
        // `/` is `\/`, as PHP's json_encode writes it.
        format!(r#"{{"name":"{lt}\/script{gt}","n":1}}"#)
    );
    assert_eq!(render("@js(data.n)", &ctx), "1");
    assert_eq!(
        render("@method(verb)", &ctx),
        r#"<input type="hidden" name="_method" value="PUT">"#
    );
    assert_eq!(
        render("{{ json(data) }}", &ctx),
        r#"{&quot;name&quot;:&quot;&lt;\/script&gt;&quot;,&quot;n&quot;:1}"#
    );
}

#[test]
fn escapes_and_verbatim() {
    let ctx = context! { name => "Ada" };
    assert_eq!(
        render("@@if(x) @{{ name }} {{ name }}", &ctx),
        "@if(x) {{ name }} Ada"
    );
    assert_eq!(
        render("@verbatim {{ name }} @if(x) @endverbatim", &ctx),
        "{{ name }} @if(x) "
    );
    assert_eq!(
        render("me@example.com @media print", &ctx),
        "me@example.com @media print"
    );
}

#[test]
fn standalone_directive_lines_leave_no_blank_lines() {
    let source = "<ul>\n    @foreach(items as item)\n    @if(item != 'b')\n    <li>{{ item }}</li>\n    @endif\n    @endforeach\n</ul>\n";
    assert_eq!(
        render(source, &context! { items => vec!["a", "b", "c"] }),
        "<ul>\n            <li>a</li>\n                        <li>c</li>\n        </ul>\n"
    );
}

#[test]
fn expressions_in_directives() {
    let ctx = context! { n => 5, name => "Ada", tags => vec!["x", "y"], user => context! { nickname => Option::<String>::None } };
    let check = |source: &str| render(source, &ctx).trim().to_owned();
    assert_eq!(check("@if(n > 3 && n <= 5) yes @endif"), "yes");
    assert_eq!(
        check("@if(!(n == 5) || name != 'Ada') yes @else no @endif"),
        "no"
    );
    assert_eq!(
        check("@if(tags.len() == 2 && tags[-1] == 'y') yes @endif"),
        "yes"
    );
    assert_eq!(
        check("{{ user?.nickname?.first ?? name.to_uppercase() }}"),
        "ADA"
    );
    assert_eq!(
        check("@if([1, 2] == [1, 2] && { a: 1 } != { a: 2 }) eq @endif"),
        "eq"
    );
}

#[test]
fn custom_helpers() {
    let engine = RustBlade::builder()
        .helper("money", |args: &[Value]| match args {
            [Value::Int(cents)] => Ok(Value::from(format!("${}.{:02}", cents / 100, cents % 100))),
            _ => Err("expects cents as an integer".to_owned()),
        })
        .helper("bold", |args: &[Value]| match args {
            [Value::Str(text)] => Ok(Value::Html(Html::trusted(format!(
                "<b>{}</b>",
                rustblade::escape_html(text)
            )))),
            _ => Err("expects a string".to_owned()),
        })
        .build();
    let ctx = context! { price => 1999, name => "<Ada>" };
    assert_eq!(
        engine.render_source("{{ money(price) }}", &ctx).unwrap(),
        "$19.99"
    );
    assert_eq!(
        engine.render_source("{!! bold(name) !!}", &ctx).unwrap(),
        "<b>&lt;Ada&gt;</b>"
    );
    let error = engine.render_source("{{ money(name) }}", &ctx).unwrap_err();
    assert_eq!(
        error.message(),
        "`money(…)` failed: expects cents as an integer"
    );
    let error = engine.render_source("{{ shout(name) }}", &ctx).unwrap_err();
    assert_eq!(error.message(), "unknown helper `shout`");
    assert!(
        error.help().unwrap().contains("bold, format, json, money"),
        "{error}"
    );
}

#[test]
#[should_panic(expected = "isn't a valid helper name")]
fn helper_names_must_be_identifiers() {
    let _ = RustBlade::builder().helper("not valid", |_: &[Value]| Ok(Value::Null));
}

#[test]
fn rust_std_methods() {
    let ctx = context! { name => " Ada Ünal ", items => vec![1, 2, 3], price => 2.675 };
    assert_eq!(
        render(
            "{{ name.trim().to_uppercase() }}|{{ name.to_ascii_lowercase() }}|{{ items.len() }}|{{ name.len() }}|{{ items.first() }}|{{ price.round() }}|{{ format('{:.2}', price) }}",
            &ctx
        ),
        // Each value as Rust computes it: `len()` of a str counts bytes, and `{:.2}` rounds
        // the exact binary value of 2.675 (2.67499…), giving 2.67.
        format!(
            "{}|{}|{}|{}|1|{}|{:.2}",
            " Ada Ünal ".trim().to_uppercase(),
            " Ada Ünal ".to_ascii_lowercase(),
            3,
            " Ada Ünal ".len(),
            2.675f64.round(),
            2.675f64
        )
    );
    assert_eq!(
        fail("{{ items.len(1) }}", &ctx).message(),
        "`items.len(…)` failed: `len` takes 0 arguments, not 1"
    );
    assert_eq!(
        fail("{{ items.len().round() }}", &ctx).message(),
        "`items.len()` is an i64, which has no method `round`"
    );
    let error = fail("{{ upper(name) }}", &ctx);
    assert!(
        error.help().unwrap().contains("value.to_uppercase()"),
        "{error}"
    );
}

#[test]
fn methods_that_rust_std_lacks_are_errors() {
    let error = fail("{{ name.toUpperCase() }}", &context! { name => "Ada" });
    assert_eq!(error.kind(), ErrorKind::Render);
    assert_eq!(
        error.message(),
        "`name` is a str, which has no method `toUpperCase`"
    );
}

#[test]
fn malformed_directives_are_located_errors() {
    for (source, message, line, column) in [
        (
            "<p>\n@if(a)\n</p>",
            "`@if` is never closed: expected `@endif`",
            2,
            1,
        ),
        ("@foreach(a as b)\n@endif", "unexpected `@endif`", 2, 1),
        ("x\n  @endforeach", "unexpected `@endforeach`", 2, 3),
        ("@if a", "`@if` needs arguments in parentheses", 1, 1),
        ("@if(a &&)@endif", "expected an expression", 1, 9),
        (
            "@foreach(a)@endforeach",
            "expected `as` after the expression to loop over",
            1,
            11,
        ),
        (
            "@break",
            "`@break` can only be used inside a loop or `@switch`",
            1,
            1,
        ),
        (
            "@php echo 1; @endphp",
            "`@php` is not supported: RustBlade templates don't run PHP",
            1,
            1,
        ),
        (
            "@lang('x')",
            "`@lang` is not supported yet in this version of RustBlade",
            1,
            1,
        ),
        (
            "@if(a < b < c)@endif",
            "`<` and `<` can't be chained",
            1,
            11,
        ),
    ] {
        let error = fail(source, &context! { a => 1, b => 2, c => 3 });
        assert_eq!(error.kind(), ErrorKind::Syntax, "{source}");
        assert_eq!(error.message(), message, "{source}");
        assert_eq!(
            (error.line(), error.column()),
            (Some(line), Some(column)),
            "{source}"
        );
    }
}

#[test]
fn mismatched_closers_say_what_is_open() {
    let error = fail("@if(a)\n  @foreach(b as c)\n  @endif\n@endif", &context! {});
    assert_eq!(
        error.help(),
        Some("the `@foreach` on line 2 is still open; expected `@endforeach`")
    );
    assert!(
        error
            .to_string()
            .contains("= help: the `@foreach` on line 2"),
        "{error}"
    );
}

#[test]
fn comparing_different_types_is_an_error_not_false() {
    let error = fail("@if(n > '3')@endif", &context! { n => 5 });
    assert_eq!(
        error.message(),
        "can't compare `n` (int) with `\"3\"` (string) using `>`"
    );
}

#[test]
fn the_loop_iteration_budget_is_enforced() {
    let engine = RustBlade::builder().max_loop_iterations(5).build();
    let rows = vec![vec![1, 2, 3], vec![4, 5, 6]];
    let error = engine
        .render_source(
            "@foreach(rows as row)@foreach(row as c){{ c }}@endforeach @endforeach",
            &context! { rows },
        )
        .unwrap_err();
    assert_eq!(
        error.message(),
        "this render looped more than 5 times in total"
    );
}

#[test]
fn deeply_nested_templates_render_on_a_small_stack() {
    // 16 nested @foreach/@if pairs (32 blocks, the parser's limit) on a 1 MiB thread.
    std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(|| {
            let source = format!(
                "{}{{{{ x }}}}{}",
                "@foreach(items as x) @if(x) ".repeat(16),
                " @endif @endforeach".repeat(16)
            );
            let html = RustBlade::builder()
                .build()
                .render_source(&source, &context! { items => vec![1] })
                .unwrap();
            assert!(html.contains('1'));
        })
        .unwrap()
        .join()
        .unwrap();
}

/// Translations aren't in 1.0 (decided 2026-12-15): `@lang` and `@choice` say what to do
/// instead, and a `__` helper the application registers works.
#[test]
fn translations_point_at_a_helper() {
    let engine = rustblade::RustBlade::builder()
        .helper("__", |args: &[rustblade::Value]| match args {
            [rustblade::Value::Str(key), ..] if &**key == "messages.welcome" => {
                Ok(rustblade::Value::from("Welcome"))
            }
            _ => Err("unknown key".to_owned()),
        })
        .build();
    for template in ["@lang('messages.welcome')", "@choice('apples', 3)"] {
        let error = engine
            .render_source(template, &rustblade::context! {})
            .unwrap_err();
        assert!(
            error
                .help()
                .is_some_and(|help| help.contains("register a `__` helper")),
            "{template}: {error}"
        );
    }
    let html = engine
        .render_source(
            "<h1>{{ __('messages.welcome') }}</h1>",
            &rustblade::context! {},
        )
        .unwrap();
    assert_eq!(html, "<h1>Welcome</h1>");
}

// --- @code, @for and @while (0.7) ---------------------------------------------------------

#[test]
fn code_assigns_variables_for_the_rest_of_the_view() {
    let source =
        "@code(total = 0)@foreach(prices as price)@code(total += price)@endforeach{{ total }}";
    assert_eq!(render(source, &context! { prices => vec![2, 3, 5] }), "10");
    // A block, with `let`, `let mut` and `;` as in Rust; arithmetic as Rust computes it.
    let block = "@code\n    let mut a = 7 / 2;\n    let b = 7.0 / 2.0;\n    a *= 10;\n    let s = 'x' + 'y';\n@endcode\n{{ a }} {{ b }} {{ s }}";
    assert_eq!(render(block, &context! {}), "30 3.5 xy");
    // A loop variable is updated in place; a data value is replaced.
    assert_eq!(
        render(
            "@code(name = name + '!'){{ name }}",
            &context! { name => "Ada" }
        ),
        "Ada!"
    );
}

#[test]
fn code_errors_are_rusts() {
    for (source, message) in [
        (
            "@code(n = 1 + 1.5)",
            "Rust doesn't mix an integer and a float",
        ),
        ("@code(n = 1 / 0)", "division by zero"),
        ("@code(n += 1)", "undefined variable `n`"),
        ("@code(loop = 1)", "`loop` can't be assigned"),
        ("@code(n == 1)", "isn't an assignment"),
        ("@code(user.name = 1)", "isn't an assignment"),
        ("@php($n = 1)", "write `@code(total = 0)`"),
    ] {
        let error = fail(source, &context! {});
        let text = format!("{} {}", error.message(), error.help().unwrap_or_default());
        assert!(text.contains(message), "{source}: {text}");
    }
}

#[test]
fn an_include_gets_a_copy_of_the_variables() {
    let engine = RustBlade::builder()
        .loader(
            rustblade::MemoryLoader::new()
                .with("page", "@code(n = 1)@include('inc'){{ n }}")
                .with("inc", "@code(n = 2; m = 3){{ n }}"),
        )
        .build();
    assert_eq!(engine.render("page", &context! {}).unwrap(), "21");
}

#[test]
fn for_loops_with_rusts_ranges() {
    let cases = [
        ("@for(i in 0..3){{ i }}@endfor", "012"),
        ("@for(i in 1..=3){{ i }}@endfor", "123"),
        ("@for(i in (1..=4).rev()){{ i }}@endfor", "4321"),
        ("@for(i in (0..10).step_by(3)){{ i }}@endfor", "0369"),
        ("@for(i in (0..10).step_by(3).rev()){{ i }}@endfor", "9630"),
        ("@for(i in (0..10).rev().step_by(4)){{ i }}@endfor", "951"),
        ("@for(i in 3..1){{ i }}@endfor|", "|"),
        ("@for(_ in 0..2)<b>x</b>@endfor", "<b>x</b><b>x</b>"),
        ("@for(i in 0..n){{ i }}@endfor", "01"),
        (
            "@for(i in 0..10)@continue(i % 2 == 1)@break(i > 6){{ i }}@endfor",
            "0246",
        ),
        ("@for(item in items){{ item }}@endfor", "ab"),
    ];
    for (source, expected) in cases {
        assert_eq!(
            render(source, &context! { n => 2, items => vec!["a", "b"] }),
            expected,
            "{source}"
        );
    }
    // The variable ends with the loop, as in Rust.
    let error = fail("@for(i in 0..2)@endfor{{ i }}", &context! {});
    assert_eq!(error.message(), "undefined variable `i`");
}

#[test]
fn while_loops_and_the_iteration_budget() {
    assert_eq!(
        render(
            "@code(n = 3)@while(n > 0){{ n }}@code(n -= 1)@endwhile",
            &context! {}
        ),
        "321"
    );
    // An endless loop stops at the budget instead of hanging.
    let engine = RustBlade::builder().max_loop_iterations(1_000).build();
    for source in [
        "@while(true)@endwhile",
        "@for(i in 0..9999999999999)@endfor",
    ] {
        let error = engine.render_source(source, &context! {}).unwrap_err();
        assert!(
            error.message().contains("looped more than 1000 times"),
            "{error}"
        );
    }
}
