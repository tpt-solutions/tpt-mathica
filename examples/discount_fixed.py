# Correct implementation of examples/discount.lean.
import sys

qty, price = int(sys.argv[1]), int(sys.argv[2])
print(price * qty - price * qty // 10)
