"""Core entity models and orchestrator."""
from .pipeline import run_pipeline

class DataCore:
    def __init__(self):
        self.count = run_pipeline()

    def get_count(self):
        return self.count
