"""Private pricing logic internal to orders."""

def compute_tax(amount: float) -> float:
    return amount * 0.20
