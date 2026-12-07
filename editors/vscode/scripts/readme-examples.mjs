// Copies every RustBlade example in the repository's README.md into test/readme/, where the
// snapshot tests tokenise them. With --check, fails instead if the copies are out of date.
//
// A ```blade block is skipped when the line before it names a `.blade.php` file: that is a
// Laravel view shown as input to `rustblade migrate`, not a RustBlade template.
import { readFileSync, writeFileSync, readdirSync, rmSync, mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const dir = fileURLToPath(new URL("../test/readme/", import.meta.url));
const readme = readFileSync(`${root}README.md`, "utf8").replace(/\r\n/g, "\n");
const check = process.argv.includes("--check");

const examples = [];
for (const match of readme.matchAll(/```blade\n([\s\S]*?)```/g)) {
  const before = readme.slice(0, match.index).trimEnd().split("\n").pop();
  if (/\.blade\.php`?\s*$/.test(before)) continue;
  examples.push(match[1]);
}

const wanted = new Map(
  examples.map((text, i) => [`readme-${String(i + 1).padStart(2, "0")}.blade.rs`, text]),
);
mkdirSync(dir, { recursive: true });
const present = readdirSync(dir).filter((f) => f.endsWith(".blade.rs"));

const stale = [];
for (const [name, text] of wanted) {
  let current = null;
  try {
    current = readFileSync(dir + name, "utf8");
  } catch {}
  if (current !== text) {
    stale.push(name);
    if (!check) writeFileSync(dir + name, text);
  }
}
for (const name of present.filter((f) => !wanted.has(f))) {
  stale.push(name);
  if (!check) {
    rmSync(dir + name);
    rmSync(`${dir}${name}.snap`, { force: true });
  }
}

if (check && stale.length) {
  console.error(
    `test/readme/ is out of date with README.md: ${stale.join(", ")}.\n` +
      "Run `node scripts/readme-examples.mjs`, then `npx vscode-tmgrammar-snap --updateSnapshot …` " +
      "and review the snapshot changes.",
  );
  process.exit(1);
}
console.log(`README examples: ${wanted.size}${check ? ", up to date" : ` written, ${stale.length} changed`}`);
