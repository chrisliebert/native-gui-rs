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
#[cfg(all(
    any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
    ),
    feature = "vulkan-demo",
))]
use std::time::Duration;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{ContainerDirection, Ui, WidgetKind};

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

    const BASE_CUBE_INDICES: [u32; 36] = [
        0, 3, 2, 2, 1, 0, 4, 5, 6, 6, 7, 4, 0, 4, 7, 7, 3, 0, 1, 2, 6, 6, 5, 1, 3, 7, 6, 6, 2, 3,
        0, 1, 5, 5, 4, 0,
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
        index_buffer: vk::Buffer,
        index_buffer_memory: vk::DeviceMemory,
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
            let SwapchainResources {
                swapchain,
                image_views: swapchain_image_views,
                format: swapchain_format,
                extent: swapchain_extent,
            } = create_swapchain_resources(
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
                (size_of::<Vertex>() * BASE_CUBE_VERTICES.len()) as vk::DeviceSize,
                vk::BufferUsageFlags::VERTEX_BUFFER,
            )?;

            let (index_buffer, index_buffer_memory) = create_buffer(
                &instance,
                &device,
                physical_device,
                (size_of::<u32>() * BASE_CUBE_INDICES.len()) as vk::DeviceSize,
                vk::BufferUsageFlags::INDEX_BUFFER,
            )?;

            let static_vertices: Vec<Vertex> = BASE_CUBE_VERTICES
                .iter()
                .map(|value| Vertex {
                    pos: value.pos,
                    color: value.color,
                })
                .collect();
            upload_vertices(&device, vertex_buffer_memory, &static_vertices)?;
            upload_indices(&device, index_buffer_memory, &BASE_CUBE_INDICES)?;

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
                index_buffer,
                index_buffer_memory,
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

        pub fn draw_frame(&mut self) -> GuiResult<()> {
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
            if self.spinning {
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

            self.record_command_buffer(image_index as usize, push_constants)?;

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

            let SwapchainResources {
                swapchain,
                image_views: swapchain_image_views,
                format: swapchain_format,
                extent: swapchain_extent,
            } = create_swapchain_resources(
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

        fn record_command_buffer(
            &self,
            image_index: usize,
            push_constants: [f32; 4],
        ) -> GuiResult<()> {
            let command_buffer = self.command_buffers[image_index];
            let framebuffer = self.framebuffers[image_index];
            let index_count = BASE_CUBE_INDICES.len() as u32;
            unsafe {
                self.device
                    .reset_command_buffer(command_buffer, vk::CommandBufferResetFlags::empty())
                    .map_err(|e| GuiError::Backend(format!("reset_command_buffer failed: {e}")))?;

                let begin_info = vk::CommandBufferBeginInfo::default();
                self.device
                    .begin_command_buffer(command_buffer, &begin_info)
                    .map_err(|e| GuiError::Backend(format!("begin_command_buffer failed: {e}")))?;

                let clear_values = [
                    vk::ClearValue {
                        color: vk::ClearColorValue {
                            float32: [0.08, 0.10, 0.14, 1.0],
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
                    .render_pass(self.render_pass)
                    .framebuffer(framebuffer)
                    .render_area(vk::Rect2D {
                        offset: vk::Offset2D { x: 0, y: 0 },
                        extent: self.swapchain_extent,
                    })
                    .clear_values(&clear_values);

                self.device.cmd_begin_render_pass(
                    command_buffer,
                    &render_pass_info,
                    vk::SubpassContents::INLINE,
                );
                self.device.cmd_bind_pipeline(
                    command_buffer,
                    vk::PipelineBindPoint::GRAPHICS,
                    self.graphics_pipeline,
                );
                let push_bytes = std::slice::from_raw_parts(
                    push_constants.as_ptr() as *const u8,
                    std::mem::size_of_val(&push_constants),
                );
                self.device.cmd_push_constants(
                    command_buffer,
                    self.pipeline_layout,
                    vk::ShaderStageFlags::VERTEX,
                    0,
                    push_bytes,
                );
                self.device
                    .cmd_bind_vertex_buffers(command_buffer, 0, &[self.vertex_buffer], &[0]);
                self.device.cmd_bind_index_buffer(
                    command_buffer,
                    self.index_buffer,
                    0,
                    vk::IndexType::UINT32,
                );
                self.device
                    .cmd_draw_indexed(command_buffer, index_count, 1, 0, 0, 0);
                self.device.cmd_end_render_pass(command_buffer);
                self.device
                    .end_command_buffer(command_buffer)
                    .map_err(|e| GuiError::Backend(format!("end_command_buffer failed: {e}")))?;
            }

            Ok(())
        }
    }

    impl Drop for VulkanCubeRenderer {
        fn drop(&mut self) {
            unsafe {
                let _ = self.device.device_wait_idle();

                self.device.destroy_buffer(self.index_buffer, None);
                self.device.free_memory(self.index_buffer_memory, None);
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

    struct SwapchainResources {
        swapchain: vk::SwapchainKHR,
        image_views: Vec<vk::ImageView>,
        format: vk::Format,
        extent: vk::Extent2D,
    }

    fn create_swapchain_resources(
        device: &ash::Device,
        physical_device: vk::PhysicalDevice,
        surface_loader: &ash::khr::surface::Instance,
        swapchain_loader: &ash::khr::swapchain::Device,
        surface: vk::SurfaceKHR,
        queue_family_index: u32,
    ) -> GuiResult<SwapchainResources> {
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

        Ok(SwapchainResources {
            swapchain,
            image_views,
            format: surface_format.format,
            extent,
        })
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
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST)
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
            .front_face(vk::FrontFace::CLOCKWISE) // Vulkan y-down + unflipped Y in cube.vert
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

    fn upload_indices(
        device: &ash::Device,
        memory: vk::DeviceMemory,
        indices: &[u32],
    ) -> GuiResult<()> {
        let byte_len = std::mem::size_of_val(indices) as vk::DeviceSize;
        unsafe {
            let mapped_ptr = device
                .map_memory(memory, 0, byte_len, vk::MemoryMapFlags::empty())
                .map_err(|e| {
                    GuiError::Backend(format!("map_memory for index buffer failed: {e}"))
                })?;
            std::ptr::copy_nonoverlapping(
                indices.as_ptr() as *const u8,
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

#[cfg(any(
    test,
    all(
        any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
        ),
        feature = "vulkan-demo",
    ),
))]
trait IntoVulkanCanvasHandle {
    fn into_vulkan_canvas_handle(self) -> native_gui::VulkanCanvasHandle;
}

#[cfg(any(
    test,
    all(target_os = "linux", feature = "gtk-backend", feature = "vulkan-demo",),
))]
impl IntoVulkanCanvasHandle for native_gui::VulkanCanvasHandle {
    fn into_vulkan_canvas_handle(self) -> native_gui::VulkanCanvasHandle {
        self
    }
}

#[cfg(any(
    test,
    all(
        target_os = "windows",
        feature = "windows-backend",
        feature = "vulkan-demo",
    ),
))]
impl IntoVulkanCanvasHandle for (usize, usize) {
    fn into_vulkan_canvas_handle(self) -> native_gui::VulkanCanvasHandle {
        native_gui::VulkanCanvasHandle::Win32 {
            hwnd: self.0,
            hinstance: self.1,
        }
    }
}

#[cfg(any(
    test,
    all(
        any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
        ),
        feature = "vulkan-demo",
    ),
))]
fn parse_spin_speed(selection: &str) -> Option<f32> {
    let normalized = selection.trim().trim_end_matches('x').trim();
    normalized
        .parse::<f32>()
        .ok()
        .filter(|speed| speed.is_finite() && *speed >= 0.0)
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
        platform_backend::make_backend("NativeGuiRsVulkanCanvasWidget").expect("create backend");
    let mut ui = Ui::new(backend);
    platform_backend::configure_gpu_degradation(&mut ui);

    let window = ui
        .create(WidgetKind::Window, Some("VulkanCanvas widget example"))
        .expect("window should be created");
    ui.set_size(window, 960, 640)
        .expect("window size should be set");

    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("container direction should be set");

    #[cfg(all(
        any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
        ),
        feature = "vulkan-demo",
    ))]
    let title = ui
        .create(
            WidgetKind::Label,
            Some("Vulkan canvas with controls (toggle spin with checkbox)"),
        )
        .expect("label should be created");

    #[cfg(all(
        any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
        ),
        feature = "vulkan-demo",
    ))]
    let spin_checkbox = ui
        .create(WidgetKind::Checkbox, Some("Spin cube"))
        .expect("checkbox should be created");
    #[cfg(all(
        any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
        ),
        feature = "vulkan-demo",
    ))]
    ui.set_checked(spin_checkbox, true)
        .expect("checkbox state should be set");

    #[cfg(all(
        any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
        ),
        feature = "vulkan-demo",
    ))]
    let spin_speed = ui
        .create(WidgetKind::ComboBox, Some("1.0x|0.5x|0.25x|2.0x|4.0x"))
        .expect("spin speed combo should be created");

    let canvas = match ui.create(WidgetKind::VulkanCanvas, None) {
        Ok(id) => id,
        Err(_) => ui
            .create(WidgetKind::Canvas, None)
            .expect("canvas should be created"),
    };
    ui.set_min_size(canvas, 900, 500)
        .expect("canvas minimum size should be set");
    ui.set_flex_grow(canvas, 1.0).expect("canvas should grow");

    ui.attach(window, container).expect("attach container");
    ui.set_flex_grow(container, 1.0)
        .expect("container should grow");

    #[cfg(all(
        any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
        ),
        feature = "vulkan-demo",
    ))]
    ui.attach(container, title).expect("attach label");
    #[cfg(all(
        any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
        ),
        feature = "vulkan-demo",
    ))]
    ui.attach(container, spin_checkbox)
        .expect("attach checkbox");
    #[cfg(all(
        any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
        ),
        feature = "vulkan-demo",
    ))]
    ui.attach(container, spin_speed)
        .expect("attach spin speed combo");

    ui.attach(container, canvas).expect("attach canvas");

    ui.set_layout_root(window).expect("layout root");
    ui.show(window).expect("show window");

    #[cfg(all(
        any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
        ),
        feature = "vulkan-demo",
    ))]
    let handle = match ui.vulkan_canvas_handle(canvas) {
        Ok(raw_handle) => raw_handle.into_vulkan_canvas_handle(),
        Err(err) => {
            eprintln!(
                "Vulkan canvas handle unavailable ({err}); falling back to built-in demo cube."
            );
            if let Err(fallback_err) = ui.draw_demo_cube(canvas) {
                eprintln!("Fallback demo cube draw failed: {fallback_err}");
            }
            platform_backend::run_event_loop(ui).expect("event loop should run");
            return;
        }
    };
    #[cfg(all(
        any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
        ),
        feature = "vulkan-demo",
    ))]
    println!("Vulkan canvas host handle: {:?}", handle);

    #[cfg(all(
        any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
        ),
        feature = "vulkan-demo",
    ))]
    let mut renderer = match vulkan_cube::create_cube_renderer(handle) {
        Ok(value) => {
            value.print_summary();
            value
        }
        Err(err) => {
            eprintln!("Vulkan renderer init failed ({err}); falling back to built-in demo cube.");
            if let Err(fallback_err) = ui.draw_demo_cube(canvas) {
                eprintln!("Fallback demo cube draw failed: {fallback_err}");
            }
            platform_backend::run_event_loop(ui).expect("event loop should run");
            return;
        }
    };

    #[cfg(not(all(
        any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
        ),
        feature = "vulkan-demo",
    )))]
    {
        match ui.draw_demo_cube(canvas) {
        Ok(()) => println!(
            "Vulkan renderer code is included but disabled; showing built-in fallback cube. Re-run with --features <backend-feature>,vulkan-demo for real Vulkan rendering."
        ),
        // Web has no 2D substitute for a GPU canvas; TUI has a built-in
        // demo cube. Both already hold the labeled VulkanCanvas
        // placeholder created above, so a refusal is expected, not fatal.
        Err(error) => println!(
            "No drawable GPU surface on this lane ({error}); showing the labeled VulkanCanvas placeholder."
        ),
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
        let mut closed = false;
        let mut renderer_failed = false;
        while !closed {
            ui.dispatch_events(|event| match event {
                native_gui::UiEvent::WindowClosed { widget_id } => {
                    if widget_id == window {
                        closed = true;
                    }
                }
                native_gui::UiEvent::Toggled { widget_id, checked }
                    if widget_id == spin_checkbox =>
                {
                    renderer.set_spinning(checked);
                }
                native_gui::UiEvent::SelectionChanged {
                    widget_id,
                    selected,
                    index: _,
                } if widget_id == spin_speed => {
                    if let Some(value) = selected.and_then(|text| parse_spin_speed(&text)) {
                        renderer.set_spin_speed(value);
                    }
                }
                _ => {}
            })
            .expect("dispatch events should succeed");

            if !closed {
                if let Err(err) = renderer.draw_frame() {
                    eprintln!(
                        "Vulkan frame render failed ({err}); falling back to built-in demo cube."
                    );
                    renderer_failed = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(16));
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

    #[cfg(not(all(
        any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
        ),
        feature = "vulkan-demo",
    )))]
    platform_backend::run_event_loop(ui).expect("event loop should run");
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

