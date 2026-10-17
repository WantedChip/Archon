"""Shared kernel entities."""
from packages.orders.orders import api

class BaseEntity:
    def __init__(self, id: str):
        self.id = id
        self.order_client = api.OrderApi()
