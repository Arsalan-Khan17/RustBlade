// Checks that the grammar's directive names are exactly those in
// crates/rustblade-core/src/directives.rs, grouped the same way:
// - supported directives that take arguments (`@if(…)`, `@break(…)`);
// - supported directives that never do (`@else`), whose parentheses are text;
// - directives RustBlade recognises but doesn't support (`@php`), shown as invalid.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const source = readFileSync(`${root}crates/rustblade-core/src/directives.rs`, "utf8");
const grammar = JSON.parse(
  readFileSync(new URL("../syntaxes/rustblade.tmLanguage.json", import.meta.url), "utf8"),
);

const specs = [...source.matchAll(/spec\("(\w+)", ([NOR]), (?:true|false), (\w+)\)/g)].map(
  ([, name, args, support]) => ({ name, args, support }),
);
const declared = (source.match(/^\s*spec\("/gm) ?? []).length;
if (specs.length !== declared || declared === 0) {
  throw new Error(`read ${specs.length} of ${declared} directives from directives.rs`);
}

// `@verbatim` and `@endverbatim` have a rule of their own.
const own = new Set(["verbatim", "endverbatim"]);
const expected = {
  withArgs: specs.filter((s) => s.support === "Yes" && s.args !== "N").map((s) => s.name),
  all: specs.filter((s) => s.support === "Yes" && !own.has(s.name)).map((s) => s.name),
  unsupported: specs.filter((s) => s.support !== "Yes").map((s) => s.name),
};

// The names in a rule's `(@)(a|b|c)` group.
function names(pattern) {
  const found = pattern.match(/\(@\)\(([\w|]+)\)/);
  if (!found) throw new Error(`no directive names in ${pattern}`);
  return found[1].split("|");
}

const rules = grammar.repository.directive.patterns;
const actual = {
  unsupported: names(rules[0].begin),
  unsupportedBare: names(rules[1].match),
  withArgs: names(rules[2].begin),
  all: names(rules[3].match),
};

const same = (a, b) => JSON.stringify([...a].sort()) === JSON.stringify([...b].sort());
const failures = [];
for (const [key, want] of [
  ["unsupported", expected.unsupported],
  ["unsupportedBare", expected.unsupported],
  ["withArgs", expected.withArgs],
  ["all", expected.all],
]) {
  if (!same(actual[key], want)) {
    const missing = want.filter((n) => !actual[key].includes(n));
    const extra = actual[key].filter((n) => !want.includes(n));
    failures.push(`${key}: missing [${missing}], extra [${extra}]`);
  }
}
if (failures.length) {
  console.error("The grammar's directives don't match directives.rs:\n" + failures.join("\n"));
  process.exit(1);
}
console.log(`directives: ${specs.length} in directives.rs, all in the grammar`);
