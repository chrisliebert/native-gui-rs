import os
from PIL import Image

pngs = [f for f in os.listdir('scratch/gallery_diff') if f.startswith('work_')]
print(f"Total work images: {len(pngs)}")

# Let's inspect each image
for wf in sorted(pngs):
    name = wf[5:]
    w_path = os.path.join('scratch/gallery_diff', wf)
    img = Image.open(w_path)
    
    # Check if there is a scrollbar on the right side of a text area or list
    # Scrollbars on Windows usually have a specific color (gray track ~0xF0F0F0, thumb ~0xCDCDCD)
    # Check width and height
    # Let's print images with dimensions
    print(f"{name:35s}: {img.width}x{img.height}")
