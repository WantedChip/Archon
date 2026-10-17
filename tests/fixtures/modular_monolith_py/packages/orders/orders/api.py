"""Public API for orders domain."""

class OrderApi:
    def create_order(self, customer_id: str, amount: float):
        return {"order_id": "ORD-123", "customer_id": customer_id, "amount": amount}
