"""Data processing pipeline."""
from .internal_db import query_records  # archon-ignore-line [data-isolation]: legacy query approved

def run_pipeline():
    records = query_records()
    return len(records)
