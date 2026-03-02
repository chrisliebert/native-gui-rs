#version 450
layout(location = 0) in vec3 in_pos;
layout(location = 1) in vec3 in_color;
layout(location = 0) out vec3 out_color;

layout(push_constant) uniform Push {
    vec4 params; // x = time, y = aspect
} push_data;

void main() {
    float t = push_data.params.x;
    float aspect = max(push_data.params.y, 0.0001);

    float cy = cos(t * 0.9);
    float sy = sin(t * 0.9);
    float cx = cos(t * 0.6);
    float sx = sin(t * 0.6);

    mat3 rot_y = mat3(
        cy, 0.0, sy,
        0.0, 1.0, 0.0,
        -sy, 0.0, cy
    );

    mat3 rot_x = mat3(
        1.0, 0.0, 0.0,
        0.0, cx, -sx,
        0.0, sx, cx
    );

    vec3 world = rot_y * rot_x * in_pos;
    vec3 view = world + vec3(0.0, 0.0, -4.0);

    float fov = radians(45.0);
    float f = 1.0 / tan(fov * 0.5);
    float near = 0.1;
    float far = 20.0;

    mat4 proj = mat4(
        vec4(f / aspect, 0.0, 0.0, 0.0),
        vec4(0.0, f, 0.0, 0.0),
        vec4(0.0, 0.0, (far + near) / (near - far), -1.0),
        vec4(0.0, 0.0, (2.0 * far * near) / (near - far), 0.0)
    );

    gl_Position = proj * vec4(view, 1.0);
    out_color = in_color;
}
