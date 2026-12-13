-- Net price after a 10% bulk discount, as a Lean-style executable spec.
def net (qty : Nat) (price : Nat) : Nat := price * qty - price * qty / 10