#[cfg(test)]
mod tests {
    use super::{parse_spin_speed, IntoVulkanCanvasHandle};
    use native_gui::{Ui, VulkanCanvasHandle, WidgetKind};

    #[test]
    fn win32_tuple_handle_converts_to_vulkan_canvas_handle() {
        assert_eq!(
            (0x1234_usize, 0x5678_usize).into_vulkan_canvas_handle(),
            VulkanCanvasHandle::Win32 {
                hwnd: 0x1234,
                hinstance: 0x5678,
            }
        );
    }

    #[test]
    fn vulkan_canvas_handle_passes_through_unchanged() {
        let x11 = VulkanCanvasHandle::X11 {
            window: 42,
            display: 99,
        };
        assert_eq!(x11.into_vulkan_canvas_handle(), x11);

        let wayland = VulkanCanvasHandle::Wayland {
            surface: 7,
            display: 11,
        };
        assert_eq!(wayland.into_vulkan_canvas_handle(), wayland);
    }

    #[test]
    fn parse_spin_speed_accepts_combo_items_and_rejects_invalid_values() {
        assert_eq!(parse_spin_speed("1.0x"), Some(1.0));
        assert_eq!(parse_spin_speed("0.25x"), Some(0.25));
        assert_eq!(parse_spin_speed(" 2.0x "), Some(2.0));
        assert_eq!(parse_spin_speed("0.0x"), Some(0.0));
        assert_eq!(parse_spin_speed("-1.0x"), None);
        assert_eq!(parse_spin_speed("fast"), None);
        assert_eq!(parse_spin_speed(""), None);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn mock_vulkan_canvas_exposes_handle_and_demo_cube() {
        let backend = native_gui::backend::mock::MockBackend::default();
        let mut ui = Ui::new(backend);
        let window = ui
            .create(WidgetKind::Window, Some("VulkanCanvas test"))
            .expect("window");
        let canvas = ui
            .create(WidgetKind::VulkanCanvas, None)
            .expect("vulkan canvas");
        ui.attach(window, canvas).expect("attach");
        ui.show(window).expect("show");

        let handle = ui
            .vulkan_canvas_handle(canvas)
            .expect("mock vulkan canvas handle");
        assert_eq!(handle, canvas.0 as usize);
        ui.draw_demo_cube(canvas).expect("mock demo cube");
    }

    #[cfg(all(target_os = "windows", feature = "windows-backend"))]
    #[test]
    fn win32_vulkan_canvas_handle_converts_to_non_zero_win32_variant() {
        let backend = super::platform_backend::make_backend("NativeGuiRsVulkanCanvasWidgetTest")
            .expect("win32 backend");
        let mut ui = Ui::new(backend);
        let window = ui
            .create(WidgetKind::Window, Some("VulkanCanvas Win32 test"))
            .expect("window");
        let canvas = ui
            .create(WidgetKind::VulkanCanvas, None)
            .expect("vulkan canvas");
        ui.attach(window, canvas).expect("attach");
        ui.show(window).expect("show");

        let handle = ui
            .vulkan_canvas_handle(canvas)
            .expect("win32 vulkan canvas handle")
            .into_vulkan_canvas_handle();
        match handle {
            VulkanCanvasHandle::Win32 { hwnd, hinstance } => {
                assert_ne!(hwnd, 0);
                assert_ne!(hinstance, 0);
            }
            other => panic!("expected Win32 VulkanCanvasHandle, got {other:?}"),
        }
    }
}
