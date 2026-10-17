"""Billing invoice logic."""
from packages.orders.orders.api import OrderApi

class InvoiceService:
    def __init__(self):
        self.order_api = OrderApi()

    def generate_invoice(self, customer_id: str, amount: float):
        order = self.order_api.create_order(customer_id, amount)
        return {"invoice_id": "INV-999", "order": order}
