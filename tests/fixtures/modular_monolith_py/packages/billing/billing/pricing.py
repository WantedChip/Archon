"""Pricing and taxation services."""

def calculate_tax(amount: float) -> float:
    """Calculates standard 20% VAT."""
    return round(amount * 0.20, 2)
