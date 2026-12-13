# File formats

TPT Mathica reads four kinds of input. Each has its own command, and each
command rejects the others' files. The examples below all run as written.

| Format | Command | Extension (convention) | Comments |
| --- | --- | --- | --- |
| Declarations | `check` | `.tpt` | `//` and `/* ... */` |
| Challenge | `challenge` | `.tpt` | `--` |
| Dialects | `dsl`, `stress` | `.econ`, `.logic`, `.crypto` | `--` |
| Lean lemma export | `lean import` | `.json` | none (JSON) |

The extension does not select the format. The command does.

## 1. Declarations (`check`)

A file is a sequence of declarations. Each one is checked in order, and a
definition is visible to every declaration after it.

```text
definition two : nat := 2
theorem two_is_two : two = 2 := refl
theorem every_nat_equals_itself : forall n : nat, n = n := fun n : nat, refl
```

### Declarations

| Form | Meaning |
| --- | --- |
| `definition NAME : TYPE := BODY` | A named value. The body must have the stated type. |
| `theorem NAME : STATEMENT := PROOF` | A statement and a term-mode proof of it. |
| `conjecture NAME : STATEMENT` | A statement with no proof. It is only checked to be well-formed. |

### Statements

- `nat` is the natural-number type. `bool`, `Type` and `Fin n` also exist.
- Equality: `a = b`. Comparisons: `<`, `<=`, `>`, `>=`.
- Arithmetic: `+`, `-` (truncated at 0 on `nat`), `*`, `/` and `%` follow Lean
  semantics: `n / 0 = 0` and `n % 0 = n`.
- Logic: `not`, `and`, `or`, `->`.
- Quantifier: `forall x : T, BODY`.

### Proofs (term mode)

- `refl` proves an equality whose two sides are equal by computation.
  `refl` takes no argument.
- `fun x : T, BODY` proves a `forall` or an implication. The binder needs a type.
  The arrow form `fun x : T => BODY` is not accepted.

Equalities that need induction, such as `forall n : nat, n + 0 = n`, cannot be
proved yet. `refl` correctly rejects them, because `n + 0` does not reduce when
`n` is a variable. Induction is available in the tactic layer, but not in this
file format.

### Errors

`check` prints `[OK]` or `[FAIL]` per declaration, with the reason on a
failure. A file that does not parse stops the run with `parse error: ...`.

## 2. Challenge files (`challenge`)

Challenge files state a claim and ask what it depends on. The sections are
`variables:`, `assumptions:`, `axioms:` and `claim:`. Only `nat` variables are
supported.

```text
-- Is the square of a positive number greater than the number itself?
-- Not quite: n = 1 breaks it, so the verdict is MISSING_ASSUMPTION.
variables:
  n : nat

assumptions:
  n > 0

claim:
  n * n > n
```

`axioms:` takes labelled hypotheses (`label : statement`). The challenge then
reports whether the verdict depends on them. See `examples/challenges/`.

## 3. Dialects (`dsl`, `stress`)

Dialect files describe a domain: `econ` (pricing rules), `logic` (knights and
knaves) or `crypto` (toy ciphers). Pick a dialect with `--domain`, or let the
file extension choose it.

### econ

```text
-- Comments start with two dashes.
var qty, price : nat

rule bulk : qty >= 10 => discount = 10
rule vip : price > 500 => discount = 25

property discount_bounded : discount <= 25
```

- `var NAMES : nat` declares inputs.
- `rule NAME : GUARD => TARGET = EXPR` sets a target when its guard holds.
- `property NAME : STATEMENT` must hold for every input the stress engine tries.

### logic

```text
person A, B
A says (A is knave) or (B is knave)
B says A is knave
```

Each `says` line gives what the speaker claims. Every person is a knight (always
true) or a knave (always false). Solutions are found by enumerating all
assignments, capped at 20 people.

### crypto

```text
var m, k : nat
def caesar(x, k) = (x + k) % 26
def decrypt(x, k) = (x + 26 - k % 26) % 26
property roundtrip : m < 26 -> decrypt (caesar m k) k = m
```

Calls are juxtaposed: `decrypt (caesar m k) k`. Parenthesise arguments that
are themselves calls.

## 4. Lean lemma export (`lean import`)

A JSON file with a `format` tag and a list of lemmas. Each statement is
translated into the surface syntax and checked for well-formedness. A leading
byte-order mark is accepted.

```json
{
  "format": "tpt-mathica-lean/1",
  "lemmas": [
    { "name": "Nat.add_zero", "statement": "forall n : Nat, n + 0 = n", "kind": "theorem" }
  ]
}
```

Lean's `∀` and the ASCII `forall` are both accepted. Lean proofs are never
accepted: an imported lemma is only ever `STATEMENT OK` or `RAW ONLY`.
