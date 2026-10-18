# Public benchmark evidence

- [Public benchmark claims](benchmarks.md) — generated from immutable publish
  bundles; Markdown is the source of truth and [index.html](index.html) is the
  static mirror.
- [Reproduction package](reproduction.md) — verify and reproduce one cell, or
  record why the local host is not comparable.
- [Public discrepancy log](discrepancies.md) — external reruns, confirmations,
  and contradictions.
- [Reproduction evidence](reproduction-runs/) — one JSON record per attempt.
- [Publish bundles](bundles/) — immutable raw artifacts and pinned manifests.

Regenerate the page with:

```sh
python scripts/benchmarks/publish/generate_public_page.py
python scripts/benchmarks/publish/generate_public_page.py --check
python -m unittest discover -s scripts/benchmarks/publish -p 'test_*.py'
```
