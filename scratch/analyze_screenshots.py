import os
import subprocess
from PIL import Image

def analyze():
    res = subprocess.run(['git', 'status', '--porcelain'], capture_output=True, text=True)
    modified = []
    for line in res.stdout.splitlines():
        p = line[3:].strip()
        if p.startswith('docs/screenshots') and p.endswith('.png') and os.path.exists(p):
            modified.append(p)
            
    print(f"Total modified screenshots in git status: {len(modified)}")
    
    # We want to check which ones have new layout issues
    for path in modified:
        fname = os.path.basename(path)
        head_path = os.path.join('scratch/gallery_diff', f'head_{fname}')
        work_path = path
        
        if not os.path.exists(head_path):
            continue
            
        h_img = Image.open(head_path)
        w_img = Image.open(work_path)
        
        # Check size difference
        dw = w_img.size[0] - h_img.size[0]
        dh = w_img.size[1] - h_img.size[1]
        
        # print if abnormal
        if dw != 0 or dh != 17:
            print(f"[SIZE CHANGE] {fname}: {h_img.size} -> {w_img.size} (dw={dw}, dh={dh})")

analyze()
