#version 330 core
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec4 a_color;
uniform mat4 u_proj;
uniform mat4 u_view;
uniform mat4 u_model;
out vec3 v_normal;
out vec4 v_color;
void main() {
    v_color = a_color;
    v_normal = mat3(u_model) * a_normal;
    gl_Position = u_proj * u_view * u_model * vec4(a_pos, 1.0);
}