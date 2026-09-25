import sys
import re

def remove_unused(filepath):
    with open(filepath, "r", encoding="utf-8") as f:
        content = f.read()

    # Match ', VulkanCanvasHandle' or 'VulkanCanvasHandle, ' or 'VulkanCanvasHandle'
    content = re.sub(r',\s*VulkanCanvasHandle', '', content)
    content = re.sub(r'VulkanCanvasHandle,\s*', '', content)
    
    with open(filepath, "w", encoding="utf-8") as f:
        f.write(content)

remove_unused("src/backend/mock.rs")
remove_unused("src/backend/windows_win32.rs")
remove_unused("src/backend/linux_gtk.rs")
remove_unused("src/ui.rs")
print("Removed unused imports")
