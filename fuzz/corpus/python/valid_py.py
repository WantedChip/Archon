from typing import TYPE_CHECKING, Optional, List
import os
import sys

if TYPE_CHECKING:
    from service.domain import DomainModel

if sys.version_info >= (3, 11):
    import tomllib
else:
    import tomli as tomllib

__all__ = ["Controller", "run_pipeline"]

# archon-ignore-next-line [internal-leak]
from infrastructure.db import get_engine

class Controller:
    def __init__(self, name: str) -> None:
        self.name = name

    def dispatch(self) -> None:
        from worker.lazy import execute_job
        execute_job(self.name)

def run_pipeline():
    c = Controller("main")
    c.dispatch()
