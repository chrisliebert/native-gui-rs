//! Interactive GPU canvas demo (Vulkan on Linux/Windows, Metal on macOS).
//!
//! Gallery captures set `NATIVE_GUI_SCREENSHOT_MODE` so the cube freezes at one
//! shared pose across platforms (B-1334).

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[allow(dead_code)]
/// B-1334: gallery captures freeze the cube at one shared pose.
fn screenshot_mode_enabled() -> bool {
    std::env::var_os("NATIVE_GUI_SCREENSHOT_MODE").is_some()
        || std::env::var_os("NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS").is_some()
        || std::env::var_os("NATIVE_GUI_GPU_PAINT_AUTOCLOSE_MS").is_some()
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[allow(dead_code)]
const SCREENSHOT_CUBE_PHASE: f32 = reference_cube::SCREENSHOT_PHASE;

/// Reference cube pose and projection shared by every lane.
///
/// The Win32 (`paint_colored_cube`) and GTK (`paint_demo_cube`) CPU cubes draw
/// the cube at a fixed yaw/pitch with `min(w, h) * 0.28 / (z + 4)` scaling and
/// the centre at 52% of the canvas height. The Metal shader used a different
/// pitch sign, a 0.23 scale and a 45° perspective, so the macOS capture showed
/// a different face set, size and position (B-1480). The Metal path now feeds
/// the shader the same pose and reproduces this projection; the tests below pin
/// the shader math (mirrored in Rust) to the CPU projection.
#[allow(dead_code)]
mod reference_cube {
    /// Yaw used by the Win32/GTK CPU demo cubes.
    pub const YAW: f32 = 0.65;
    /// Pitch used by the Win32/GTK CPU demo cubes.
    pub const PITCH: f32 = -0.45;
    /// Phase at which screenshot mode freezes the animation.
    pub const SCREENSHOT_PHASE: f32 = 0.7;

    /// Pose for an animation phase; equals (`YAW`, `PITCH`) at the screenshot phase.
    pub fn pose_for_phase(phase: f32) -> (f32, f32) {
        let dt = phase - SCREENSHOT_PHASE;
        (YAW + dt * 0.9, PITCH - dt * 0.6)
    }

    fn rotate(v: [f32; 3], yaw: f32, pitch: f32) -> [f32; 3] {
        let (sy, cy) = yaw.sin_cos();
        let (sx, cx) = pitch.sin_cos();
        let x1 = v[0] * cy + v[2] * sy;
        let z1 = -v[0] * sy + v[2] * cy;
        let y2 = v[1] * cx - z1 * sx;
        let z2 = v[1] * sx + z1 * cx;
        [x1, y2, z2]
    }

    /// Screen position (pixels, y down) as drawn by the Win32/GTK CPU cube.
    pub fn cpu_screen_point(v: [f32; 3], width: f32, height: f32) -> [f32; 2] {
        let r = rotate(v, YAW, PITCH);
        let scale = width.min(height) * 0.28 / (r[2] + 4.0);
        [width * 0.5 + r[0] * scale, height * 0.52 - r[1] * scale]
    }

    /// Rust mirror of the Metal `vertex_main` shader: clip-space x/y and depth.
    pub fn metal_clip_point(v: [f32; 3], yaw: f32, pitch: f32, aspect: f32) -> [f32; 3] {
        let r = rotate(v, yaw, pitch);
        let k = 0.56 / (r[2] + 4.0);
        let (sx, sy) = if aspect >= 1.0 {
            (k / aspect, k)
        } else {
            (k, k * aspect)
        };
        [r[0] * sx, -0.04 + r[1] * sy, 0.5 - r[2] * 0.1]
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        const CORNERS: [[f32; 3]; 8] = [
            [-1.0, -1.0, -1.0],
            [1.0, -1.0, -1.0],
            [1.0, 1.0, -1.0],
            [-1.0, 1.0, -1.0],
            [-1.0, -1.0, 1.0],
            [1.0, -1.0, 1.0],
            [1.0, 1.0, 1.0],
            [-1.0, 1.0, 1.0],
        ];

        #[test]
        fn screenshot_phase_uses_the_cpu_reference_pose() {
            let (yaw, pitch) = pose_for_phase(SCREENSHOT_PHASE);
            assert!((yaw - YAW).abs() < 1e-6);
            assert!((pitch - PITCH).abs() < 1e-6);
            assert!((SCREENSHOT_PHASE - super::super::SCREENSHOT_CUBE_PHASE).abs() < 1e-6);
        }

        #[test]
        fn metal_projection_matches_cpu_cube_for_landscape_and_portrait_canvases() {
            for (w, h) in [(900.0_f32, 500.0_f32), (960.0, 560.0), (400.0, 640.0)] {
                for v in CORNERS {
                    let cpu = cpu_screen_point(v, w, h);
                    let clip = metal_clip_point(v, YAW, PITCH, w / h);
                    let px = (clip[0] + 1.0) * 0.5 * w;
                    let py = (1.0 - clip[1]) * 0.5 * h;
                    assert!(
                        (px - cpu[0]).abs() < 0.01,
                        "x {v:?} {w}x{h}: {px} vs {}",
                        cpu[0]
                    );
                    assert!(
                        (py - cpu[1]).abs() < 0.01,
                        "y {v:?} {w}x{h}: {py} vs {}",
                        cpu[1]
                    );
                }
            }
        }

        #[test]
        fn metal_depth_keeps_the_cpu_painter_order() {
            // CPU painters draw faces in ascending rotated z, so larger z is on
            // top; with MTLCompareFunctionLess the nearer face needs smaller depth.
            let a = metal_clip_point([1.0, 1.0, 1.0], YAW, PITCH, 1.6);
            let b = metal_clip_point([-1.0, -1.0, -1.0], YAW, PITCH, 1.6);
            let za = super::rotate([1.0, 1.0, 1.0], YAW, PITCH)[2];
            let zb = super::rotate([-1.0, -1.0, -1.0], YAW, PITCH)[2];
            assert_eq!(za > zb, a[2] < b[2]);
            assert!((0.0..=1.0).contains(&a[2]) && (0.0..=1.0).contains(&b[2]));
        }
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{Color, ContainerDirection, Ui, WidgetKind};

#[cfg(all(
    any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
    ),
    feature = "vulkan-demo",
))]
mod vulkan_cube {
    use ash::{util, vk, Entry};
    use native_gui::{GuiError, GuiResult, VulkanCanvasHandle};
    use std::ffi::CString;
    use std::io::Cursor;
    use std::mem::size_of;
    use std::time::Instant;
    #[cfg(all(target_os = "windows", feature = "windows-backend"))]
    use windows::Win32::Foundation::{HWND, POINT};
    #[cfg(all(target_os = "windows", feature = "windows-backend"))]
    use windows::Win32::Graphics::Gdi::ScreenToClient;
    #[cfg(all(target_os = "windows", feature = "windows-backend"))]
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    #[cfg(all(target_os = "windows", feature = "windows-backend"))]
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    struct Vertex {
        pos: [f32; 3],
        color: [f32; 3],
    }

    #[derive(Clone, Copy)]
    struct CubeVertex {
        pos: [f32; 3],
        color: [f32; 3],
    }

    const BASE_CUBE_VERTICES: [CubeVertex; 8] = [
        CubeVertex {
            pos: [-1.0, -1.0, -1.0],
            color: [1.0, 0.0, 0.0],
        },
        CubeVertex {
            pos: [1.0, -1.0, -1.0],
            color: [0.0, 1.0, 0.0],
        },
        CubeVertex {
            pos: [1.0, 1.0, -1.0],
            color: [0.0, 0.0, 1.0],
        },
        CubeVertex {
            pos: [-1.0, 1.0, -1.0],
            color: [1.0, 1.0, 0.0],
        },
        CubeVertex {
            pos: [-1.0, -1.0, 1.0],
            color: [1.0, 0.0, 1.0],
        },
        CubeVertex {
            pos: [1.0, -1.0, 1.0],
            color: [0.0, 1.0, 1.0],
        },
        CubeVertex {
            pos: [1.0, 1.0, 1.0],
            color: [1.0, 0.5, 0.0],
        },
        CubeVertex {
            pos: [-1.0, 1.0, 1.0],
            color: [0.5, 0.0, 1.0],
        },
    ];

