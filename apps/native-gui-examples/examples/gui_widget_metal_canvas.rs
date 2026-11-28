#[cfg(any(
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(
        not(target_arch = "wasm32"),
        feature = "tui-backend",
        not(any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
            all(target_os = "macos", feature = "cocoa-backend"),
        )),
    ),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
use std::time::Duration;

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
use native_gui::{ContainerDirection, Ui, WidgetKind};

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

    // 8 vertices with rainbow colors matching the Vulkan demo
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

    const BASE_CUBE_INDICES: [u16; 36] = [
        0, 3, 2, 2, 1, 0, 4, 5, 6, 6, 7, 4, 0, 4, 7, 7, 3, 0, 1, 2, 6, 6, 5, 1, 3, 7, 6, 6, 2, 3,
        0, 1, 5, 5, 4, 0,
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

    float yaw = uniforms.yaw;
    float pitch = uniforms.pitch;
    float cy = cos(yaw);
    float sy = sin(yaw);
    float cx = cos(pitch);
    float sx = sin(pitch);

    float3 in_pos = float3(vertices[vid].position);
    float3 in_col = float3(vertices[vid].color);

    // Cross-platform standard comparison fixture matching Win32/GTK/Web paint_demo_cube:
    // x1 = x * cy + z * sy
    // z1 = -x * sy + z * cy
    // y2 = y * cx - z1 * sx
    // z2 = y * sx + z1 * cx
    float x1 = in_pos.x * cy + in_pos.z * sy;
    float z1 = -in_pos.x * sy + in_pos.z * cy;
    float y2 = in_pos.y * cx - z1 * sx;
    float z2 = in_pos.y * sx + z1 * cx;

    // Projected coordinates in NDC matching (min(w,h) * 0.28) / (z2 + 4.0):
    // scale = (min(w,h) * 0.28) / (z2 + 4.0)
    // ndc_x = (x1 * scale) / (w * 0.5) = (0.56 / aspect) * x1 / (z2 + 4.0)
    // ndc_y = (y2 * scale) / (h * 0.5) - 0.04 = (0.56 * y2) / (z2 + 4.0) - 0.04
    float clip_w = z2 + 4.0;
    float clip_x = (0.56 / aspect) * x1;
    float clip_y = 0.56 * y2 - 0.04 * clip_w;
    // Map z2 to Metal [0, 1] depth range with reverse depth so closer faces (larger z2) pass Less:
    float clip_z = -0.3 * z2 + 1.2;

    VertexOut out;
    out.position = float4(clip_x, clip_y, clip_z, clip_w);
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

        #[allow(dead_code)]
        pub fn wait_idle(&self) -> GuiResult<()> {
            Ok(())
        }

        pub fn draw_frame(&mut self) -> GuiResult<()> {
            let now = Instant::now();
            let dt = (now - self.last_frame).as_secs_f32();
            self.last_frame = now;
            if self.spinning {
                self.spin_phase_seconds += dt * self.spin_speed;
            }

            objc2::rc::autoreleasepool(|_| {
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
                    let color_att: Id =
                        msg_send![color_attachments, objectAtIndexedSubscript: 0usize];
                    let _: () = msg_send![color_att, setTexture: texture];
                    let _: () = msg_send![color_att, setLoadAction: 2u64]; // MTLLoadActionClear
                    let _: () = msg_send![color_att, setStoreAction: 1u64]; // MTLStoreActionStore
                    let clear_color = MTLClearColor {
                        red: 0.08,
                        green: 0.10,
                        blue: 0.14,
                        alpha: 1.0,
                    };
                    let _: () = msg_send![color_att, setClearColor: clear_color];

                    let depth_att: Id = msg_send![pass_desc, depthAttachment];
                    let _: () = msg_send![depth_att, setTexture: self.depth_texture];
                    let _: () = msg_send![depth_att, setLoadAction: 2u64]; // MTLLoadActionClear
                    let _: () = msg_send![depth_att, setStoreAction: 0u64]; // MTLStoreActionDontCare
                    let _: () = msg_send![depth_att, setClearDepth: 1.0f64];

                    let aspect = (width as f32) / (height as f32).max(1.0);
                    let is_screenshot = std::env::var("NATIVE_GUI_SCREENSHOT_MODE").is_ok();
                    let (yaw, pitch) = if is_screenshot {
                        (0.65, -0.45)
                    } else {
                        (
                            self.spin_phase_seconds * 0.9,
                            -0.45 + (self.spin_phase_seconds * 0.6).sin() * 0.5,
                        )
                    };
                    let uniforms = Uniforms {
                        time: self.spin_phase_seconds,
                        aspect,
                        yaw,
                        pitch,
                    };

                    let cmd_buf: Id = msg_send![self.command_queue, commandBuffer];
                    let encoder: Id =
                        msg_send![cmd_buf, renderCommandEncoderWithDescriptor: pass_desc];
                    let _: () = msg_send![encoder, setRenderPipelineState: self.pipeline_state];
                    let _: () = msg_send![encoder, setDepthStencilState: self.depth_state];
                    // CLOCKWISE + back-face cull: CCW showed the interior/floor
                    // of the cube on this camera. CLOCKWISE matches the Vulkan
                    // convention that shows a convex box with the top face visible.
                    let _: () = msg_send![encoder, setCullMode: 2u64]; // MTLCullModeBack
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
                    Ok(())
                }
            })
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

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsMetalCanvasWidget").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("MetalCanvas widget example"))
        .expect("window should be created");
    ui.set_size(window, 960, 640)
        .expect("window size should be set");

    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("container direction should be set");

    let title = ui
        .create(
            WidgetKind::Label,
            Some("Apple Metal canvas with controls (macOS native CAMetalLayer)"),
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
        .expect("spin speed spinner should be created");
    ui.set_range(spin_speed, 1, 10)
        .expect("set spin speed range");
    ui.set_step(spin_speed, 1).expect("set spin speed step");
    ui.set_value(spin_speed, 1).expect("set spin speed value");
    ui.set_size(spin_speed, 70, 24)
        .expect("set spin speed size");

    let canvas = ui
        .create(WidgetKind::MetalCanvas, None)
        .expect("metal canvas should be created");
    ui.set_min_size(canvas, 900, 500)
        .expect("canvas minimum size should be set");
    ui.set_flex_grow(canvas, 1.0).expect("canvas should grow");

    ui.attach(window, container).expect("attach container");
    ui.set_flex_grow(container, 1.0)
        .expect("container should grow");
    ui.attach(container, title).expect("attach label");
    ui.attach(container, controls).expect("attach controls");
    ui.attach(controls, spin_checkbox).expect("attach checkbox");
    ui.attach(controls, speed_label)
        .expect("attach speed label");
    ui.attach(controls, spin_speed)
        .expect("attach spin speed spinner");
    ui.attach(container, canvas).expect("attach canvas");

    ui.set_layout_root(window).expect("layout root");
    ui.show(window).expect("show window");
    ui.compute_layout(window, 960.0, 640.0)
        .expect("compute layout");

    let handle = ui
        .metal_canvas_handle(canvas)
        .expect("metal canvas handle should be available after show");
    println!("Metal canvas host handle: {:?}", handle);

    let mut renderer = match metal_cube::create_cube_renderer(handle) {
        Ok(value) => value,
        Err(err) => {
            eprintln!("Metal renderer init failed ({err}); falling back to built-in demo cube.");
            if let Err(fallback_err) = ui.draw_demo_cube(canvas) {
                eprintln!("Fallback demo cube draw failed: {fallback_err}");
            }
            platform_backend::run_event_loop(ui).expect("event loop should run");
            return;
        }
    };

    let mut closed = false;
    let mut renderer_failed = false;
    let autoclose = platform_backend::Autoclose::from_env();
    while !closed {
        if autoclose.expired() {
            break;
        }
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
            native_gui::UiEvent::Toggled { widget_id, checked } if widget_id == spin_checkbox => {
                renderer.set_spinning(checked);
            }
            native_gui::UiEvent::ValueChanged { widget_id, value } if widget_id == spin_speed => {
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
                eprintln!("Metal frame render failed ({err}); falling back to built-in demo cube.");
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
    }
}

// Web/TUI have no Metal surface. The contract's degradation rule is a labeled
// placeholder, and both backends render `WidgetKind::MetalCanvas` that way, so
// this path builds the same widget tree without the objc2 renderer.
#[cfg(any(
    all(target_arch = "wasm32", feature = "web-backend"),
    all(
        not(target_arch = "wasm32"),
        feature = "tui-backend",
        not(any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
            all(target_os = "macos", feature = "cocoa-backend"),
        )),
    ),
))]
fn main() {
    use native_gui::{ContainerDirection, Ui, WidgetKind};

    let backend =
        platform_backend::make_backend("NativeGuiRsMetalCanvasWidget").expect("create backend");
    let mut ui = Ui::new(backend);
    platform_backend::configure_gpu_degradation(&mut ui);

    let window = ui
        .create(WidgetKind::Window, Some("MetalCanvas widget example"))
        .expect("window should be created");
    ui.set_size(window, 960, 640)
        .expect("window size should be set");

    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("container direction should be set");

    let canvas = ui
        .create(WidgetKind::MetalCanvas, None)
        .expect("metal canvas placeholder should be created");
    ui.set_min_size(canvas, 900, 500)
        .expect("canvas minimum size should be set");
    ui.set_flex_grow(canvas, 1.0).expect("canvas should grow");

    ui.attach(window, container).expect("attach container");
    ui.set_flex_grow(container, 1.0)
        .expect("container should grow");
    ui.attach(container, canvas).expect("attach canvas");
    ui.set_layout_root(window).expect("layout root");
    ui.show(window).expect("show window");

    platform_backend::run_event_loop(ui).expect("event loop should run");
}

#[cfg(not(any(
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(
        not(target_arch = "wasm32"),
        feature = "tui-backend",
        not(any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
            all(target_os = "macos", feature = "cocoa-backend"),
        )),
    ),
)))]
fn main() {
    eprintln!("This example requires macOS and the cocoa-backend feature: cargo run --features cocoa-backend --example gui_widget_metal_canvas");
}
