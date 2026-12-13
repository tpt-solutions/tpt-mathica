# Intentionally buggy implementation of examples/discount.lean.
# The bulk discount is applied per unit price instead of to the total.
import sys

qty, price = int(sys.argv[1]), int(sys.argv[2])
print(price * qty - (price // 10) * qty)
