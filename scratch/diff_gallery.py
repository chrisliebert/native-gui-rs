import subprocess
import os
import io
from PIL import Image

res = subprocess.run(['git', 'status', '--porcelain'], capture_output=True, text=True)
pngs = []
for line in res.stdout.splitlines():
    p = line[3:].strip()
    if p.startswith('docs/screenshots') and p.endswith('.png') and os.path.exists(p):
        pngs.append(p)

os.makedirs('scratch/gallery_diff', exist_ok=True)
html = ['<html><head><style>',
'body { font-family: sans-serif; background: #222; color: #eee; padding: 20px; }',
'.row { display: flex; margin-bottom: 20px; border-bottom: 1px solid #444; padding-bottom: 15px; }',
'.col { margin-right: 20px; }',
'img { max-height: 350px; border: 1px solid #666; background: #fff; }',
'h3 { margin-top: 0; }',
'</style></head><body><h1>Uncommitted Screenshot Diff</h1>']

for path in pngs:
    head_data = subprocess.run(['git', 'show', f'HEAD:{path}'], capture_output=True).stdout
    fname = os.path.basename(path)
    head_path = f'scratch/gallery_diff/head_{fname}'
    work_path = f'scratch/gallery_diff/work_{fname}'
    
    with open(head_path, 'wb') as f:
        f.write(head_data)
    
    with open(path, 'rb') as f_in, open(work_path, 'wb') as f_out:
        f_out.write(f_in.read())
        
    head_img = Image.open(head_path)
    work_img = Image.open(work_path)
    
    html.append('<div class="row">')
    html.append(f'<div class="col" style="min-width:250px;"><h3>{path}</h3><p>HEAD: {head_img.size}<br>WORK: {work_img.size}</p></div>')
    html.append(f'<div class="col"><b>HEAD</b><br><img src="head_{fname}"></div>')
    html.append(f'<div class="col"><b>WORK</b><br><img src="work_{fname}"></div>')
    html.append('</div>')

html.append('</body></html>')
with open('scratch/gallery_diff/index.html', 'w') as f:
    f.write('\n'.join(html))

print(f'Wrote report with {len(pngs)} images to scratch/gallery_diff/index.html')