    pub struct VulkanCubeRenderer {
        _entry: Entry,
        instance: ash::Instance,
        surface_loader: ash::khr::surface::Instance,
        surface: vk::SurfaceKHR,
        physical_device: vk::PhysicalDevice,
        device: ash::Device,
        graphics_queue: vk::Queue,
        present_queue: vk::Queue,
        queue_family_index: u32,
        swapchain_loader: ash::khr::swapchain::Device,
        swapchain: vk::SwapchainKHR,
        swapchain_extent: vk::Extent2D,
        swapchain_image_views: Vec<vk::ImageView>,
        depth_format: vk::Format,
        depth_image: vk::Image,
        depth_image_memory: vk::DeviceMemory,
        depth_image_view: vk::ImageView,
        render_pass: vk::RenderPass,
        pipeline_layout: vk::PipelineLayout,
        graphics_pipeline: vk::Pipeline,
        framebuffers: Vec<vk::Framebuffer>,
        command_pool: vk::CommandPool,
        command_buffers: Vec<vk::CommandBuffer>,
        image_available_semaphore: vk::Semaphore,
        render_finished_semaphore: vk::Semaphore,
        in_flight_fence: vk::Fence,
        vertex_buffer: vk::Buffer,
        vertex_buffer_memory: vk::DeviceMemory,
        points: Vec<Vertex>,
        #[cfg_attr(
            not(all(target_os = "windows", feature = "windows-backend")),
            allow(dead_code)
        )]
        was_mouse_down: bool,
        canvas_handle: VulkanCanvasHandle,
        spin_phase_seconds: f32,
        spin_speed: f32,
        last_frame_at: Instant,
        spinning: bool,
    }

    impl VulkanCubeRenderer {
        pub fn new(canvas_handle: VulkanCanvasHandle) -> GuiResult<Self> {
            let entry = unsafe { Entry::load() }
                .map_err(|e| GuiError::Backend(format!("Failed to load Vulkan entry: {e}")))?;

            let app_info =
                vk::ApplicationInfo::default().api_version(vk::make_api_version(0, 1, 0, 0));
            let mut enabled_extensions = vec![ash::khr::surface::NAME.as_ptr()];
            match canvas_handle {
                VulkanCanvasHandle::Win32 { .. } => {
                    enabled_extensions.push(ash::khr::win32_surface::NAME.as_ptr());
                }
                VulkanCanvasHandle::Wayland { .. } => {
                    enabled_extensions.push(ash::khr::wayland_surface::NAME.as_ptr());
                }
                VulkanCanvasHandle::X11 { .. } => {
                    enabled_extensions.push(ash::khr::xlib_surface::NAME.as_ptr());
                }
                VulkanCanvasHandle::Mock { .. } => {
                    return Err(GuiError::Backend(
                        "Mock backend does not provide a real Vulkan surface".to_owned(),
                    ));
                }
            }

            let create_info = vk::InstanceCreateInfo::default()
                .application_info(&app_info)
                .enabled_extension_names(&enabled_extensions);

            let instance = unsafe { entry.create_instance(&create_info, None) }
                .map_err(|e| GuiError::Backend(format!("Failed to create Vulkan instance: {e}")))?;

            let surface_loader = ash::khr::surface::Instance::new(&entry, &instance);
            let surface = create_surface(&entry, &instance, canvas_handle)?;

            let (physical_device, queue_family_index) =
                pick_physical_device_and_queue_family(&instance, &surface_loader, surface)?;

            let queue_priorities = [1.0_f32];
            let queue_create_info = vk::DeviceQueueCreateInfo::default()
                .queue_family_index(queue_family_index)
                .queue_priorities(&queue_priorities);
            let device_extensions = [ash::khr::swapchain::NAME.as_ptr()];
            let queue_infos = [queue_create_info];
            let device_create_info = vk::DeviceCreateInfo::default()
                .queue_create_infos(&queue_infos)
                .enabled_extension_names(&device_extensions);

            let device =
                unsafe { instance.create_device(physical_device, &device_create_info, None) }
                    .map_err(|e| {
                        GuiError::Backend(format!("Failed to create logical device: {e}"))
                    })?;

            let graphics_queue = unsafe { device.get_device_queue(queue_family_index, 0) };
            let present_queue = graphics_queue;

            let swapchain_loader = ash::khr::swapchain::Device::new(&instance, &device);
            let (
                swapchain,
                _swapchain_images,
                swapchain_image_views,
                swapchain_format,
                swapchain_extent,
            ) = create_swapchain_resources(
                &device,
                physical_device,
                &surface_loader,
                &swapchain_loader,
                surface,
                queue_family_index,
            )?;

            let (depth_image, depth_image_memory, depth_image_view, depth_format) =
                create_depth_resources(&instance, &device, physical_device, swapchain_extent)?;

            let render_pass = create_render_pass(&device, swapchain_format, depth_format)?;
            let (pipeline_layout, graphics_pipeline) =
                create_graphics_pipeline(&device, render_pass, swapchain_extent)?;

            let framebuffers = create_framebuffers(
                &device,
                render_pass,
                &swapchain_image_views,
                depth_image_view,
                swapchain_extent,
            )?;

            let command_pool = create_command_pool(&device, queue_family_index)?;
            let command_buffers =
                allocate_command_buffers(&device, command_pool, framebuffers.len() as u32)?;

            let (vertex_buffer, vertex_buffer_memory) = create_buffer(
                &instance,
                &device,
                physical_device,
                (size_of::<Vertex>() * 100000) as vk::DeviceSize,
                vk::BufferUsageFlags::VERTEX_BUFFER,
            )?;

            let static_vertices: Vec<Vertex> = BASE_CUBE_VERTICES
                .iter()
                .map(|value| Vertex {
                    pos: value.pos,
                    color: value.color,
                })
                .collect();
            upload_vertices(&device, vertex_buffer_memory, &static_vertices)?;

            let semaphore_create_info = vk::SemaphoreCreateInfo::default();
            let image_available_semaphore =
                unsafe { device.create_semaphore(&semaphore_create_info, None) }.map_err(|e| {
                    GuiError::Backend(format!("Failed to create image-available semaphore: {e}"))
                })?;
            let render_finished_semaphore =
                unsafe { device.create_semaphore(&semaphore_create_info, None) }.map_err(|e| {
                    GuiError::Backend(format!("Failed to create render-finished semaphore: {e}"))
                })?;

            let fence_create_info =
                vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED);
            let in_flight_fence = unsafe { device.create_fence(&fence_create_info, None) }
                .map_err(|e| GuiError::Backend(format!("Failed to create in-flight fence: {e}")))?;

            Ok(Self {
                _entry: entry,
                instance,
                surface_loader,
                surface,
                physical_device,
                device,
                graphics_queue,
                present_queue,
                queue_family_index,
                swapchain_loader,
                swapchain,
                swapchain_extent,
                swapchain_image_views,
                depth_format,
                depth_image,
                depth_image_memory,
                depth_image_view,
                render_pass,
                pipeline_layout,
                graphics_pipeline,
                framebuffers,
                command_pool,
                command_buffers,
                image_available_semaphore,
                render_finished_semaphore,
                in_flight_fence,
                vertex_buffer,
                vertex_buffer_memory,
                points: Vec::new(),
                was_mouse_down: false,
                canvas_handle,
                spin_phase_seconds: 0.0,
                spin_speed: 1.0,
                last_frame_at: Instant::now(),
                spinning: true,
            })
        }

        pub fn set_spinning(&mut self, spinning: bool) {
            self.spinning = spinning;
            self.last_frame_at = Instant::now();
        }

        pub fn set_spin_speed(&mut self, spin_speed: f32) {
            self.spin_speed = spin_speed.max(0.0);
        }

        pub fn set_spin_phase(&mut self, spin_phase_seconds: f32) {
            self.spin_phase_seconds = spin_phase_seconds;
        }

        pub fn draw_frame(&mut self, hwnd: isize) -> GuiResult<()> {
            let _ = hwnd;
            #[cfg(all(target_os = "windows", feature = "windows-backend"))]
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
                            let new_pt = Vertex {
                                pos: [x_in, y_in, 0.0],
                                color: [0.0, 1.0, 0.0],
                            };

                            if self.was_mouse_down {
                                if !self.points.is_empty() && self.points.len() % 2 == 0 {
                                    let last_pt = *self.points.last().unwrap();
                                    self.points.push(last_pt);
                                    self.points.push(new_pt);
                                } else {
                                    self.points.push(new_pt);
                                }
                            } else {
                                // First point of a new stroke
                                self.points.push(new_pt);
                            }
                        }
                        self.was_mouse_down = true;
                    }
                } else {
                    if self.points.len() % 2 != 0 {
                        self.points.pop();
                    }
                    self.was_mouse_down = false;
                }
            }

            if !self.points.is_empty() {
                upload_vertices(&self.device, self.vertex_buffer_memory, &self.points)?;
            }
            if self.swapchain == vk::SwapchainKHR::null()
                || self.framebuffers.is_empty()
                || self.command_buffers.is_empty()
            {
                self.recreate_swapchain()?;
                if self.swapchain == vk::SwapchainKHR::null()
                    || self.framebuffers.is_empty()
                    || self.command_buffers.is_empty()
                {
                    return Ok(());
                }
            }

            unsafe {
                self.device
                    .wait_for_fences(&[self.in_flight_fence], true, u64::MAX)
                    .map_err(|e| GuiError::Backend(format!("wait_for_fences failed: {e}")))?;
                self.device
                    .reset_fences(&[self.in_flight_fence])
                    .map_err(|e| GuiError::Backend(format!("reset_fences failed: {e}")))?;
            }

            let now = Instant::now();
            let delta = now.duration_since(self.last_frame_at).as_secs_f32();
            self.last_frame_at = now;
            if super::screenshot_mode_enabled() {
                self.spin_phase_seconds = super::SCREENSHOT_CUBE_PHASE;
            } else if self.spinning {
                self.spin_phase_seconds += delta * self.spin_speed;
            }

            let push_constants =
                build_push_constants(self.spin_phase_seconds, self.swapchain_extent);

            let acquired = unsafe {
                self.swapchain_loader.acquire_next_image(
                    self.swapchain,
                    u64::MAX,
                    self.image_available_semaphore,
                    vk::Fence::null(),
                )
            };

            let (image_index, suboptimal_on_acquire) = match acquired {
                Ok(values) => values,
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                    self.recreate_swapchain()?;
                    return Ok(());
                }
                Err(err) => {
                    return Err(GuiError::Backend(format!(
                        "acquire_next_image failed: {err}"
                    )))
                }
            };

            record_command_buffer(
                &self.device,
                self.command_buffers[image_index as usize],
                self.render_pass,
                self.framebuffers[image_index as usize],
                self.swapchain_extent,
                self.graphics_pipeline,
                self.pipeline_layout,
                self.vertex_buffer,
                self.points.len() as u32,
                push_constants,
            )?;

            let wait_semaphores = [self.image_available_semaphore];
            let wait_stages = [vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT];
            let command_buffers = [self.command_buffers[image_index as usize]];
            let signal_semaphores = [self.render_finished_semaphore];

            let submit_info = vk::SubmitInfo::default()
                .wait_semaphores(&wait_semaphores)
                .wait_dst_stage_mask(&wait_stages)
                .command_buffers(&command_buffers)
                .signal_semaphores(&signal_semaphores);

            unsafe {
                self.device
                    .queue_submit(self.graphics_queue, &[submit_info], self.in_flight_fence)
                    .map_err(|e| GuiError::Backend(format!("queue_submit failed: {e}")))?;
            }

            let swapchains = [self.swapchain];
            let image_indices = [image_index];
            let present_info = vk::PresentInfoKHR::default()
                .wait_semaphores(&signal_semaphores)
                .swapchains(&swapchains)
                .image_indices(&image_indices);

            let present_result = unsafe {
                self.swapchain_loader
                    .queue_present(self.present_queue, &present_info)
            };
            let needs_recreate = suboptimal_on_acquire
                || matches!(
                    present_result,
                    Err(vk::Result::SUBOPTIMAL_KHR) | Err(vk::Result::ERROR_OUT_OF_DATE_KHR)
                );

            match present_result {
                Ok(_)
                | Err(vk::Result::SUBOPTIMAL_KHR)
                | Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                    if needs_recreate {
                        self.recreate_swapchain()?;
                    }
                    Ok(())
                }
                Err(err) => Err(GuiError::Backend(format!("queue_present failed: {err}"))),
            }
        }

        fn recreate_swapchain(&mut self) -> GuiResult<()> {
            if self.current_surface_extent()?.is_none() {
                return Ok(());
            }

            unsafe {
                self.device.device_wait_idle().map_err(|e| {
                    GuiError::Backend(format!(
                        "device_wait_idle before swapchain recreate failed: {e}"
                    ))
                })?;
            }

            self.destroy_swapchain_dependent_resources();

            let (
                swapchain,
                _swapchain_images,
                swapchain_image_views,
                swapchain_format,
                swapchain_extent,
            ) = create_swapchain_resources(
                &self.device,
                self.physical_device,
                &self.surface_loader,
                &self.swapchain_loader,
                self.surface,
                self.queue_family_index,
            )?;

            let (depth_image, depth_image_memory, depth_image_view, depth_format) =
                create_depth_resources(
                    &self.instance,
                    &self.device,
                    self.physical_device,
                    swapchain_extent,
                )?;

            let render_pass = create_render_pass(&self.device, swapchain_format, depth_format)?;
            let (pipeline_layout, graphics_pipeline) =
                create_graphics_pipeline(&self.device, render_pass, swapchain_extent)?;
            let framebuffers = create_framebuffers(
                &self.device,
                render_pass,
                &swapchain_image_views,
                depth_image_view,
                swapchain_extent,
            )?;
            let command_buffers = allocate_command_buffers(
                &self.device,
                self.command_pool,
                framebuffers.len() as u32,
            )?;

            self.swapchain = swapchain;
            self.swapchain_extent = swapchain_extent;
            self.swapchain_image_views = swapchain_image_views;
            self.depth_format = depth_format;
            self.depth_image = depth_image;
            self.depth_image_memory = depth_image_memory;
            self.depth_image_view = depth_image_view;
            self.render_pass = render_pass;
            self.pipeline_layout = pipeline_layout;
            self.graphics_pipeline = graphics_pipeline;
            self.framebuffers = framebuffers;
            self.command_buffers = command_buffers;

            println!(
                "Recreated Vulkan swapchain to {}x{}",
                self.swapchain_extent.width, self.swapchain_extent.height
            );

            Ok(())
        }

        fn current_surface_extent(&self) -> GuiResult<Option<vk::Extent2D>> {
            let capabilities = unsafe {
                self.surface_loader
                    .get_physical_device_surface_capabilities(self.physical_device, self.surface)
                    .map_err(|e| {
                        GuiError::Backend(format!(
                            "surface capabilities query before recreate failed: {e}"
                        ))
                    })?
            };
            Ok(choose_swapchain_extent(capabilities))
        }

        fn destroy_swapchain_dependent_resources(&mut self) {
            unsafe {
                if !self.command_buffers.is_empty() {
                    self.device
                        .free_command_buffers(self.command_pool, &self.command_buffers);
                    self.command_buffers.clear();
                }

                for framebuffer in self.framebuffers.drain(..) {
                    self.device.destroy_framebuffer(framebuffer, None);
                }

                if self.graphics_pipeline != vk::Pipeline::null() {
                    self.device.destroy_pipeline(self.graphics_pipeline, None);
                    self.graphics_pipeline = vk::Pipeline::null();
                }
                if self.pipeline_layout != vk::PipelineLayout::null() {
                    self.device
                        .destroy_pipeline_layout(self.pipeline_layout, None);
                    self.pipeline_layout = vk::PipelineLayout::null();
                }
                if self.render_pass != vk::RenderPass::null() {
                    self.device.destroy_render_pass(self.render_pass, None);
                    self.render_pass = vk::RenderPass::null();
                }

                for view in self.swapchain_image_views.drain(..) {
                    self.device.destroy_image_view(view, None);
                }

                if self.depth_image_view != vk::ImageView::null() {
                    self.device.destroy_image_view(self.depth_image_view, None);
                    self.depth_image_view = vk::ImageView::null();
                }
                if self.depth_image != vk::Image::null() {
                    self.device.destroy_image(self.depth_image, None);
                    self.depth_image = vk::Image::null();
                }
                if self.depth_image_memory != vk::DeviceMemory::null() {
                    self.device.free_memory(self.depth_image_memory, None);
                    self.depth_image_memory = vk::DeviceMemory::null();
                }

                if self.swapchain != vk::SwapchainKHR::null() {
                    self.swapchain_loader
                        .destroy_swapchain(self.swapchain, None);
                    self.swapchain = vk::SwapchainKHR::null();
                }
            }
        }

        pub fn print_summary(&self) {
            println!(
                "Vulkan renderer ready on {:?}: physical_device={:?}, queue_family={}, extent={}x{}",
                self.canvas_handle,
                self.physical_device,
                self.queue_family_index,
                self.swapchain_extent.width,
                self.swapchain_extent.height
            );
        }

        #[allow(dead_code)]
        pub fn wait_idle(&self) -> GuiResult<()> {
            unsafe {
                self.device
                    .device_wait_idle()
                    .map_err(|e| GuiError::Backend(format!("device_wait_idle failed: {e}")))?;
            }

            Ok(())
        }
    }

    impl Drop for VulkanCubeRenderer {
        fn drop(&mut self) {
            unsafe {
                let _ = self.device.device_wait_idle();

                self.device.destroy_buffer(self.vertex_buffer, None);
                self.device.free_memory(self.vertex_buffer_memory, None);

                self.device.destroy_fence(self.in_flight_fence, None);
                self.device
                    .destroy_semaphore(self.render_finished_semaphore, None);
                self.device
                    .destroy_semaphore(self.image_available_semaphore, None);

                self.destroy_swapchain_dependent_resources();

                self.device.destroy_command_pool(self.command_pool, None);
                self.device.destroy_device(None);

                self.surface_loader.destroy_surface(self.surface, None);
                self.instance.destroy_instance(None);
            }
        }
    }

    pub fn create_cube_renderer(
        canvas_handle: VulkanCanvasHandle,
    ) -> GuiResult<VulkanCubeRenderer> {
        VulkanCubeRenderer::new(canvas_handle)
    }

    fn create_surface(
        entry: &Entry,
        instance: &ash::Instance,
        canvas_handle: VulkanCanvasHandle,
    ) -> GuiResult<vk::SurfaceKHR> {
        match canvas_handle {
            VulkanCanvasHandle::Win32 { hwnd, hinstance } => {
                let loader = ash::khr::win32_surface::Instance::new(entry, instance);
                let create_info = vk::Win32SurfaceCreateInfoKHR::default()
                    .hinstance(hinstance as vk::HINSTANCE)
                    .hwnd(hwnd as vk::HWND);
                unsafe { loader.create_win32_surface(&create_info, None) }.map_err(|e| {
                    GuiError::Backend(format!("Failed to create Win32 Vulkan surface: {e}"))
                })
            }
            VulkanCanvasHandle::Wayland { surface, display } => {
                let loader = ash::khr::wayland_surface::Instance::new(entry, instance);
                let create_info = vk::WaylandSurfaceCreateInfoKHR::default()
                    .display(display as *mut vk::wl_display)
                    .surface(surface as *mut vk::wl_surface);
                unsafe { loader.create_wayland_surface(&create_info, None) }.map_err(|e| {
                    GuiError::Backend(format!("Failed to create Wayland Vulkan surface: {e}"))
                })
            }
            VulkanCanvasHandle::X11 { window, display } => {
                let loader = ash::khr::xlib_surface::Instance::new(entry, instance);
                let create_info = vk::XlibSurfaceCreateInfoKHR::default()
                    .dpy(display as *mut vk::Display)
                    .window(window as vk::Window);
                unsafe { loader.create_xlib_surface(&create_info, None) }.map_err(|e| {
                    GuiError::Backend(format!("Failed to create X11 Vulkan surface: {e}"))
                })
            }
            VulkanCanvasHandle::Mock { .. } => Err(GuiError::Backend(
                "Mock backend does not provide a real Vulkan surface".to_owned(),
            )),
        }
    }

    fn pick_physical_device_and_queue_family(
        instance: &ash::Instance,
        surface_loader: &ash::khr::surface::Instance,
        surface: vk::SurfaceKHR,
    ) -> GuiResult<(vk::PhysicalDevice, u32)> {
        let devices = unsafe { instance.enumerate_physical_devices() }
            .map_err(|e| GuiError::Backend(format!("enumerate_physical_devices failed: {e}")))?;

        for physical_device in devices {
            let queue_families =
                unsafe { instance.get_physical_device_queue_family_properties(physical_device) };
            for (index, queue_family) in queue_families.iter().enumerate() {
                let supports_graphics = queue_family.queue_flags.contains(vk::QueueFlags::GRAPHICS);
                if !supports_graphics {
                    continue;
                }

                let supports_present = unsafe {
                    surface_loader
                        .get_physical_device_surface_support(physical_device, index as u32, surface)
                        .map_err(|e| {
                            GuiError::Backend(format!("surface support query failed: {e}"))
                        })?
                };

                if supports_present {
                    return Ok((physical_device, index as u32));
                }
            }
        }

        Err(GuiError::Backend(
            "No physical device found with graphics+present support".to_owned(),
        ))
    }

    #[allow(clippy::type_complexity)]
    fn create_swapchain_resources(
        device: &ash::Device,
        physical_device: vk::PhysicalDevice,
        surface_loader: &ash::khr::surface::Instance,
        swapchain_loader: &ash::khr::swapchain::Device,
        surface: vk::SurfaceKHR,
        queue_family_index: u32,
    ) -> GuiResult<(
        vk::SwapchainKHR,
        Vec<vk::Image>,
        Vec<vk::ImageView>,
        vk::Format,
        vk::Extent2D,
    )> {
        let surface_capabilities = unsafe {
            surface_loader
                .get_physical_device_surface_capabilities(physical_device, surface)
                .map_err(|e| GuiError::Backend(format!("surface capabilities query failed: {e}")))?
        };
        let surface_formats = unsafe {
            surface_loader
                .get_physical_device_surface_formats(physical_device, surface)
                .map_err(|e| GuiError::Backend(format!("surface formats query failed: {e}")))?
        };
        let present_modes = unsafe {
            surface_loader
                .get_physical_device_surface_present_modes(physical_device, surface)
                .map_err(|e| GuiError::Backend(format!("present modes query failed: {e}")))?
        };

        let surface_format = choose_surface_format(&surface_formats)?;
        let present_mode = choose_present_mode(&present_modes);
        let Some(extent) = choose_swapchain_extent(surface_capabilities) else {
            return Err(GuiError::Backend(
                "Vulkan surface extent is zero (window minimized or not ready yet)".to_owned(),
            ));
        };

        let mut image_count = surface_capabilities.min_image_count + 1;
        if surface_capabilities.max_image_count > 0 {
            image_count = image_count.min(surface_capabilities.max_image_count);
        }

        let queue_family_indices = [queue_family_index];
        let create_info = vk::SwapchainCreateInfoKHR::default()
            .surface(surface)
            .min_image_count(image_count)
            .image_format(surface_format.format)
            .image_color_space(surface_format.color_space)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .queue_family_indices(&queue_family_indices)
            .pre_transform(surface_capabilities.current_transform)
            .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
            .present_mode(present_mode)
            .clipped(true);

        let swapchain = unsafe { swapchain_loader.create_swapchain(&create_info, None) }
            .map_err(|e| GuiError::Backend(format!("create_swapchain failed: {e}")))?;

        let images = unsafe { swapchain_loader.get_swapchain_images(swapchain) }
            .map_err(|e| GuiError::Backend(format!("get_swapchain_images failed: {e}")))?;

        let mut image_views = Vec::with_capacity(images.len());
        for image in &images {
            let create_view_info = vk::ImageViewCreateInfo::default()
                .image(*image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(surface_format.format)
                .components(vk::ComponentMapping::default())
                .subresource_range(
                    vk::ImageSubresourceRange::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .base_mip_level(0)
                        .level_count(1)
                        .base_array_layer(0)
                        .layer_count(1),
                );
            let view = unsafe { device.create_image_view(&create_view_info, None) }
                .map_err(|e| GuiError::Backend(format!("create_image_view failed: {e}")))?;
            image_views.push(view);
        }

        Ok((
            swapchain,
            images,
            image_views,
            surface_format.format,
            extent,
        ))
    }

    fn choose_surface_format(formats: &[vk::SurfaceFormatKHR]) -> GuiResult<vk::SurfaceFormatKHR> {
        if formats.is_empty() {
            return Err(GuiError::Backend("No surface formats available".to_owned()));
        }

        if let Some(format) = formats.iter().copied().find(|format| {
            format.format == vk::Format::B8G8R8A8_SRGB
                && format.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
        }) {
            return Ok(format);
        }

        Ok(formats[0])
    }

    fn choose_present_mode(present_modes: &[vk::PresentModeKHR]) -> vk::PresentModeKHR {
        if present_modes.contains(&vk::PresentModeKHR::MAILBOX) {
            return vk::PresentModeKHR::MAILBOX;
        }
        vk::PresentModeKHR::FIFO
    }

    fn choose_swapchain_extent(capabilities: vk::SurfaceCapabilitiesKHR) -> Option<vk::Extent2D> {
        if capabilities.current_extent.width != u32::MAX {
            if capabilities.current_extent.width == 0 || capabilities.current_extent.height == 0 {
                return None;
            }
            return Some(capabilities.current_extent);
        }

        let width = 900.clamp(
            capabilities.min_image_extent.width,
            capabilities.max_image_extent.width,
        );
        let height = 520.clamp(
            capabilities.min_image_extent.height,
            capabilities.max_image_extent.height,
        );

        if width == 0 || height == 0 {
            return None;
        }

        Some(vk::Extent2D { width, height })
    }

    fn create_render_pass(
        device: &ash::Device,
        color_format: vk::Format,
        depth_format: vk::Format,
    ) -> GuiResult<vk::RenderPass> {
        let color_attachment = vk::AttachmentDescription::default()
            .format(color_format)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
            .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .final_layout(vk::ImageLayout::PRESENT_SRC_KHR);

        let depth_attachment = vk::AttachmentDescription::default()
            .format(depth_format)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::DONT_CARE)
            .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
            .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .final_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL);

        let color_attachment_ref = vk::AttachmentReference::default()
            .attachment(0)
            .layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);

        let color_attachment_refs = [color_attachment_ref];
        let depth_attachment_ref = vk::AttachmentReference::default()
            .attachment(1)
            .layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL);
        let subpass = vk::SubpassDescription::default()
            .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
            .color_attachments(&color_attachment_refs)
            .depth_stencil_attachment(&depth_attachment_ref);

        let dependency = vk::SubpassDependency::default()
            .src_subpass(vk::SUBPASS_EXTERNAL)
            .dst_subpass(0)
            .src_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .dst_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE);

        let attachments = [color_attachment, depth_attachment];
        let subpasses = [subpass];
        let dependencies = [dependency];
        let render_pass_info = vk::RenderPassCreateInfo::default()
            .attachments(&attachments)
            .subpasses(&subpasses)
            .dependencies(&dependencies);

        unsafe { device.create_render_pass(&render_pass_info, None) }
            .map_err(|e| GuiError::Backend(format!("create_render_pass failed: {e}")))
    }

    fn create_graphics_pipeline(
        device: &ash::Device,
        render_pass: vk::RenderPass,
        extent: vk::Extent2D,
    ) -> GuiResult<(vk::PipelineLayout, vk::Pipeline)> {
        let vert_code = util::read_spv(&mut Cursor::new(
            include_bytes!("shaders/cube.vert.spv").as_slice(),
        ))
        .map_err(|e| GuiError::Backend(format!("Failed to read vertex shader SPIR-V: {e}")))?;
        let frag_code = util::read_spv(&mut Cursor::new(
            include_bytes!("shaders/cube.frag.spv").as_slice(),
        ))
        .map_err(|e| GuiError::Backend(format!("Failed to read fragment shader SPIR-V: {e}")))?;

        let vert_shader_info = vk::ShaderModuleCreateInfo::default().code(&vert_code);
        let frag_shader_info = vk::ShaderModuleCreateInfo::default().code(&frag_code);

        let vert_shader_module = unsafe { device.create_shader_module(&vert_shader_info, None) }
            .map_err(|e| GuiError::Backend(format!("create_shader_module (vert) failed: {e}")))?;
        let frag_shader_module = unsafe { device.create_shader_module(&frag_shader_info, None) }
            .map_err(|e| GuiError::Backend(format!("create_shader_module (frag) failed: {e}")))?;

        let entry_point = CString::new("main")
            .map_err(|e| GuiError::Backend(format!("CString(main) failed: {e}")))?;

        let shader_stages = [
            vk::PipelineShaderStageCreateInfo::default()
                .module(vert_shader_module)
                .name(&entry_point)
                .stage(vk::ShaderStageFlags::VERTEX),
            vk::PipelineShaderStageCreateInfo::default()
                .module(frag_shader_module)
                .name(&entry_point)
                .stage(vk::ShaderStageFlags::FRAGMENT),
        ];

        let binding_descriptions = [vk::VertexInputBindingDescription::default()
            .binding(0)
            .stride(size_of::<Vertex>() as u32)
            .input_rate(vk::VertexInputRate::VERTEX)];

        let attribute_descriptions = [
            vk::VertexInputAttributeDescription::default()
                .binding(0)
                .location(0)
                .format(vk::Format::R32G32B32_SFLOAT)
                .offset(0),
            vk::VertexInputAttributeDescription::default()
                .binding(0)
                .location(1)
                .format(vk::Format::R32G32B32_SFLOAT)
                .offset(12),
        ];

        let vertex_input_state = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&binding_descriptions)
            .vertex_attribute_descriptions(&attribute_descriptions);

        let input_assembly_state = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::LINE_LIST)
            .primitive_restart_enable(false);

        let viewport = vk::Viewport::default()
            .x(0.0)
            .y(0.0)
            .width(extent.width as f32)
            .height(extent.height as f32)
            .min_depth(0.0)
            .max_depth(1.0);
        let scissor = vk::Rect2D::default()
            .offset(vk::Offset2D { x: 0, y: 0 })
            .extent(extent);
        let viewports = [viewport];
        let scissors = [scissor];
        let viewport_state = vk::PipelineViewportStateCreateInfo::default()
            .viewports(&viewports)
            .scissors(&scissors);

        let rasterizer_state = vk::PipelineRasterizationStateCreateInfo::default()
            .depth_clamp_enable(false)
            .rasterizer_discard_enable(false)
            .polygon_mode(vk::PolygonMode::FILL)
            .line_width(1.0)
            .cull_mode(vk::CullModeFlags::BACK)
            .front_face(vk::FrontFace::CLOCKWISE)
            .depth_bias_enable(false);

        let multisample_state = vk::PipelineMultisampleStateCreateInfo::default()
            .sample_shading_enable(false)
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);

        let color_blend_attachment = vk::PipelineColorBlendAttachmentState::default()
            .blend_enable(false)
            .color_write_mask(vk::ColorComponentFlags::RGBA);
        let color_blend_attachments = [color_blend_attachment];
        let color_blend_state = vk::PipelineColorBlendStateCreateInfo::default()
            .logic_op_enable(false)
            .attachments(&color_blend_attachments);

        let depth_stencil_state = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(true)
            .depth_write_enable(true)
            .depth_compare_op(vk::CompareOp::LESS)
            .depth_bounds_test_enable(false)
            .stencil_test_enable(false);

        let push_constant_ranges = [vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::VERTEX)
            .offset(0)
            .size((size_of::<f32>() * 4) as u32)];
        let pipeline_layout_info =
            vk::PipelineLayoutCreateInfo::default().push_constant_ranges(&push_constant_ranges);
        let pipeline_layout = unsafe { device.create_pipeline_layout(&pipeline_layout_info, None) }
            .map_err(|e| GuiError::Backend(format!("create_pipeline_layout failed: {e}")))?;

        let pipeline_info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&shader_stages)
            .vertex_input_state(&vertex_input_state)
            .input_assembly_state(&input_assembly_state)
            .viewport_state(&viewport_state)
            .rasterization_state(&rasterizer_state)
            .multisample_state(&multisample_state)
            .depth_stencil_state(&depth_stencil_state)
            .color_blend_state(&color_blend_state)
            .layout(pipeline_layout)
            .render_pass(render_pass)
            .subpass(0);

        let graphics_pipeline = unsafe {
            device.create_graphics_pipelines(vk::PipelineCache::null(), &[pipeline_info], None)
        }
        .map_err(|(_, e)| GuiError::Backend(format!("create_graphics_pipelines failed: {e}")))?[0];

        unsafe {
            device.destroy_shader_module(frag_shader_module, None);
            device.destroy_shader_module(vert_shader_module, None);
        }

        Ok((pipeline_layout, graphics_pipeline))
    }

    fn create_framebuffers(
        device: &ash::Device,
        render_pass: vk::RenderPass,
        image_views: &[vk::ImageView],
        depth_image_view: vk::ImageView,
        extent: vk::Extent2D,
    ) -> GuiResult<Vec<vk::Framebuffer>> {
        let mut framebuffers = Vec::with_capacity(image_views.len());
        for view in image_views {
            let attachments = [*view, depth_image_view];
            let framebuffer_info = vk::FramebufferCreateInfo::default()
                .render_pass(render_pass)
                .attachments(&attachments)
                .width(extent.width)
                .height(extent.height)
                .layers(1);
            let framebuffer = unsafe { device.create_framebuffer(&framebuffer_info, None) }
                .map_err(|e| GuiError::Backend(format!("create_framebuffer failed: {e}")))?;
            framebuffers.push(framebuffer);
        }
        Ok(framebuffers)
    }

    fn create_command_pool(
        device: &ash::Device,
        queue_family_index: u32,
    ) -> GuiResult<vk::CommandPool> {
        let command_pool_info = vk::CommandPoolCreateInfo::default()
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
            .queue_family_index(queue_family_index);
        unsafe { device.create_command_pool(&command_pool_info, None) }
            .map_err(|e| GuiError::Backend(format!("create_command_pool failed: {e}")))
    }

    fn allocate_command_buffers(
        device: &ash::Device,
        command_pool: vk::CommandPool,
        count: u32,
    ) -> GuiResult<Vec<vk::CommandBuffer>> {
        let allocate_info = vk::CommandBufferAllocateInfo::default()
            .command_pool(command_pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(count);
        unsafe { device.allocate_command_buffers(&allocate_info) }
            .map_err(|e| GuiError::Backend(format!("allocate_command_buffers failed: {e}")))
    }

    #[allow(clippy::too_many_arguments)]
    fn record_command_buffer(
        device: &ash::Device,
        command_buffer: vk::CommandBuffer,
        render_pass: vk::RenderPass,
        framebuffer: vk::Framebuffer,
        extent: vk::Extent2D,
        graphics_pipeline: vk::Pipeline,
        pipeline_layout: vk::PipelineLayout,
        vertex_buffer: vk::Buffer,
        vertex_count: u32,
        push_constants: [f32; 4],
    ) -> GuiResult<()> {
        unsafe {
            device
                .reset_command_buffer(command_buffer, vk::CommandBufferResetFlags::empty())
                .map_err(|e| GuiError::Backend(format!("reset_command_buffer failed: {e}")))?;

            let begin_info = vk::CommandBufferBeginInfo::default();
            device
                .begin_command_buffer(command_buffer, &begin_info)
                .map_err(|e| GuiError::Backend(format!("begin_command_buffer failed: {e}")))?;

            let clear_values = [
                vk::ClearValue {
                    color: vk::ClearColorValue {
                        float32: [1.0, 1.0, 1.0, 1.0],
                    },
                },
                vk::ClearValue {
                    depth_stencil: vk::ClearDepthStencilValue {
                        depth: 1.0,
                        stencil: 0,
                    },
                },
            ];

            let render_pass_info = vk::RenderPassBeginInfo::default()
                .render_pass(render_pass)
                .framebuffer(framebuffer)
                .render_area(vk::Rect2D {
                    offset: vk::Offset2D { x: 0, y: 0 },
                    extent,
                })
                .clear_values(&clear_values);

            device.cmd_begin_render_pass(
                command_buffer,
                &render_pass_info,
                vk::SubpassContents::INLINE,
            );
            device.cmd_bind_pipeline(
                command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                graphics_pipeline,
            );
            let push_bytes = std::slice::from_raw_parts(
                push_constants.as_ptr() as *const u8,
                std::mem::size_of_val(&push_constants),
            );
            device.cmd_push_constants(
                command_buffer,
                pipeline_layout,
                vk::ShaderStageFlags::VERTEX,
                0,
                push_bytes,
            );
            device.cmd_bind_vertex_buffers(command_buffer, 0, &[vertex_buffer], &[0]);
            device.cmd_draw(command_buffer, vertex_count, 1, 0, 0);
            device.cmd_end_render_pass(command_buffer);
            device
                .end_command_buffer(command_buffer)
                .map_err(|e| GuiError::Backend(format!("end_command_buffer failed: {e}")))?;
        }

        Ok(())
    }

    fn create_buffer(
        instance: &ash::Instance,
        device: &ash::Device,
        physical_device: vk::PhysicalDevice,
        size: vk::DeviceSize,
        usage: vk::BufferUsageFlags,
    ) -> GuiResult<(vk::Buffer, vk::DeviceMemory)> {
        let buffer_info = vk::BufferCreateInfo::default()
            .size(size)
            .usage(usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        let buffer = unsafe { device.create_buffer(&buffer_info, None) }
            .map_err(|e| GuiError::Backend(format!("create_buffer failed: {e}")))?;

        let memory_requirements = unsafe { device.get_buffer_memory_requirements(buffer) };
        let memory_type_index = find_memory_type(
            instance,
            physical_device,
            memory_requirements.memory_type_bits,
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        )?;

        let allocate_info = vk::MemoryAllocateInfo::default()
            .allocation_size(memory_requirements.size)
            .memory_type_index(memory_type_index);
        let memory = unsafe { device.allocate_memory(&allocate_info, None) }
            .map_err(|e| GuiError::Backend(format!("allocate_memory failed: {e}")))?;

        unsafe {
            device
                .bind_buffer_memory(buffer, memory, 0)
                .map_err(|e| GuiError::Backend(format!("bind_buffer_memory failed: {e}")))?;
        }

        Ok((buffer, memory))
    }

    fn find_memory_type(
        instance: &ash::Instance,
        physical_device: vk::PhysicalDevice,
        type_filter: u32,
        properties: vk::MemoryPropertyFlags,
    ) -> GuiResult<u32> {
        let memory_properties =
            unsafe { instance.get_physical_device_memory_properties(physical_device) };
        for index in 0..memory_properties.memory_type_count {
            let has_type = (type_filter & (1 << index)) != 0;
            let has_properties = memory_properties.memory_types[index as usize]
                .property_flags
                .contains(properties);
            if has_type && has_properties {
                return Ok(index);
            }
        }

        Err(GuiError::Backend(
            "No compatible Vulkan memory type found".to_owned(),
        ))
    }

    fn upload_vertices(
        device: &ash::Device,
        memory: vk::DeviceMemory,
        vertices: &[Vertex],
    ) -> GuiResult<()> {
        let byte_len = std::mem::size_of_val(vertices) as vk::DeviceSize;
        unsafe {
            let mapped_ptr = device
                .map_memory(memory, 0, byte_len, vk::MemoryMapFlags::empty())
                .map_err(|e| {
                    GuiError::Backend(format!("map_memory for vertex buffer failed: {e}"))
                })?;
            std::ptr::copy_nonoverlapping(
                vertices.as_ptr() as *const u8,
                mapped_ptr as *mut u8,
                byte_len as usize,
            );
            device.unmap_memory(memory);
        }
        Ok(())
    }

    fn build_push_constants(time: f32, extent: vk::Extent2D) -> [f32; 4] {
        let aspect = (extent.width.max(1) as f32) / (extent.height.max(1) as f32);
        [time, aspect, 0.0, 0.0]
    }

    fn create_depth_resources(
        instance: &ash::Instance,
        device: &ash::Device,
        physical_device: vk::PhysicalDevice,
        extent: vk::Extent2D,
    ) -> GuiResult<(vk::Image, vk::DeviceMemory, vk::ImageView, vk::Format)> {
        let depth_format = vk::Format::D32_SFLOAT;
        let image_info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(depth_format)
            .extent(vk::Extent3D {
                width: extent.width,
                height: extent.height,
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);

        let depth_image = unsafe { device.create_image(&image_info, None) }
            .map_err(|e| GuiError::Backend(format!("create depth image failed: {e}")))?;

        let requirements = unsafe { device.get_image_memory_requirements(depth_image) };
        let memory_type_index = find_memory_type(
            instance,
            physical_device,
            requirements.memory_type_bits,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
        )?;

        let alloc_info = vk::MemoryAllocateInfo::default()
            .allocation_size(requirements.size)
            .memory_type_index(memory_type_index);
        let depth_image_memory = unsafe { device.allocate_memory(&alloc_info, None) }
            .map_err(|e| GuiError::Backend(format!("allocate depth image memory failed: {e}")))?;

        unsafe {
            device
                .bind_image_memory(depth_image, depth_image_memory, 0)
                .map_err(|e| GuiError::Backend(format!("bind depth image memory failed: {e}")))?;
        }

        let view_info = vk::ImageViewCreateInfo::default()
            .image(depth_image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(depth_format)
            .subresource_range(
                vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::DEPTH)
                    .base_mip_level(0)
                    .level_count(1)
                    .base_array_layer(0)
                    .layer_count(1),
            );
        let depth_image_view = unsafe { device.create_image_view(&view_info, None) }
            .map_err(|e| GuiError::Backend(format!("create depth image view failed: {e}")))?;

        Ok((
            depth_image,
            depth_image_memory,
            depth_image_view,
            depth_format,
        ))
    }
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
mod metal_cube {
    use native_gui::{GuiError, GuiResult, MetalCanvasHandle};
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject};
    use std::ffi::c_void;
    use std::time::Instant;

    type Id = *mut AnyObject;

    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    struct CubeVertex {
        pos: [f32; 3],
        color: [f32; 3],
    }

    // 6 faces * 4 vertices = 24 vertices with per-face flat colors matching paint_demo_cube (GTK/Win32)
    const BASE_CUBE_VERTICES: [CubeVertex; 24] = [
        // Front face (+Z): Red (235, 72, 87)
        CubeVertex {
            pos: [-1.0, -1.0, 1.0],
            color: [0.92, 0.28, 0.34],
        },
        CubeVertex {
            pos: [1.0, -1.0, 1.0],
            color: [0.92, 0.28, 0.34],
        },
        CubeVertex {
            pos: [1.0, 1.0, 1.0],
            color: [0.92, 0.28, 0.34],
        },
        CubeVertex {
            pos: [-1.0, 1.0, 1.0],
            color: [0.92, 0.28, 0.34],
        },

        // Back face (-Z): Light Blue (64, 184, 245)
        CubeVertex {
            pos: [1.0, -1.0, -1.0],
            color: [0.25, 0.72, 0.96],
        },
        CubeVertex {
            pos: [-1.0, -1.0, -1.0],
            color: [0.25, 0.72, 0.96],
        },
        CubeVertex {
            pos: [-1.0, 1.0, -1.0],
            color: [0.25, 0.72, 0.96],
        },
        CubeVertex {
            pos: [1.0, 1.0, -1.0],
            color: [0.25, 0.72, 0.96],
        },

        // Left face (-X): Green (77, 217, 133)
        CubeVertex {
            pos: [-1.0, -1.0, -1.0],
            color: [0.30, 0.85, 0.52],
        },
        CubeVertex {
            pos: [-1.0, -1.0, 1.0],
            color: [0.30, 0.85, 0.52],
        },
        CubeVertex {
            pos: [-1.0, 1.0, 1.0],
            color: [0.30, 0.85, 0.52],
        },
        CubeVertex {
            pos: [-1.0, 1.0, -1.0],
            color: [0.30, 0.85, 0.52],
        },

        // Right face (+X): Yellow (250, 181, 64)
        CubeVertex {
            pos: [1.0, -1.0, 1.0],
            color: [0.98, 0.71, 0.25],
        },
        CubeVertex {
            pos: [1.0, -1.0, -1.0],
            color: [0.98, 0.71, 0.25],
        },
        CubeVertex {
            pos: [1.0, 1.0, -1.0],
            color: [0.98, 0.71, 0.25],
        },
        CubeVertex {
            pos: [1.0, 1.0, 1.0],
            color: [0.98, 0.71, 0.25],
        },

        // Top face (+Y): Purple (184, 112, 245)
        CubeVertex {
            pos: [-1.0, 1.0, 1.0],
            color: [0.72, 0.44, 0.96],
        },
        CubeVertex {
            pos: [1.0, 1.0, 1.0],
            color: [0.72, 0.44, 0.96],
        },
        CubeVertex {
            pos: [1.0, 1.0, -1.0],
            color: [0.72, 0.44, 0.96],
        },
        CubeVertex {
            pos: [-1.0, 1.0, -1.0],
            color: [0.72, 0.44, 0.96],
        },

        // Bottom face (-Y): Orange (250, 138, 77)
        CubeVertex {
            pos: [-1.0, -1.0, -1.0],
            color: [0.98, 0.54, 0.30],
        },
        CubeVertex {
            pos: [1.0, -1.0, -1.0],
            color: [0.98, 0.54, 0.30],
        },
        CubeVertex {
            pos: [1.0, -1.0, 1.0],
            color: [0.98, 0.54, 0.30],
        },
        CubeVertex {
            pos: [-1.0, -1.0, 1.0],
            color: [0.98, 0.54, 0.30],
        },
    ];

    const BASE_CUBE_INDICES: [u16; 36] = [
        0, 1, 2, 2, 3, 0,       // Front
        4, 5, 6, 6, 7, 4,       // Back
        8, 9, 10, 10, 11, 8,    // Left
        12, 13, 14, 14, 15, 12, // Right
        16, 17, 18, 18, 19, 16, // Top
        20, 21, 22, 22, 23, 20, // Bottom
    ];

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Uniforms {
        time: f32,
        aspect: f32,
        yaw: f32,
        pitch: f32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MTLClearColor {
        red: f64,
        green: f64,
        blue: f64,
        alpha: f64,
    }

    // SAFETY: MTLClearColor is a C struct of 4 f64 fields matching the Apple Metal MTLClearColor encoding ({?=dddd}).
    unsafe impl objc2::encode::Encode for MTLClearColor {
        const ENCODING: objc2::encode::Encoding = objc2::encode::Encoding::Struct(
            "?",
            &[
                objc2::encode::Encoding::Double,
                objc2::encode::Encoding::Double,
                objc2::encode::Encoding::Double,
                objc2::encode::Encoding::Double,
            ],
        );
    }

    const SHADER_SOURCE: &str = r#"
#include <metal_stdlib>
using namespace metal;

struct VertexIn {
    packed_float3 position;
    packed_float3 color;
};

struct VertexOut {
    float4 position [[position]];
    float4 color;
};

struct Uniforms {
    float time;
    float aspect;
    float yaw;
    float pitch;
};

vertex VertexOut vertex_main(const device VertexIn* vertices [[buffer(0)]],
                             constant Uniforms& uniforms [[buffer(1)]],
                             uint vid [[vertex_id]]) {
    float aspect = max(uniforms.aspect, 0.0001);
    // B-1480: same pose and projection as the Win32/GTK CPU cube
    // (paint_colored_cube / paint_demo_cube); mirrored by
    // reference_cube::metal_clip_point in the Rust tests.
    float sy = sin(uniforms.yaw);
    float cy = cos(uniforms.yaw);
    float sx = sin(uniforms.pitch);
    float cx = cos(uniforms.pitch);

    float3 v = float3(vertices[vid].position);
    float3 in_col = float3(vertices[vid].color);
    float x1 = v.x * cy + v.z * sy;
    float z1 = -v.x * sy + v.z * cy;
    float y2 = v.y * cx - z1 * sx;
    float z2 = v.y * sx + z1 * cx;

    float k = 0.56 / (z2 + 4.0);
    float2 s = aspect >= 1.0 ? float2(k / aspect, k) : float2(k, k * aspect);

    VertexOut out;
    out.position = float4(x1 * s.x, -0.04 + y2 * s.y, 0.5 - z2 * 0.1, 1.0);
    out.color = float4(in_col, 1.0);
    return out;
}

fragment float4 fragment_main(VertexOut in [[stage_in]]) {
    return in.color;
}
"#;

    pub struct MetalCubeRenderer {
        layer: Id,
        device: Id,
        command_queue: Id,
        pipeline_state: Id,
        depth_state: Id,
        depth_texture: Id,
        depth_width: usize,
        depth_height: usize,
        vertex_buffer: Id,
        index_buffer: Id,
        spinning: bool,
        spin_speed: f32,
        spin_phase_seconds: f32,
        last_frame: Instant,
    }

    pub fn create_cube_renderer(handle: MetalCanvasHandle) -> GuiResult<MetalCubeRenderer> {
        if handle.ca_metal_layer == 0 || handle.mtl_device == 0 {
            return Err(GuiError::Backend("invalid Metal handles".to_owned()));
        }
        let layer = handle.ca_metal_layer as Id;
        let device = handle.mtl_device as Id;

        // SAFETY: Metal APIs are invoked on valid MTLDevice and CAMetalLayer handles on the main thread.
        unsafe {
            let ns_source = objc2_foundation::NSString::from_str(SHADER_SOURCE);
            let mut err: Id = std::ptr::null_mut();
            let library: Id = msg_send![
                device,
                newLibraryWithSource: &*ns_source,
                options: std::ptr::null_mut::<AnyObject>(),
                error: &mut err
            ];
            if library.is_null() {
                return Err(GuiError::Backend(
                    "failed to compile Metal shader".to_owned(),
                ));
            }

            let vert_name = objc2_foundation::NSString::from_str("vertex_main");
            let frag_name = objc2_foundation::NSString::from_str("fragment_main");
            let vert_fn: Id = msg_send![library, newFunctionWithName: &*vert_name];
            let frag_fn: Id = msg_send![library, newFunctionWithName: &*frag_name];

            let pipe_desc_class =
                AnyClass::get(c"MTLRenderPipelineDescriptor").ok_or_else(|| {
                    GuiError::Backend("missing MTLRenderPipelineDescriptor class".to_owned())
                })?;
            let pipe_desc: Id = msg_send![pipe_desc_class, new];
            let _: () = msg_send![pipe_desc, setVertexFunction: vert_fn];
            let _: () = msg_send![pipe_desc, setFragmentFunction: frag_fn];
            let color_attachments: Id = msg_send![pipe_desc, colorAttachments];
            let color_att: Id = msg_send![color_attachments, objectAtIndexedSubscript: 0usize];
            let _: () = msg_send![color_att, setPixelFormat: 80u64]; // MTLPixelFormatBGRA8Unorm
            let _: () = msg_send![pipe_desc, setDepthAttachmentPixelFormat: 252u64]; // MTLPixelFormatDepth32Float

            let mut pipe_err: Id = std::ptr::null_mut();
            let pipeline_state: Id = msg_send![
                device,
                newRenderPipelineStateWithDescriptor: pipe_desc,
                error: &mut pipe_err
            ];
            if pipeline_state.is_null() {
                return Err(GuiError::Backend(
                    "failed to create Metal pipeline state".to_owned(),
                ));
            }

            let ds_desc_class = AnyClass::get(c"MTLDepthStencilDescriptor").ok_or_else(|| {
                GuiError::Backend("missing MTLDepthStencilDescriptor class".to_owned())
            })?;
            let ds_desc: Id = msg_send![ds_desc_class, new];
            let _: () = msg_send![ds_desc, setDepthCompareFunction: 1u64]; // MTLCompareFunctionLess
            let _: () = msg_send![ds_desc, setDepthWriteEnabled: true];
            let depth_state: Id = msg_send![device, newDepthStencilStateWithDescriptor: ds_desc];
            if depth_state.is_null() {
                return Err(GuiError::Backend(
                    "failed to create Metal depth stencil state".to_owned(),
                ));
            }

            let command_queue: Id = msg_send![device, newCommandQueue];
            if command_queue.is_null() {
                return Err(GuiError::Backend(
                    "failed to create Metal command queue".to_owned(),
                ));
            }

            let vertex_buffer: Id = msg_send![
                device,
                newBufferWithBytes: BASE_CUBE_VERTICES.as_ptr() as *const c_void,
                length: std::mem::size_of_val(&BASE_CUBE_VERTICES),
                options: 0u64
            ];
            let index_buffer: Id = msg_send![
                device,
                newBufferWithBytes: BASE_CUBE_INDICES.as_ptr() as *const c_void,
                length: std::mem::size_of_val(&BASE_CUBE_INDICES),
                options: 0u64
            ];

            Ok(MetalCubeRenderer {
                layer,
                device,
                command_queue,
                pipeline_state,
                depth_state,
                depth_texture: std::ptr::null_mut(),
                depth_width: 0,
                depth_height: 0,
                vertex_buffer,
                index_buffer,
                spinning: true,
                spin_speed: 1.0,
                spin_phase_seconds: 0.0,
                last_frame: Instant::now(),
            })
        }
    }

    impl MetalCubeRenderer {
        pub fn set_spinning(&mut self, spinning: bool) {
            self.spinning = spinning;
            self.last_frame = Instant::now();
        }

        pub fn set_spin_speed(&mut self, speed: f32) {
            self.spin_speed = speed.max(0.0);
        }

        pub fn set_spin_phase(&mut self, spin_phase_seconds: f32) {
            self.spin_phase_seconds = spin_phase_seconds;
        }

        #[allow(dead_code)]
        pub fn wait_idle(&self) -> GuiResult<()> {
            Ok(())
        }

        pub fn draw_frame(&mut self) -> GuiResult<()> {
            let now = Instant::now();
            let dt = (now - self.last_frame).as_secs_f32();
            self.last_frame = now;
            if super::screenshot_mode_enabled() {
                self.spin_phase_seconds = super::SCREENSHOT_CUBE_PHASE;
            } else if self.spinning {
                self.spin_phase_seconds += dt * self.spin_speed;
            }

            // SAFETY: Metal commands are submitted to the valid CAMetalLayer and command queue on the main thread.
            unsafe {
                let drawable: Id = msg_send![self.layer, nextDrawable];
                if drawable.is_null() {
                    return Ok(());
                }
                let texture: Id = msg_send![drawable, texture];
                if texture.is_null() {
                    return Ok(());
                }

                let width: usize = msg_send![texture, width];
                let height: usize = msg_send![texture, height];

                if self.depth_texture.is_null()
                    || self.depth_width != width
                    || self.depth_height != height
                {
                    if !self.depth_texture.is_null() {
                        let _: () = msg_send![self.depth_texture, release];
                    }
                    let tex_desc_class =
                        AnyClass::get(c"MTLTextureDescriptor").ok_or_else(|| {
                            GuiError::Backend("missing MTLTextureDescriptor class".to_owned())
                        })?;
                    let depth_desc: Id = msg_send![
                        tex_desc_class,
                        texture2DDescriptorWithPixelFormat: 252u64,
                        width: width,
                        height: height,
                        mipmapped: false
                    ];
                    let _: () = msg_send![depth_desc, setUsage: 4u64];
                    let _: () = msg_send![depth_desc, setStorageMode: 2u64];
                    self.depth_texture =
                        msg_send![self.device, newTextureWithDescriptor: depth_desc];
                    self.depth_width = width;
                    self.depth_height = height;
                }

                let pass_desc_class =
                    AnyClass::get(c"MTLRenderPassDescriptor").ok_or_else(|| {
                        GuiError::Backend("missing MTLRenderPassDescriptor class".to_owned())
                    })?;
                let pass_desc: Id = msg_send![pass_desc_class, renderPassDescriptor];
                let color_attachments: Id = msg_send![pass_desc, colorAttachments];
                let color_att: Id = msg_send![color_attachments, objectAtIndexedSubscript: 0usize];
                let _: () = msg_send![color_att, setTexture: texture];
                let _: () = msg_send![color_att, setLoadAction: 2u64]; // MTLLoadActionClear
                let _: () = msg_send![color_att, setStoreAction: 1u64]; // MTLStoreActionStore
                // B-1348: white clear color matching GTK/Win32/Web canvas presentation
                let clear_color = MTLClearColor {
                    red: 1.0,
                    green: 1.0,
                    blue: 1.0,
                    alpha: 1.0,
                };
                let _: () = msg_send![color_att, setClearColor: clear_color];

                let depth_att: Id = msg_send![pass_desc, depthAttachment];
                let _: () = msg_send![depth_att, setTexture: self.depth_texture];
                let _: () = msg_send![depth_att, setLoadAction: 2u64]; // MTLLoadActionClear
                let _: () = msg_send![depth_att, setStoreAction: 0u64]; // MTLStoreActionDontCare
                let _: () = msg_send![depth_att, setClearDepth: 1.0f64];

                let aspect = (width as f32) / (height as f32).max(1.0);
                let (yaw, pitch) =
                    super::reference_cube::pose_for_phase(self.spin_phase_seconds);
                let uniforms = Uniforms {
                    time: self.spin_phase_seconds,
                    aspect,
                    yaw,
                    pitch,
                };

                let cmd_buf: Id = msg_send![self.command_queue, commandBuffer];
                let encoder: Id = msg_send![cmd_buf, renderCommandEncoderWithDescriptor: pass_desc];
                let _: () = msg_send![encoder, setRenderPipelineState: self.pipeline_state];
                let _: () = msg_send![encoder, setDepthStencilState: self.depth_state];
                let _: () = msg_send![encoder, setCullMode: 0u64]; // MTLCullModeNone
                let _: () = msg_send![encoder, setFrontFacingWinding: 0u64]; // MTLWindingClockwise
                let _: () = msg_send![
                    encoder,
                    setVertexBuffer: self.vertex_buffer,
                    offset: 0usize,
                    atIndex: 0usize
                ];
                let _: () = msg_send![
                    encoder,
                    setVertexBytes: &uniforms as *const Uniforms as *const c_void,
                    length: std::mem::size_of::<Uniforms>(),
                    atIndex: 1usize
                ];
                let _: () = msg_send![
                    encoder,
                    drawIndexedPrimitives: 3u64,
                    indexCount: 36usize,
                    indexType: 0u64,
                    indexBuffer: self.index_buffer,
                    indexBufferOffset: 0usize
                ];
                let _: () = msg_send![encoder, endEncoding];
                let _: () = msg_send![cmd_buf, presentDrawable: drawable];
                let _: () = msg_send![cmd_buf, commit];
            }
            Ok(())
        }
    }

    impl Drop for MetalCubeRenderer {
        fn drop(&mut self) {
            // SAFETY: Clean up retained Metal resources.
            unsafe {
                if !self.depth_texture.is_null() {
                    let _: () = msg_send![self.depth_texture, release];
                }
            }
        }
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsGpuPaintWidget").expect("create backend");
    let mut ui = Ui::new(backend);
    platform_backend::configure_gpu_degradation(&mut ui);

    let window = ui
        .create(WidgetKind::Window, Some("GPU Paint"))
        .expect("window should be created");
    ui.set_size(window, 960, 640)
        .expect("window size should be set");

    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("container direction should be set");
    ui.set_container_gap(container, 8)
        .expect("container gap should be set");

    let title = ui
        .create(
            WidgetKind::Label,
            Some("Interactive 3D Hardware Accelerated GPU Viewport"),
        )
        .expect("label should be created");

    let controls = ui
        .create(WidgetKind::Container, None)
        .expect("controls container should be created");
    ui.set_container_direction(controls, ContainerDirection::Horizontal)
        .expect("controls direction should be set");
    ui.set_container_gap(controls, 16)
        .expect("controls gap should be set");

    let spin_checkbox = ui
        .create(WidgetKind::Checkbox, Some("Spin cube"))
        .expect("checkbox should be created");
    ui.set_checked(spin_checkbox, true)
        .expect("checkbox state should be set");

    let speed_label = ui
        .create(WidgetKind::Label, Some("Speed:"))
        .expect("speed label should be created");

    let spin_speed = ui
        .create(WidgetKind::SpinBox, None)
        .expect("spin speed spinbox should be created");
    ui.set_range(spin_speed, 1, 10).expect("spin range");
    ui.set_step(spin_speed, 1).expect("spin step");
    ui.set_value(spin_speed, 1).expect("spin value");
    ui.set_size(spin_speed, 70, 24).expect("spin size");

    #[cfg(target_os = "macos")]
    let canvas = ui
        .create(WidgetKind::MetalCanvas, None)
        .expect("metal canvas should be created");

    #[cfg(not(target_os = "macos"))]
    let canvas = ui
        .create(WidgetKind::VulkanCanvas, None)
        .expect("vulkan canvas should be created");

    ui.set_min_size(canvas, 900, 500)
        .expect("canvas minimum size should be set");
    ui.set_flex_grow(canvas, 1.0).expect("canvas should grow");
    // B-1348: canvas background matches the standard white viewport comparison fixture across platforms
    ui.set_background_color(canvas, Color::rgb(255, 255, 255))
        .expect("canvas background should be set");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, title).expect("attach label");
    ui.attach(container, controls).expect("attach controls");
    ui.attach(controls, spin_checkbox).expect("attach checkbox");
    ui.attach(controls, speed_label)
        .expect("attach speed label");
    ui.attach(controls, spin_speed)
        .expect("attach spin speed spinbox");
    ui.attach(container, canvas).expect("attach canvas");

    ui.set_layout_root(window).expect("layout root");
    ui.show(window).expect("show window");
    ui.compute_layout(window, 960.0, 640.0)
        .expect("compute layout");

    #[cfg(target_os = "macos")]
    {
        let handle = ui
            .metal_canvas_handle(canvas)
            .expect("canvas handle should be available after show");
        println!("Metal canvas host handle: {:?}", handle);

        let mut renderer = match metal_cube::create_cube_renderer(handle) {
            Ok(value) => value,
            Err(err) => {
                eprintln!("Metal renderer init failed ({err}); falling back to demo cube.");
                if let Err(fallback_err) = ui.draw_demo_cube(canvas) {
                    eprintln!("Fallback demo cube draw failed: {fallback_err}");
                }
                platform_backend::run_event_loop(ui).expect("event loop should run");
                return;
            }
        };

        if screenshot_mode_enabled() {
            let _ = ui.set_checked(spin_checkbox, true);
            let _ = ui.set_value(spin_speed, 1);
            renderer.set_spinning(true);
            renderer.set_spin_speed(1.0);
            renderer.set_spin_phase(SCREENSHOT_CUBE_PHASE);
        }

        let autoclose = platform_backend::Autoclose::from_env();
        let mut closed = false;
        while !closed {
            let mut resize_to = None;
            ui.dispatch_events(|event| match event {
                native_gui::UiEvent::WindowClosed { widget_id } => {
                    if widget_id == window {
                        closed = true;
                    }
                }
                native_gui::UiEvent::WindowResized {
                    widget_id,
                    width,
                    height,
                } if widget_id == window => {
                    resize_to = Some((width as f32, height as f32));
                }
                native_gui::UiEvent::Toggled { widget_id, checked }
                    if widget_id == spin_checkbox =>
                {
                    renderer.set_spinning(checked);
                }
                native_gui::UiEvent::ValueChanged { widget_id, value }
                    if widget_id == spin_speed =>
                {
                    renderer.set_spin_speed(value as f32);
                }
                _ => {}
            })
            .expect("dispatch events should succeed");

            if let Some((w, h)) = resize_to {
                let _ = ui.compute_layout(window, w, h);
            }

            if !closed {
                if let Err(err) = renderer.draw_frame() {
                    eprintln!("Metal frame render failed ({err})");
                    break;
                }
                // In headless capture or automated runners with timeout, tick gracefully
                std::thread::sleep(std::time::Duration::from_millis(16));
                if autoclose.expired() {
                    break;
                }
            }
        }
    }

    #[cfg(all(
        any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
        ),
        feature = "vulkan-demo",
    ))]
    {
        let handle = ui
            .vulkan_canvas_handle(canvas)
            .expect("canvas handle should be available after show");
        println!("Vulkan canvas host handle: {:?}", handle);

        let hwnd = match handle {
            native_gui::VulkanCanvasHandle::Win32 { hwnd, .. } => hwnd as isize,
            _ => 0,
        };
        let mut renderer = match vulkan_cube::create_cube_renderer(handle) {
            Ok(value) => {
                value.print_summary();
                value
            }
            Err(err) => {
                eprintln!(
                    "Vulkan renderer init failed ({err}); falling back to built-in demo cube."
                );
                if let Err(fallback_err) = ui.draw_demo_cube(canvas) {
                    eprintln!("Fallback demo cube draw failed: {fallback_err}");
                }
                platform_backend::run_event_loop(ui).expect("event loop should run");
                return;
            }
        };

        if screenshot_mode_enabled() {
            let _ = ui.set_checked(spin_checkbox, true);
            let _ = ui.set_value(spin_speed, 1);
            renderer.set_spinning(true);
            renderer.set_spin_speed(1.0);
            renderer.set_spin_phase(SCREENSHOT_CUBE_PHASE);
        }

        let autoclose = platform_backend::Autoclose::from_env();
        let mut closed = false;
        let mut renderer_failed = false;
        while !closed {
            let mut resize_to = None;
            ui.dispatch_events(|event| match event {
                native_gui::UiEvent::WindowClosed { widget_id } => {
                    if widget_id == window {
                        closed = true;
                    }
                }
                native_gui::UiEvent::WindowResized {
                    widget_id,
                    width,
                    height,
                } if widget_id == window => {
                    resize_to = Some((width as f32, height as f32));
                }
                native_gui::UiEvent::Toggled { widget_id, checked }
                    if widget_id == spin_checkbox =>
                {
                    renderer.set_spinning(checked);
                }
                native_gui::UiEvent::ValueChanged { widget_id, value }
                    if widget_id == spin_speed =>
                {
                    renderer.set_spin_speed(value as f32);
                }
                _ => {}
            })
            .expect("dispatch events should succeed");

            if let Some((w, h)) = resize_to {
                let _ = ui.compute_layout(window, w, h);
            }

            if !closed {
                if let Err(err) = renderer.draw_frame(hwnd) {
                    eprintln!(
                        "Vulkan frame render failed ({err}); falling back to built-in demo cube."
                    );
                    renderer_failed = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(16));
                if autoclose.expired() {
                    break;
                }
            }
        }

        if renderer_failed {
            let _ = renderer.wait_idle();
            if let Err(fallback_err) = ui.draw_demo_cube(canvas) {
                eprintln!("Fallback demo cube draw failed: {fallback_err}");
            }
            platform_backend::run_event_loop(ui).expect("event loop should run");
            return;
        }

        renderer
            .wait_idle()
            .expect("vulkan device should become idle");
    }

    #[cfg(all(
        not(target_os = "macos"),
        not(all(
            any(
                all(target_os = "linux", feature = "gtk-backend"),
                all(target_os = "windows", feature = "windows-backend"),
            ),
            feature = "vulkan-demo",
        )),
    ))]
    {
        if let Err(error) = ui.draw_demo_cube(canvas) {
            // Web has no 2D substitute; TUI draws its built-in demo cube.
            // Either way the labeled VulkanCanvas placeholder is already
            // created, so a typed refusal is not fatal.
            eprintln!(
            "No drawable GPU surface on this lane ({error}); showing the labeled VulkanCanvas placeholder."
        );
        }
        platform_backend::run_event_loop(ui).expect("event loop should run");
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
