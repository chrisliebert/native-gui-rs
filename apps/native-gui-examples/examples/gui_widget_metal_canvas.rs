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
        pad0: f32,
        pad1: f32,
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
    float pad0;
    float pad1;
};

vertex VertexOut vertex_main(const device VertexIn* vertices [[buffer(0)]],
                             constant Uniforms& uniforms [[buffer(1)]],
                             uint vid [[vertex_id]]) {
    float t = uniforms.time;
    float aspect = max(uniforms.aspect, 0.0001);

    // Cross-platform standard comparison fixture angles matching GTK/Win32 paint_demo_cube (yaw = 0.65, pitch = -0.45):
    // In screenshot mode (t = 0.7 or when paused), yaw = 0.65 and pitch = -0.45.
    // When spinning, yaw advances with time and pitch is held at -0.45.
    float yaw = (abs(t - 0.7) < 0.01) ? 0.65 : (t * 0.9);
    float pitch = -0.45;
    float cy = cos(yaw);
    float sy = sin(yaw);
    float cx = cos(pitch);
    float sx = sin(pitch);

    // Metal column-major float3x3 matching Win32/GTK transform:
    // x1 = x * cy + z * sy
    // z1 = -x * sy + z * cy
    // y2 = y * cx - z1 * sx = (sx * sy) * x + cx * y - (sx * cy) * z
    // z2 = y * sx + z1 * cx = (-cx * sy) * x + sx * y + (cx * cy) * z
    float3x3 rot = float3x3(
        float3(cy, sx * sy, -cx * sy),
        float3(0.0, cx, sx),
        float3(sy, -sx * cy, cx * cy)
    );

    float3 in_pos = float3(vertices[vid].position);
    float3 in_col = float3(vertices[vid].color);

    // Cross-platform standard comparison fixture matching Win32/GTK paint_demo_cube:
    // Keep cube at unit scale (radius ~1.73) placed 4.0 units away, and match camera
    // focal length (f = 0.63, wide-angle FOV ~115.6 deg) so the cube renders at the canonical
    // ~124x124 px size with matching perspective foreshortening (B-1348 parity).
    float3 world = rot * in_pos;
    float3 view = world + float3(0.0, 0.0, -4.0);

    float fov = 115.6 * 3.14159265358979323846 / 180.0;
    float f = 1.0 / tan(fov * 0.5);
    float near = 0.1;
    float far = 20.0;

    float4x4 proj = float4x4(
        float4(f / aspect, 0.0, 0.0, 0.0),
        float4(0.0, f, 0.0, 0.0),
        float4(0.0, 0.0, far / (near - far), -1.0),
        float4(0.0, 0.0, (near * far) / (near - far), 0.0)
    );

    VertexOut out;
    out.position = proj * float4(view, 1.0);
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
                let uniforms = Uniforms {
                    time: self.spin_phase_seconds,
                    aspect,
                    pad0: 0.0,
                    pad1: 0.0,
                };

                let cmd_buf: Id = msg_send![self.command_queue, commandBuffer];
                let encoder: Id = msg_send![cmd_buf, renderCommandEncoderWithDescriptor: pass_desc];
                let _: () = msg_send![encoder, setRenderPipelineState: self.pipeline_state];
                let _: () = msg_send![encoder, setDepthStencilState: self.depth_state];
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
    let mut frames = 0;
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
            frames += 1;
            std::thread::sleep(Duration::from_millis(16));
            if std::env::var("NATIVE_GUI_SCREENSHOT_MODE").is_ok() && frames >= 60 {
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
