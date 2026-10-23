import os
import subprocess
from PIL import Image

res = subprocess.run(['git', 'status', '--porcelain'], capture_output=True, text=True)
modified = []
for line in res.stdout.splitlines():
    p = line[3:].strip()
    if p.startswith('docs/screenshots/windows') and p.endswith('.png') and os.path.exists(p):
        modified.append(p)

print(f"Checking {len(modified)} Windows screenshots...")

# Let's inspect each image
for path in sorted(modified):
    img = Image.open(path)
    fname = os.path.basename(path)
    print(f"{fname}: size={img.size}")
