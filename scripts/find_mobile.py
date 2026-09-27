import re
from pathlib import Path

backlog = Path('docs/backlog.md').read_text(encoding='utf-8')
lines = backlog.splitlines()

print(f"Total lines in backlog: {len(lines)}")
for i, l in enumerate(lines):
    if re.search(r'\|\s*B-1(0[1-9]|1[0-7])\s*\|', l) or 'mobile' in l.lower() or 'android' in l.lower() or 'ios' in l.lower():
        if l.strip().startswith('| B-'):
            print(f"Row {i+1}: {l[:120]}")
        elif '##' in l:
            print(f"Heading {i+1}: {l}")
