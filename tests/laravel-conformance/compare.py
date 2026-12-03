"""Compares Laravel's and RustBlade's output for each case.

Levels, strictest first: identical bytes; equal after collapsing whitespace (RustBlade removes
directive-only lines, D-8); equal as parsed HTML (the same tags, decoded attribute values and
decoded text, which is what a browser sees). Exits 1 if a case differs and isn't listed in
KNOWN, or if a listed case no longer differs (so the list stays accurate).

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
    html = html.replace("&#039;", "&#39;")
    html = re.sub(r"\s+", " ", html)
    html = re.sub(r">\s+<", "><", html)
    html = re.sub(r"\s+>", ">", html)
    return html.strip()


out = sys.argv[1]
names = sorted(f[:-5] for f in os.listdir(os.path.join(out, "php")))
counts = {"identical": 0, "whitespace": 0, "parsed": 0, "different": 0}
unexpected = []
for name in names:
    php = open(os.path.join(out, "php", name + ".html"), encoding="utf-8").read()
    rs = open(os.path.join(out, "rs", name + ".html"), encoding="utf-8").read()
    if php == rs:
        level, text = "identical", "identical"
    elif norm(php) == norm(rs):
        level, text = "whitespace", "equal apart from whitespace"
    elif dom(php) == dom(rs):
        level, text = "parsed", "equal as parsed HTML (entities spelled differently)"
    else:
        level, text = "different", "DIFFERENT"
    counts[level] += 1
    if level == "different" and name in KNOWN:
        text += f" (known: {KNOWN[name]})"
    elif level == "different" or name in KNOWN:
        unexpected.append(name)
        text += " (UNEXPECTED)" if level == "different" else " (listed in KNOWN but now equal: update the list)"
    print(f"{name}: {text}")
    if level == "different":
        a = norm(php).replace("><", ">\n<").splitlines()
        b = norm(rs).replace("><", ">\n<").splitlines()
        for line in difflib.unified_diff(a, b, "laravel", "rustblade", lineterm="", n=0):
            print("    " + line)

print(
    f"\n{len(names)} cases: {counts['identical']} identical, {counts['whitespace']} equal "
    f"apart from whitespace, {counts['parsed']} equal as parsed HTML, "
    f"{counts['different']} different ({counts['different'] - len(unexpected)} known)"
)
sys.exit(1 if unexpected else 0)
