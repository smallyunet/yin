# Yin

Yin is a small, typed, expression-oriented language implemented in Rust.
A program is a sequence of expressions. The last one gives the result.

```yin
(define square
  (fun ([x Int] [-> Int])
    (* x x)))

(map [1 2 3 4] square)
```

This evaluates to `[1 4 9 16]`. [Try Yin in the playground](https://smallyunet.github.io/yin/).

## Run locally

With Rust 1.88 or newer, run these commands from the repository root.

```sh
cargo run -- examples/algorithms/quicksort.yin
cargo run -- examples/cli/parse-values.yin 10 bad 32
cargo run -- examples/modules/main.yin
cargo run
```

The last command starts a REPL. Enter `:quit` to exit.
Use `cargo run -- --help` for formatting, JSON output and language server options.

## Explore

- [Language reference](docs/language-reference.md) covers functions, collections, records and pattern matching.
- [Configuration validator](examples/config-validator/) reads JSON and returns a typed result.
- [Interpreter](src/eval.rs) evaluates the syntax tree after [type checking](src/check.rs).
- [Tests](tests/) run with `cargo test --locked`.

Yin is experimental. Imported names currently lose type information at module
boundaries. The CLI can read files, so only run programs you trust.

## History

Yin grew out of [Yin Wang’s original experiment](https://github.com/smallyunet/yin/tree/legacy-2015).
The [archived branch](https://github.com/smallyunet/yin/tree/archived) preserves the
full 0.22 implementation, including the compiler experiments, VM, policy and
tool syntax, gateway, wallet demos and editor packages. Programs using those
features need that branch.
