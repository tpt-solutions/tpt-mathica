# Domain packs

Small, self-contained rule sets for common business calculations. Each pack
is an `econ` spec: `var` declarations, `rule`s that set a result, and
`property` claims. Each pack ships with a buggy twin, which shows what the
checker reports when the rules are wrong.

| Pack | Correct file | Buggy twin | What the buggy one shows |
| --- | --- | --- | --- |
| Progressive income tax | `tax_brackets.econ` (holds) | `tax_brackets_buggy.econ` | A `>=` guard overlaps the lower bracket, and the rules check reports a conflict. |
| Unit conversion (cm to inches, rounded down) | `unit_conversion.econ` (holds) | `unit_conversion_buggy.econ` | Rounding up overstates the length at 1 cm. |
| Shift pay (scheduling) | `shift_pay.econ` (holds) | none | Overtime above 8 hours, paid at 3 per hour. |

Run any of them with:

    tpt-mathica stress examples/packs/tax_brackets.econ

The exit status is 1 when a property fails or two rules conflict, so a pack
can gate a pull request, as `.github/workflows/rules-gate.yml` does for
changed `.econ` files.

Results are sampled checks, not proofs. The golden tests in
`crates/tpt-mathica-cli/tests/golden.rs` pin each verdict above.

To write a new pack, copy one of the correct files, change the rules, and add a
property that states what must always be true. Then write a buggy twin that a
careful reviewer might plausibly ship.
