import os

with open("examples/gui_vulkan_paint.rs", "r", encoding="utf-8") as f:
    code = f.read()

code = code.replace('Some("VulkanCanvas widget example")', 'Some("Vulkan MS Paint")')
code = code.replace('Some("Vulkan canvas with controls (toggle spin with checkbox)")', 'Some("Draw on the canvas using your mouse!")')

with open("examples/gui_vulkan_paint.rs", "w", encoding="utf-8") as f:
    f.write(code)
