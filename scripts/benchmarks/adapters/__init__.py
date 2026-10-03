"""Benchmark task adapters for BENCH-001/1.0.0."""

from .form_adapter import FormTaskAdapter
from .table_adapter import TableTaskAdapter
from .log_adapter import LogTaskAdapter

__all__ = ["FormTaskAdapter", "TableTaskAdapter", "LogTaskAdapter"]
