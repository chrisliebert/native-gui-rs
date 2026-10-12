#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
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

    const CUBE_INDICES: [u16; 36] = [
        0, 1, 2, 2, 3, 0, // front
        1, 5, 6, 6, 2, 1, // right
        5, 4, 7, 7, 6, 5, // back
        4, 0, 3, 3, 7, 4, // left
        3, 2, 6, 6, 7, 3, // top
        4, 5, 1, 1, 0, 4, // bottom
    ];

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Uniforms {
        mvp: [[f32; 4]; 4],
    }

    const SHADER_SOURCE: &str = r#"
#include <metal_stdlib>
using namespace metal;

struct VertexIn {
    float3 position;
    float3 color;
};

struct VertexOut {
    float4 position [[position]];
    float4 color;
};

struct Uniforms {
    float4x4 mvp;
};

vertex VertexOut vertex_main(const device VertexIn* vertices [[buffer(0)]],
                             constant Uniforms& uniforms [[buffer(1)]],
                             uint vid [[vertex_id]]) {
    VertexOut out;
    out.position = uniforms.mvp * float4(vertices[vid].position, 1.0);
    out.color = float4(vertices[vid].color, 1.0);
    return out;
}

fragment float4 fragment_main(VertexOut in [[stage_in]]) {
    return in.color;
}
"#;

    fn perspective_matrix(fov_y_rad: f32, aspect: f32, near: f32, far: f32) -> [[f32; 4]; 4] {
        let f = 1.0 / (fov_y_rad / 2.0).tan();
        [
            [f / aspect, 0.0, 0.0, 0.0],
            [0.0, f, 0.0, 0.0],
            [0.0, 0.0, far / (near - far), -1.0],
            [0.0, 0.0, (near * far) / (near - far), 0.0],
        ]
    }

    fn mat4_mul(a: &[[f32; 4]; 4], b: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
        let mut out = [[0.0f32; 4]; 4];
        for col in 0..4 {
            for row in 0..4 {
                out[col][row] = a[0][row] * b[col][0]
                    + a[1][row] * b[col][1]
                    + a[2][row] * b[col][2]
                    + a[3][row] * b[col][3];
            }
        }
        out
    }

    fn rotation_matrix_x(rad: f32) -> [[f32; 4]; 4] {
        let c = rad.cos();
        let s = rad.sin();
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, c, s, 0.0],
            [0.0, -s, c, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    }

    fn rotation_matrix_y(rad: f32) -> [[f32; 4]; 4] {
        let c = rad.cos();
        let s = rad.sin();
        [
            [c, 0.0, -s, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [s, 0.0, c, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    }

    fn translation_matrix(x: f32, y: f32, z: f32) -> [[f32; 4]; 4] {
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [x, y, z, 1.0],
        ]
    }

    pub struct MetalCubeRenderer {
        layer: Id,
        _device: Id,
        command_queue: Id,
        pipeline_state: Id,
        vertex_buffer: Id,
        index_buffer: Id,
        spinning: bool,
        spin_speed: f32,
        angle: f32,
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
                return Err(GuiError::Backend("failed to compile Metal shader".to_owned()));
            }

            let vert_name = objc2_foundation::NSString::from_str("vertex_main");
            let frag_name = objc2_foundation::NSString::from_str("fragment_main");
            let vert_fn: Id = msg_send![library, newFunctionWithName: &*vert_name];
            let frag_fn: Id = msg_send![library, newFunctionWithName: &*frag_name];

            let pipe_desc_class = AnyClass::get(std::ffi::CStr::from_bytes_with_nul(b"MTLRenderPipelineDescriptor\0").unwrap())
                .ok_or_else(|| GuiError::Backend("missing MTLRenderPipelineDescriptor class".to_owned()))?;
            let pipe_desc: Id = msg_send![pipe_desc_class, new];
            let _: () = msg_send![pipe_desc, setVertexFunction: vert_fn];
            let _: () = msg_send![pipe_desc, setFragmentFunction: frag_fn];
            let color_attachments: Id = msg_send![pipe_desc, colorAttachments];
            let color_att: Id = msg_send![color_attachments, objectAtIndexedSubscript: 0usize];
            let _: () = msg_send![color_att, setPixelFormat: 80u64];

            let mut pipe_err: Id = std::ptr::null_mut();
            let pipeline_state: Id = msg_send![
                device,
                newRenderPipelineStateWithDescriptor: pipe_desc,
                error: &mut pipe_err
            ];
            if pipeline_state.is_null() {
                return Err(GuiError::Backend("failed to create Metal pipeline state".to_owned()));
            }

            let command_queue: Id = msg_send![device, newCommandQueue];
            if command_queue.is_null() {
                return Err(GuiError::Backend("failed to create Metal command queue".to_owned()));
            }

            let vertex_buffer: Id = msg_send![
                device,
                newBufferWithBytes: BASE_CUBE_VERTICES.as_ptr() as *const c_void,
                length: std::mem::size_of_val(&BASE_CUBE_VERTICES),
                options: 0u64
            ];
            let index_buffer: Id = msg_send![
                device,
                newBufferWithBytes: CUBE_INDICES.as_ptr() as *const c_void,
                length: std::mem::size_of_val(&CUBE_INDICES),
                options: 0u64
            ];

            Ok(MetalCubeRenderer {
                layer,
                _device: device,
                command_queue,
                pipeline_state,
                vertex_buffer,
                index_buffer,
                spinning: true,
                spin_speed: 1.0,
                angle: 0.0,
                last_frame: Instant::now(),
            })
        }
    }

    impl MetalCubeRenderer {
        pub fn set_spinning(&mut self, spinning: bool) {
            self.spinning = spinning;
        }

        pub fn set_spin_speed(&mut self, speed: f32) {
            self.spin_speed = speed;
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
                self.angle += self.spin_speed * dt * 1.5;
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

                let pass_desc_class = AnyClass::get(std::ffi::CStr::from_bytes_with_nul(b"MTLRenderPassDescriptor\0").unwrap())
                    .ok_or_else(|| GuiError::Backend("missing MTLRenderPassDescriptor class".to_owned()))?;
                let pass_desc: Id = msg_send![pass_desc_class, renderPassDescriptor];
                let color_attachments: Id = msg_send![pass_desc, colorAttachments];
                let color_att: Id = msg_send![color_attachments, objectAtIndexedSubscript: 0usize];
                let _: () = msg_send![color_att, setTexture: texture];
                let _: () = msg_send![color_att, setLoadAction: 2u64];
                let _: () = msg_send![color_att, setStoreAction: 1u64];

                let width: usize = msg_send![texture, width];
                let height: usize = msg_send![texture, height];
                let aspect = (width as f32) / (height as f32).max(1.0);

                let proj = perspective_matrix(std::f32::consts::FRAC_PI_4, aspect, 0.1, 100.0);
                let view = translation_matrix(0.0, 0.0, -4.5);
                let rot_x = rotation_matrix_x(self.angle * 0.7);
                let rot_y = rotation_matrix_y(self.angle);
                let model = mat4_mul(&rot_x, &rot_y);
                let view_model = mat4_mul(&view, &model);
                let mvp = mat4_mul(&proj, &view_model);
                let uniforms = Uniforms { mvp };

                let cmd_buf: Id = msg_send![self.command_queue, commandBuffer];
                let encoder: Id = msg_send![cmd_buf, renderCommandEncoderWithDescriptor: pass_desc];
                let _: () = msg_send![encoder, setRenderPipelineState: self.pipeline_state];
                let _: () = msg_send![encoder, setVertexBuffer: self.vertex_buffer, offset: 0usize, atIndex: 0usize];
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
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn parse_spin_speed(selection: &str) -> Option<f32> {
    let normalized = selection.trim().trim_end_matches('x').trim();
    normalized
        .parse::<f32>()
        .ok()
        .filter(|speed| speed.is_finite() && *speed >= 0.0)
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

    let spin_checkbox = ui
        .create(WidgetKind::Checkbox, Some("Spin cube"))
        .expect("checkbox should be created");
    ui.set_checked(spin_checkbox, true)
        .expect("checkbox state should be set");

    let spin_speed = ui
        .create(WidgetKind::ComboBox, Some("1.0x|0.5x|0.25x|2.0x|4.0x"))
        .expect("spin speed combo should be created");

    let canvas = ui
        .create(WidgetKind::MetalCanvas, None)
        .expect("metal canvas should be created");
    ui.set_min_size(canvas, 900, 500)
        .expect("canvas minimum size should be set");
    ui.set_flex_grow(canvas, 1.0).expect("canvas should grow");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, title).expect("attach label");
    ui.attach(container, spin_checkbox).expect("attach checkbox");
    ui.attach(container, spin_speed).expect("attach spin speed combo");
    ui.attach(container, canvas).expect("attach canvas");

    ui.set_layout_root(window).expect("layout root");
    ui.show(window).expect("show window");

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
    while !closed {
        ui.dispatch_events(|event| match event {
            native_gui::UiEvent::WindowClosed { widget_id } => {
                if widget_id == window {
                    closed = true;
                }
            }
            native_gui::UiEvent::Toggled { widget_id, checked } if widget_id == spin_checkbox => {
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

#[cfg(not(all(target_os = "macos", feature = "cocoa-backend")))]
fn main() {
    eprintln!("This example requires macOS and the cocoa-backend feature: cargo run --features cocoa-backend --example gui_widget_metal_canvas");
}

