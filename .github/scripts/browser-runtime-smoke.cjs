const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");

vm.runInThisContext(fs.readFileSync("site/runtime/yin.js", "utf8"));

(async () => {
  await wasm_bindgen({ module_or_path: fs.readFileSync("site/runtime/yin_bg.wasm") });
  const evaluate = (source, input = "") =>
    JSON.parse(wasm_bindgen.evaluate(source, input, "[]"));

  const app = fs.readFileSync("site/app.js", "utf8");
  const html = fs.readFileSync("site/index.html", "utf8");
  const definitions = app.slice(0, app.indexOf("const editor ="));
  const { examples, exampleInputs } = vm.runInNewContext(
    definitions + "\n({ examples, exampleInputs })"
  );
  const tabs = [...html.matchAll(/data-example="([^"]+)"/g)].map(match => match[1]);
  assert.deepEqual(tabs.sort(), Object.keys(examples).sort());
  for (const name of tabs) {
    const result = evaluate(examples[name], exampleInputs[name]);
    assert.equal(result.ok, true, name + ": " + JSON.stringify(result.error));
  }

  const evaluation = evaluate(`
    (record Box [value Int])
    (field (Box :value 42) :value)
  `);
  assert.equal(evaluation.ok, true);
  assert.equal(evaluation.value, "42");

  const diagnostic = evaluate("(field 42 :value)");
  assert.equal(diagnostic.ok, false);
  assert.equal(diagnostic.error.code, "YIN0001");

  const formatted = JSON.parse(wasm_bindgen.format("(field (Box :value 42) :value)"));
  assert.equal(formatted.ok, true);
  assert.match(formatted.source, /^\(field /);

  const programmable = evaluate(`
    (define values
      (map (split (read-all) " ")
        (fun ([text String] [-> Int])
          (match (parse-int text)
            [(Int value) value]
            [(Bool _) 0]))))
    (fold values 0
      (fun ([total Int] [value Int] [-> Int]) (+ total value)))
  `, "20 22");
  assert.equal(programmable.ok, true);
  assert.equal(programmable.value, "42");

  const structuredContract = evaluate(`
    (record Request [task String] [note (Option String)])
    (variant Decision [Approve [reason String]] [NeedsInput [question String]])
    (match (decode-json Request "{\\"task\\":\\"review\\",\\"note\\":null}")
      [(Ok request) (encode-json (Approve :reason (field request :task)))]
      [(Err error) (err error)])
  `);
  assert.equal(structuredContract.ok, true);
  assert.match(structuredContract.value, /Approve/);

  console.log("Rust/Wasm browser runtime smoke test passed");
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
