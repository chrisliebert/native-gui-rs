import os

with open("examples/gui_vulkan_paint.rs", "r", encoding="utf-8") as f:
    code = f.read()

# 1. Remove pub points from record_command_buffer args
code = code.replace('        pub points: Vec<Vertex>,\n        vertex_count: u32,', '        vertex_count: u32,')

# 2. Fix duplicate vertex_buffer_memory in struct
duplicate_struct = """        vertex_buffer: vk::Buffer,
        vertex_buffer_memory: vk::DeviceMemory,
        index_buffer: vk::Buffer,
        pub vertex_buffer_memory: vk::DeviceMemory,"""
fixed_struct = """        vertex_buffer: vk::Buffer,
        pub vertex_buffer_memory: vk::DeviceMemory,"""
code = code.replace(duplicate_struct, fixed_struct)

# 3. Add self.points.len() back to record_command_buffer call
call_old = """                self.vertex_buffer,
                push_constants,"""
call_new = """                self.vertex_buffer,
                self.points.len() as u32,
                push_constants,"""
code = code.replace(call_old, call_new)

# 4. Fix duplicate .create for window
window_old = """    let window = ui
        .create(WidgetKind::Window, Some("VulkanCanvas widget example"))
        .create(WidgetKind::Window, Some("Vulkan MS Paint"))
        .expect("window should be created");"""
window_new = """    let window = ui
        .create(WidgetKind::Window, Some("Vulkan MS Paint"))
        .expect("window should be created");"""
code = code.replace(window_old, window_new)

# 5. Fix extra argument in .create for title
title_old = """    #[cfg(feature = "vulkan-demo")]
    let title = ui
        .create(
            WidgetKind::Label,
            Some("Vulkan canvas with controls (toggle spin with checkbox)"),
            Some("Draw on the canvas using your mouse!"),
        )
        .expect("label should be created");"""
title_new = """    #[cfg(feature = "vulkan-demo")]
    let title = ui
        .create(
            WidgetKind::Label,
            Some("Draw on the canvas using your mouse!"),
        )
        .expect("label should be created");"""
code = code.replace(title_old, title_new)

with open("examples/gui_vulkan_paint.rs", "w", encoding="utf-8") as f:
    f.write(code)
