"""Compares Laravel's and RustBlade's output for each case.

Levels, strictest first: identical bytes; equal after collapsing whitespace (RustBlade removes
directive-only lines, D-8); equal as parsed HTML (the same tags, decoded attribute values and
decoded text, which is what a browser sees); both engines refuse the template or its data (each
side's output starts with `ERROR:`; the messages differ). Exits 1 if a case differs and isn't
listed in KNOWN, or if a listed case no longer differs (so the list stays accurate).

Prints each case that isn't byte-identical, then the totals, overall and per topic (the part of
a small case's name before `--`; the pages of corpus.txt are the topic `pages`).

Usage: python3 compare.py <out>   (expects <out>/php and <out>/rs)
"""
import difflib, os, re, sys
from html.parser import HTMLParser

# Differences that are decisions, each documented in docs/COMPATIBILITY.md §4.
KNOWN = {
    "echo": "`{{ true }}` prints `true`, not `1` (D-4)",
    "json": "`@json` doesn't escape `/`; `@js` uses Laravel Rust's JSON.parse(`...`) form for strings",
    "prop-escaping": "an echo inside a quoted component attribute is escaped once; Blade escapes it twice when the prop is printed",
    "rounding": "Rust's format! rounds the exact binary value, halves to even (D-10); `rustblade migrate` warns at each number_format it converts",
    # Small cases (cases/*.txt).
    "attributes--class-duplicate": "a class listed with and without a key prints once; Blade prints it twice (the same class list)",
    "attributes--class-escapes": "`@class` escapes the class names; Blade prints them unescaped",
    "attributes--style-escapes": "`@style` escapes the styles; Blade prints them unescaped",
    "conditionals--switch-default-first": "Blade's compiled PHP needs a `@case` first and fails; RustBlade accepts `@default` anywhere",
    "echo--raw-literal": "`{!! !!}` prints only trusted HTML and scalars, not strings (D-1)",
    "expressions--truthy-string-zero": "\"0\" is truthy (D-5)",
    "json--json-encode-function": "`json()` returns a string, which `{!! !!}` doesn't print (D-1)",
    "json--json-slash": "`@json` doesn't escape `/`",
    "json--json-string-html": "`@json` doesn't escape `/`",
    "json--json-string-unicode": "`@json` writes non-ASCII characters as they are; PHP writes \\u escapes (the same JavaScript value)",
    "json--js-bool": "`@js` always uses the JSON.parse(`...`) form; Laravel prints scalars as they are (the same JavaScript value)",
    "json--js-int": "`@js` always uses the JSON.parse(`...`) form",
    "json--js-null": "`@js` always uses the JSON.parse(`...`) form",
    "json--js-list": "`@js` uses JSON.parse with a template literal; Laravel uses a '...' string",
    "json--js-object": "`@js` uses JSON.parse with a template literal; Laravel uses a '...' string",
    "json--js-string": "`@js` uses the JSON.parse(`...`) form for strings",
    "stacks--stack-before-push": "a stack shows pushes from the whole render, including later ones (§4 item 5)",
}

LEVELS = ["identical", "whitespace", "parsed", "both-error", "different"]
TEXT = {
    "whitespace": "equal apart from whitespace",
    "parsed": "equal as parsed HTML (entities spelled differently)",
    "both-error": "both engines refuse it",
    "different": "DIFFERENT",
}


class Dom(HTMLParser):
    """Tags with decoded attribute values, and decoded text with whitespace collapsed."""

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.items = []

    def handle_starttag(self, tag, attrs):
        self.items.append(("start", tag, tuple(attrs)))

    def handle_endtag(self, tag):
        self.items.append(("end", tag))

    def handle_data(self, data):
        data = " ".join(data.split())
        if data:
            self.items.append(("text", data))


def dom(html):
    parser = Dom()
    parser.feed(html)
    parser.close()
    return parser.items


def norm(html):
    html = re.sub(r"\s+", " ", html)
    html = re.sub(r">\s+<", "><", html)
    html = re.sub(r"\s+>", ">", html)
    return html.strip()


def level(php, rs):
    if php == rs:
        return "identical"
    php_error, rs_error = php.startswith("ERROR: "), rs.startswith("ERROR: ")
    if php_error and rs_error:
        return "both-error"
    if php_error or rs_error:
        return "different"
    if norm(php) == norm(rs):
        return "whitespace"
    if dom(php) == dom(rs):
        return "parsed"
    return "different"


def summary(counts):
    return ", ".join(f"{counts[key]} {key}" for key in LEVELS if counts[key])


# Cases hold non-ASCII text; a Windows console would otherwise fail to print it.
sys.stdout.reconfigure(encoding="utf-8")
out = sys.argv[1]
php_names = {f[:-5] for f in os.listdir(os.path.join(out, "php"))}
rs_names = {f[:-5] for f in os.listdir(os.path.join(out, "rs"))}
unexpected = []
for name in sorted(php_names ^ rs_names):
    unexpected.append(name)
    print(f"{name}: rendered by one engine only (UNEXPECTED)")

totals = {key: 0 for key in LEVELS}
topics = {}
for name in sorted(php_names & rs_names):
    php = open(os.path.join(out, "php", name + ".html"), encoding="utf-8").read()
    rs = open(os.path.join(out, "rs", name + ".html"), encoding="utf-8").read()
    found = level(php, rs)
    totals[found] += 1
    topic = name.split("--")[0] if "--" in name else "pages"
    topics.setdefault(topic, {key: 0 for key in LEVELS})[found] += 1
    text = TEXT.get(found, found)
    if found == "different" and name in KNOWN:
        text += f" (known: {KNOWN[name]})"
    elif found == "different":
        unexpected.append(name)
        text += " (UNEXPECTED)"
    elif name in KNOWN:
        unexpected.append(name)
        text += " (listed in KNOWN but now agrees: update the list)"
    elif found == "identical":
        continue
    print(f"{name}: {text}")
    if found == "different":
        a = norm(php).replace("><", ">\n<").splitlines()
        b = norm(rs).replace("><", ">\n<").splitlines()
        for line in difflib.unified_diff(a, b, "laravel", "rustblade", lineterm="", n=0):
            print("    " + line)
    elif found == "both-error":
        print(f"    laravel:   {php[:200]}")
        print(f"    rustblade: {rs[:200]}")

print(f"\n{sum(totals.values())} cases: {summary(totals)}; {len(unexpected)} unexpected")
for topic in sorted(topics):
    print(f"  {topic}: {summary(topics[topic])}")
sys.exit(1 if unexpected else 0)
