# Yin language reference

## Programs and comments

A file is an implicit sequence of expressions. Its result is the value of the
last expression, or `void` for an empty file. Line comments start with `--`.

## Modules and imports

A module file declares one isolated body and its complete public surface:

```yin
(module math [double]
  (define double (fun ([value Int] [-> Int]) (* value 2))))
```

An entry file or another module imports selected public bindings:

```yin
(import "./math.yin" [double])
(double 21)
```


Imports resolve relative to the importing file. The interpreter checks each loaded module separately. Imported bindings currently have type `Any` in the caller, so some errors surface only during execution.

## Values

```yin
42
1.5
true
false
"hello"
[1 2 3]
(dict "name" "yin" "version" "0.19")
(set "cli" "data" "automation")
```

The maintained scalar types are `Int`, `Float`, `Bool`, `String`, and `Any`.
Collection annotations use `(Vector T)`, `(Dict K V)`, and `(Set T)`. Empty
`dict` and `set` values infer the internal bottom type `Never`, allowing them to
flow into any compatible declared collection type.

## Immutable dictionaries and sets

`dict` takes alternating key/value arguments. `set` takes any number of values
and removes structural duplicates. Both preserve the first insertion order.
Updating an existing dictionary key preserves its position; removing and then
re-adding a value appends it at the end. Every operation returns a new value.

```yin
(define scores (dict "alice" 8 "bob" 13))
(define updated (dict/put scores "alice" 9))

[(dict/get scores "alice")  -- (some 8)
 (dict/get scores "carol")  -- none
 (dict/keys updated)         -- ["alice" "bob"]
 scores]                     -- unchanged
```

`dict/get` is the only dictionary lookup operation and always returns
`(Option V)`. Missing keys are ordinary `none` values, never language errors or
sentinels. Keys passed to lookup, removal, and membership checks must be
statically compatible with `K`. Dictionary keys and Set members must have total
structural equality; functions, constructors, and other host handles are
rejected, including at runtime when they cross an `Any` boundary.

Dictionary operations are `dict/get`, `dict/put`, `dict/remove`, `dict/keys`,
`dict/values`, `dict/contains-key`, and `dict/size`. Set operations are
`set/add`, `set/remove`, `set/contains`, `set/values`, `set/size`, `set/union`,
`set/intersection`, and `set/difference`.

Structural equality for dictionaries ignores insertion order but compares
keys and values; set equality ignores order and duplicates. Traversal and
printing still use stable insertion order.

JSON objects decode into `(Dict String V)` and String-key dictionaries encode
as objects in insertion order. Other dictionary key types produce a structured
`non-string-key` encoding error or a `json-schema` diagnostic. Sets decode from and encode to arrays;
their generated schema includes `uniqueItems: true`.

## Explicit results

Expected failure is represented with an immutable, typed `Result` rather than
an exception or sentinel value:

```yin
(define lookup
  (fun ([available Bool] [-> (Result Int String)])
    (if available (ok 42) (err "unavailable"))))

(match (lookup true)
  [(Ok value) value]
  [(Err _) 0])
```

`(ok value)` has precise type `(Ok T)` and `(err error)` has `(Err E)`.
Both are accepted by a compatible `(Result T E)` annotation. Matching a Result
must cover both variants, and each pattern binds only its typed payload.

## Structured contracts

Closed variants describe a fixed set of alternatives:

```yin
(variant Decision
  [Approve [reason String]]
  [Reject [reason String]]
  [NeedsInput [question String]])
```

`(Option T)` uses `(some value)` and `none`, with exhaustive `(Some value)` and
`(None)` patterns. Typed boundaries use `(decode-json Request text)`,
`(encode-json value)`, and `(json-schema Request)`. Decode and encode return
`Result`; boundary errors expose `code`, `path`, and `message` fields.

## Definitions and assignment

```yin
(define answer 42)
(set! answer 43)
```

Definitions are lexical and redefining a name in the same scope is an error.
Assignment updates the nearest enclosing definition. Assigning an incompatible
type is rejected by the type checker, and assigning an undefined name is an
error in both execution modes.

## Conditionals

```yin
(if (= answer 42) "yes" "no")
```

The condition must have type `Bool`.

## Functions

An unannotated function:

```yin
(define subtract (fun (x y) (- x y)))
(subtract 3 2)
```

An annotated function, including its return type:

```yin
(define factorial
  (fun ([x Int] [-> Int])
    (if (= x 0) 1 (* x (factorial (- x 1))))))
```

Calls use either positional or keyword arguments, never a mixture:

```yin
(subtract 3 2)
(subtract :x 3 :y 2)
```

