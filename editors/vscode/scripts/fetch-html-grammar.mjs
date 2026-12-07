// Downloads VS Code's HTML grammar, which the RustBlade grammar builds on, for the tests.
// VS Code ships it, so the extension doesn't; the tests need a copy. The commit is pinned and
// the file's SHA-256 checked, so a test run always uses the same grammar.
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";

const COMMIT = "45324363153075dab0482312ae24d8c068d81e4f";
const SHA256 = "80dedf4fb27e88889ac8fb72763954a6d2660502c686f4415208d8c8d00352cd";
const url = `https://raw.githubusercontent.com/microsoft/vscode/${COMMIT}/extensions/html/syntaxes/html.tmLanguage.json`;
const target = new URL("../test/grammars/html.tmLanguage.json", import.meta.url);

const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");

if (existsSync(target) && sha(readFileSync(target)) === SHA256) {
  console.log("HTML grammar: already downloaded");
} else {
  // raw.githubusercontent.com rate-limits shared CI runners (HTTP 429), so retry with backoff.
  let response;
  for (let attempt = 1; ; attempt++) {
    response = await fetch(url);
    if (response.ok || attempt === 5 || ![429, 500, 502, 503, 504].includes(response.status)) break;
    const wait = Number(response.headers.get("retry-after")) || 2 ** attempt * 5;
    console.log(`HTML grammar: HTTP ${response.status}, retrying in ${wait} s`);
    await new Promise((resolve) => setTimeout(resolve, wait * 1000));
  }
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  const bytes = Buffer.from(await response.arrayBuffer());
  if (sha(bytes) !== SHA256) throw new Error(`${url}: SHA-256 is ${sha(bytes)}, expected ${SHA256}`);
  mkdirSync(new URL(".", target), { recursive: true });
  writeFileSync(target, bytes);
  console.log(`HTML grammar: downloaded from microsoft/vscode at ${COMMIT.slice(0, 12)}`);
}
