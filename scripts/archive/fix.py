import re

with open('examples/gui_vulkan_paint.rs', 'r', encoding='utf-8') as f:
    code = f.read()

# 1. Topology
code = code.replace('vk::PrimitiveTopology::TRIANGLE_LIST', 'vk::PrimitiveTopology::LINE_LIST')

# 2. Add Win32 imports
code = code.replace('use std::time::Instant;', 'use std::time::Instant;\n    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};\n    use windows::Win32::Graphics::Gdi::{ScreenToClient};\n    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos};\n    use windows::Win32::Foundation::{HWND, POINT};')

# 3. Increase buffer size
code = code.replace('(size_of::<Vertex>() * BASE_CUBE_VERTICES.len()) as vk::DeviceSize', '(size_of::<Vertex>() * 100000) as vk::DeviceSize')

# 4. Remove index buffer creation & uploading
code = re.sub(r'let \(index_buffer, index_buffer_memory\) = create_buffer\([\s\S]*?vk::BufferUsageFlags::INDEX_BUFFER,\n\s*\)\?;', '', code)
code = code.replace('upload_indices(&device, index_buffer_memory, &BASE_CUBE_INDICES)?;', '')

code = code.replace('vertex_buffer,\n                vertex_buffer_memory,\n                index_buffer,\n                index_buffer_memory,', 'vertex_buffer,\n                vertex_buffer_memory,\n                points: Vec::new(),')


# 5. Modify Renderer struct
code = re.sub(r'vertex_buffer_memory: vk::DeviceMemory,\n\s*index_buffer: vk::Buffer,\n\s*index_buffer_memory: vk::DeviceMemory,', 'vertex_buffer_memory: vk::DeviceMemory,\n        pub points: Vec<Vertex>,', code)

# 6. record_command_buffer arguments
code = re.sub(r'vertex_buffer: vk::Buffer,\n\s*index_buffer: vk::Buffer,\n\s*index_count: u32,', 'vertex_buffer: vk::Buffer,\n        vertex_count: u32,', code)

# 7. record_command_buffer call
code = re.sub(r'self\.vertex_buffer,\n\s*self\.index_buffer,\n\s*BASE_CUBE_INDICES\.len\(\) as u32,', 'self.vertex_buffer,\n                  self.points.len() as u32,', code)

# 8. Command buffer draw call
code = code.replace('device.cmd_bind_index_buffer(command_buffer, index_buffer, 0, vk::IndexType::UINT32);', '')
code = code.replace('device.cmd_draw_indexed(command_buffer, index_count, 1, 0, 0, 0);', 'device.cmd_draw(command_buffer, vertex_count, 1, 0, 0);')

# 9. Modify draw_frame to add drawing logic and re-upload vertices
draw_frame_replacement = """pub fn draw_frame(&mut self, hwnd: isize) -> GuiResult<()> {
        unsafe {
            if (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 {
                let mut pt = POINT::default();
                if GetCursorPos(&mut pt).is_ok() {
                    let hwnd_struct = HWND(hwnd as *mut _);
                    let _ = ScreenToClient(hwnd_struct, &mut pt);
                    
                    let w = self.swapchain_extent.width as f32;
                    let h = self.swapchain_extent.height as f32;
                    
                    let ndc_x = (pt.x as f32 / w) * 2.0 - 1.0;
                    let ndc_y = (pt.y as f32 / h) * 2.0 - 1.0;
                    
                    let aspect = (w / h).max(0.0001);
                    let f = 2.41421356;
                    
                    let x_in = ndc_x * 4.0 / (f / aspect);
                    let y_in = ndc_y * 4.0 / f;
                    
                    if self.points.len() < 99990 {
                        let new_pt = Vertex { pos: [x_in, y_in, 0.0], color: [0.0, 1.0, 0.0] };
                        
                        if !self.points.is_empty() && self.points.len() % 2 != 0 {
                            let last_pt = *self.points.last().unwrap();
                            self.points.push(last_pt);
                            self.points.push(new_pt);
                        } else {
                            self.points.push(new_pt);
                        }
                    }
                }
            } else {
                if self.points.len() % 2 != 0 {
                    self.points.pop();
                }
            }
        }
        
        if !self.points.is_empty() {
            upload_vertices(&self.device, self.vertex_buffer_memory, &self.points)?;
        }
"""
code = code.replace('pub fn draw_frame(&mut self) -> GuiResult<()> {', draw_frame_replacement)

# 10. Update the call to draw_frame
code = code.replace('renderer.draw_frame()', 'renderer.draw_frame(hwnd)')

handle_init = """
    let hwnd = match handle {
        native_gui_rs::VulkanCanvasHandle::Win32 { hwnd, .. } => hwnd as isize,
        _ => panic!("Not supported"),
    };
    let mut renderer = match vulkan_cube::create_cube_renderer(handle) {"""
code = code.replace('let mut renderer = match vulkan_cube::create_cube_renderer(handle) {', handle_init)

# Fix cleanup for index_buffer
code = code.replace('self.device.destroy_buffer(self.index_buffer, None);', '')
code = code.replace('self.device.free_memory(self.index_buffer_memory, None);', '')

with open('examples/gui_vulkan_paint.rs', 'w', encoding='utf-8') as f:
    f.write(code)