Every required parameter must be supplied exactly once. Unknown and duplicated
keywords are errors. A parameter may declare `:default`; its expression is
evaluated once, in lexical scope, when the function definition is evaluated.
The call operator and positional arguments evaluate from left to right. Keyword
values also evaluate in source order, independently of parameter order.

Annotations may name a built-in or record type, or use a non-empty union such
as `(U Int Float)`. `(Vector Int)` describes an arbitrary-length immutable
vector of integers, while `(Fn [Int] String)` describes a positional function
from `Int` to `String`. `(Result Int String)` describes an explicit success or
failure, `(Option String)` describes present or absent text, `(Dict String Int)`
describes a typed immutable dictionary, and `(Set String)` a typed immutable
set. `Any` is the top type. A return descriptor, when
present, must be the final descriptor in the parameter list.

## Pattern matching

`match` evaluates one target and selects the first matching clause:

```yin
(match (parse-int "42")
  [(Int value) (+ value 1)]
  [(Bool _) 0])
```

Patterns support literals, `_`, bindings, fixed vectors, built-in type
narrowing, and positional record destructuring. Matches must be exhaustive;
record and built-in type patterns can cover the members of a union, while
`Ok` and `Err` patterns cover the variants of a Result.
`Some` and `None` cover an Option, while every named case covers a variant.

## Records

```yin
(record Point
  [x Int]
  [y Int :default 0])

(define point (Point :x 10))
```

Record construction uses keyword arguments. Required fields must be supplied;
fields with `:default` may be omitted. Like function defaults, record defaults
are evaluated once when the record definition is evaluated.

Records may inherit fields from one or more previously defined records:

```yin
(record Position [x Int :default 0])
(record NamedPosition (Position) [name String])
```

Inherited fields are appended after locally declared fields. Conflicts between
local fields or multiple parents are rejected. Inheritance establishes nominal,
transitive subtyping.

Read immutable local or inherited fields with `field`:

```yin
(define point (Point :x 10))
(field point :x)
point.x
```

`point.x` is concise syntax for the same immutable access. Dotted chains such as
`request.account.owner` are evaluated from left to right.

The target is evaluated once. The type checker returns the field's precise
type. A union target is accepted only when every member exposes the field;
access through `Any` remains `Any` and is checked at runtime.

## Primitive operations

- arithmetic: `+`, `-`, `*`, `/`
- numeric comparison: `<`, `<=`, `>`, `>=`, `=`
- boolean operations: `and`, `or`, `not`
- explicit result constructors: `ok`, `err`
- optional values: `some`, `none`
- structured JSON: `decode-json`, `encode-json`, `json-schema`
- immutable vectors: `length`, `at`, `append`
- immutable dictionaries: `dict`, `dict/get`, `dict/put`, `dict/remove`,
  `dict/keys`, `dict/values`, `dict/contains-key`, `dict/size`
- immutable sets: `set`, `set/add`, `set/remove`, `set/contains`, `set/values`,
  `set/size`, `set/union`, `set/intersection`, `set/difference`
- vector processing: `map`, `filter`, `fold`, `range`, `slice`, `reverse`,
  `contains`
- strings: `string-length`, `concat`, `substring`, `split`, `join`, `trim`,
  `to-string`, `parse-int`, `parse-float`
- host input: `args`, `read-all`, `read-text`
- output: `print`
- union type constructor used by the type checker: `U`
- result type constructor used by the type checker: `Result`

`print` accepts zero or more positional arguments and returns `void`.

Vector operations retain fixed structural types:

```yin
(define values (append [1 "two"] [true]))
(length values) -- 3 : Int
(at values 1)   -- "two" : String
```

A dynamic `at` index produces the union of all possible element types. Vector
indices are zero-based and checked both statically when possible and at
runtime. `append` constructs a new vector and does not modify either input.

Higher-order operations accept annotated source functions:

```yin
(define doubled
  (map [1 2 3]
    (fun ([value Int] [-> Int]) (* value 2))))
(fold doubled 0
  (fun ([total Int] [value Int] [-> Int]) (+ total value)))
```

String escapes include `\\n`, `\\r`, `\\t`, `\\"`, `\\\\`, and `\\u` followed
by four hexadecimal digits. Numeric parsing returns either the requested number
or `false`, making failure explicit through a union and `match`.

The CLI exposes arguments after the source filename through `args`:

```bash
yin examples/cli/parse-values.yin 10 bad 32
```

`read-all` reads standard input. `read-text` reads a UTF-8 file in the CLI but
is deliberately unavailable in the browser runtime.

For structured pipelines, `--json` reserves stdout for the final raw JSON:

```bash
yin --json program.yin < request.json
```

The program must return `String` or `(Result String E)`. `Ok String` is
unwrapped, program `print` output is routed to stderr, and an `Err` payload is
JSON-encoded with a non-zero process status.
