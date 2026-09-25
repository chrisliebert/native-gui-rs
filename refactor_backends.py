import sys
import re

# Fix src/ui.rs tests
with open("src/ui.rs", "r", encoding="utf-8") as f:
    ui_content = f.read()

ui_content = re.sub(r'\.vulkan_canvas_handle\(', r'.native_handle(', ui_content)
with open("src/ui.rs", "w", encoding="utf-8") as f:
    f.write(ui_content)

# Fix src/backend/mock.rs
with open("src/backend/mock.rs", "r", encoding="utf-8") as f:
    mock_content = f.read()

mock_content = mock_content.replace(r'type NativeHandle;', r'')
mock_content = re.sub(r'impl Backend for MockBackend \{', r'impl Backend for MockBackend {\n    type NativeHandle = usize;', mock_content)
mock_content = re.sub(r'fn get_vulkan_canvas_handle\(&self, widget_id: WidgetId\) -> GuiResult<VulkanCanvasHandle>', r'fn native_handle(&self, widget_id: WidgetId) -> GuiResult<Self::NativeHandle>', mock_content)
mock_content = re.sub(r'WidgetProperty::VulkanCanvasHandle', r'WidgetProperty::NativeHandle', mock_content)
mock_content = re.sub(r'Ok\(VulkanCanvasHandle::Mock \{\s*token: widget_id\.0 as usize,\s*\}\)', r'Ok(widget_id.0 as usize)', mock_content)

with open("src/backend/mock.rs", "w", encoding="utf-8") as f:
    f.write(mock_content)

# Fix src/backend/windows_win32.rs
with open("src/backend/windows_win32.rs", "r", encoding="utf-8") as f:
    win_content = f.read()

win_content = re.sub(r'impl Backend for Win32Backend \{', r'impl Backend for Win32Backend {\n    type NativeHandle = (usize, usize);', win_content)
win_content = re.sub(r'fn get_vulkan_canvas_handle\(&self, widget_id: WidgetId\) -> GuiResult<VulkanCanvasHandle>', r'fn native_handle(&self, widget_id: WidgetId) -> GuiResult<Self::NativeHandle>', win_content)
win_content = re.sub(r'WidgetProperty::VulkanCanvasHandle', r'WidgetProperty::NativeHandle', win_content)
win_content = re.sub(r'Ok\(VulkanCanvasHandle::Win32 \{\s*hwnd: widget\.hwnd as usize,\s*hinstance: self\.hinstance as usize,\s*\}\)', r'Ok((widget.hwnd as usize, self.hinstance as usize))', win_content)
win_content = re.sub(r'Ok\(VulkanCanvasHandle::Win32 \{\s*hwnd:\s*widget\.hwnd as usize,\s*hinstance:\s*self\.hinstance as usize,\s*\}\)', r'Ok((widget.hwnd as usize, self.hinstance as usize))', win_content)

with open("src/backend/windows_win32.rs", "w", encoding="utf-8") as f:
    f.write(win_content)

# Fix src/backend/linux_gtk.rs
with open("src/backend/linux_gtk.rs", "r", encoding="utf-8") as f:
    gtk_content = f.read()

gtk_content = re.sub(r'impl Backend for GtkBackend \{', r'impl Backend for GtkBackend {\n    type NativeHandle = (usize, usize);', gtk_content)
gtk_content = re.sub(r'fn get_vulkan_canvas_handle\(&self, widget_id: WidgetId\) -> GuiResult<VulkanCanvasHandle>', r'fn native_handle(&self, widget_id: WidgetId) -> GuiResult<Self::NativeHandle>', gtk_content)
gtk_content = re.sub(r'WidgetProperty::VulkanCanvasHandle', r'WidgetProperty::NativeHandle', gtk_content)
gtk_content = re.sub(r'Ok\(VulkanCanvasHandle::Wayland \{\s*surface: wl_surface as usize,\s*display: wl_display as usize,\s*\}\)', r'Ok((wl_surface as usize, wl_display as usize))', gtk_content)
gtk_content = re.sub(r'Ok\(VulkanCanvasHandle::X11 \{\s*window: x_window as u64,\s*display: x_display as usize,\s*\}\)', r'Ok((x_window as usize, x_display as usize))', gtk_content)
gtk_content = re.sub(r'Ok\(VulkanCanvasHandle::Wayland \{\n\s*surface: wl_surface as usize,\n\s*display: wl_display as usize,\n\s*\}\)', r'Ok((wl_surface as usize, wl_display as usize))', gtk_content)
gtk_content = re.sub(r'Ok\(VulkanCanvasHandle::X11 \{\n\s*window: x_window as u64,\n\s*display: x_display as usize,\n\s*\}\)', r'Ok((x_window as usize, x_display as usize))', gtk_content)

with open("src/backend/linux_gtk.rs", "w", encoding="utf-8") as f:
    f.write(gtk_content)

print("Done")
