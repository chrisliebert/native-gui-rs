import os

with open("examples/gui_widget_vulkan_canvas.rs", "r", encoding="utf-8") as f:
    lines = f.readlines()

out = []
in_record_cmd = False
in_draw_frame = False
skip_next_lines = 0

for i, line in enumerate(lines):
    if skip_next_lines > 0:
        skip_next_lines -= 1
        continue
    
    if 'vk::PrimitiveTopology::TRIANGLE_LIST' in line:
        line = line.replace('vk::PrimitiveTopology::TRIANGLE_LIST', 'vk::PrimitiveTopology::LINE_LIST')
        
    if 'use std::time::Instant;' in line:
        out.append(line)
        out.append('    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};\n')
        out.append('    use windows::Win32::Graphics::Gdi::ScreenToClient;\n')
        out.append('    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;\n')
        out.append('    use windows::Win32::Foundation::{HWND, POINT};\n')
        continue
        
    if '(size_of::<Vertex>() * BASE_CUBE_VERTICES.len()) as vk::DeviceSize' in line:
        line = line.replace('BASE_CUBE_VERTICES.len()', '100000')
        
    if 'let (index_buffer, index_buffer_memory) = create_buffer(' in line:
        skip_next_lines = 6
        continue
        
    if 'upload_indices(&device, index_buffer_memory, &BASE_CUBE_INDICES)?;' in line:
        continue
        
    if 'index_buffer,' in line and 'vertex_buffer_memory,' in lines[i-1]:
        continue
    if 'index_buffer_memory,' in line and 'index_buffer,' in lines[i-1]:
        continue
        
    if 'index_buffer: vk::Buffer,' in line and 'vertex_buffer: vk::Buffer,' in lines[i-1]:
        out.append('        pub points: Vec<Vertex>,\n')
        continue
    if 'index_buffer_memory: vk::DeviceMemory,' in line and 'index_buffer: vk::Buffer,' in lines[i-1]:
        continue
        
    if 'index_buffer_memory: vk::DeviceMemory,' in line and 'vertex_buffer_memory: vk::DeviceMemory,' in lines[i-1]:
        continue
        
    if 'index_buffer,' in line and 'vertex_buffer,' in lines[i-1] and 'self.vertex_buffer,' not in lines[i-1]:
        out.append('                points: Vec::new(),\n')
        continue
    if 'index_buffer_memory,' in line and 'index_buffer,' in lines[i-1] and 'self.index_buffer,' not in lines[i-1]:
        continue
        
    if 'index_buffer: vk::Buffer,' in line and 'vertex_buffer: vk::Buffer,' in lines[i-1] and 'fn record_command_buffer' not in "".join(lines[i-10:i]):
        # This is record_command_buffer definition
        continue
    if 'index_count: u32,' in line and 'index_buffer: vk::Buffer,' in lines[i-1]:
        line = line.replace('index_count: u32', 'vertex_count: u32')
        
    if 'self.index_buffer,' in line and 'self.vertex_buffer,' in lines[i-1]:
        continue
    if 'BASE_CUBE_INDICES.len() as u32,' in line and 'self.index_buffer,' in lines[i-1]:
        line = line.replace('BASE_CUBE_INDICES.len() as u32,', 'self.points.len() as u32,')
        
    if 'device.cmd_bind_index_buffer(command_buffer, index_buffer, 0, vk::IndexType::UINT32);' in line:
        continue
        
    if 'device.cmd_draw_indexed(command_buffer, index_count, 1, 0, 0, 0);' in line:
        line = line.replace('device.cmd_draw_indexed(command_buffer, index_count, 1, 0, 0, 0);', 'device.cmd_draw(command_buffer, vertex_count, 1, 0, 0);')
        
    if 'pub fn draw_frame(&mut self) -> GuiResult<()> {' in line:
        in_draw_frame = True
        out.append('        pub fn draw_frame(&mut self, hwnd: isize) -> GuiResult<()> {\n')
        out.append("""        unsafe {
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
""")
        continue
        
    if in_draw_frame:
        if 'let current_time = Instant::now();' in line:
            # We skip until before let (image_index, _)
            pass
        if 'self.spin_phase_seconds += delta_seconds * self.spin_speed;' in line:
            pass
        if 'self.last_frame_at = current_time;' in line:
            in_draw_frame = False
            # But wait, we still need the rest of draw_frame
            # Actually, let's just let the normal draw frame run, just replacing push constants if needed.
            
    if 'let push_constants = [' in line:
        line = line.replace('self.spin_phase_seconds,', '0.0,')
        
    if 'renderer.draw_frame()' in line:
        line = line.replace('renderer.draw_frame()', 'renderer.draw_frame(hwnd)')
        
    if 'let mut renderer = match vulkan_cube::create_cube_renderer(handle) {' in line:
        out.append("""    let hwnd = match handle {
        native_gui_rs::VulkanCanvasHandle::Win32 { hwnd, .. } => hwnd as isize,
        _ => panic!("Not supported"),
    };
""")
        out.append(line)
        continue
        
    if 'self.device.destroy_buffer(self.index_buffer, None);' in line:
        continue
    if 'self.device.free_memory(self.index_buffer_memory, None);' in line:
        continue
        
    out.append(line)

with open("examples/gui_vulkan_paint.rs", "w", encoding="utf-8") as f:
    f.writelines(out)
