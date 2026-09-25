import sys

with open("src/ui.rs", "r", encoding="utf-8") as f:
    content = f.read()

import re

# Remove the enum
content = re.sub(r'/// Native handle information for a `WidgetKind::VulkanCanvas`\.\n#\[derive\(Debug, Clone, Copy, PartialEq, Eq\)\]\npub enum VulkanCanvasHandle \{[^}]+\}\n', '', content, count=1)

# Modify Backend trait
content = re.sub(r'    fn get_vulkan_canvas_handle\(&self, widget_id: WidgetId\) -> GuiResult<VulkanCanvasHandle>;',
                 r'    type NativeHandle;\n    fn native_handle(&self, widget_id: WidgetId) -> GuiResult<Self::NativeHandle>;', content)

# Modify Ui
content = re.sub(
    r'    pub fn vulkan_canvas_handle\(&self, widget_id: WidgetId\) -> GuiResult<VulkanCanvasHandle> \{\n        self\.widget_spec\(widget_id\)\?\n            \.ensure_property\(WidgetProperty::VulkanCanvasHandle\)\?;\n\n        self\.backend\.get_vulkan_canvas_handle\(widget_id\)\n    \}',
    r'    pub fn native_handle(&self, widget_id: WidgetId) -> GuiResult<B::NativeHandle> {\n        self.widget_spec(widget_id)?\n            .ensure_property(WidgetProperty::NativeHandle)?;\n\n        self.backend.native_handle(widget_id)\n    }', content)

# Fix test
content = re.sub(
    r'            \.vulkan_canvas_handle\(canvas\)\n            \.expect\("vulkan canvas handle should be returned"\);\n\n        assert_eq!\(\n            handle,\n            VulkanCanvasHandle::Mock \{\n                token: canvas\.0 as usize,\n            \}\n        \);',
    r'            .native_handle(canvas)\n            .expect("native handle should be returned");\n\n        assert_eq!(handle, canvas.0 as usize);', content)


with open("src/ui.rs", "w", encoding="utf-8") as f:
    f.write(content)

print("Replaced in src/ui.rs")
