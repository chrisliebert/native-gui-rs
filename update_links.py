import os

replacements = {
    'docs/widget-reference.md': 'docs/reference/widget-reference.md',
    'docs/widget-expansion-roadmap.md': 'docs/roadmaps/widget-expansion-roadmap.md',
    'docs/claim-evidence-ledger.md': 'docs/quality/claim-evidence-ledger.md',
}

files_to_update = [
    'docs/backlog.md',
    'CHANGELOG.md',
    'book/meta/polish-log.md',
    'book/part-2-building-applications/ch-12-themes-styling-artprov.md',
    'docs/reference/widget-reference.md',
    'docs/roadmaps/widget-expansion-roadmap.md',
    'docs/quality/claim-evidence-ledger.md'
]

for filepath in files_to_update:
    if not os.path.exists(filepath): continue
    with open(filepath, 'r', encoding='utf-8') as f:
        content = f.read()
    new_content = content
    for old, new in replacements.items():
        new_content = new_content.replace(old, new)
    if content != new_content:
        with open(filepath, 'w', encoding='utf-8') as f:
            f.write(new_content)
        print('Updated', filepath)
