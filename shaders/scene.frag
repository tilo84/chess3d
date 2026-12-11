#version 330 core
in vec3 v_normal;
in vec4 v_color;
uniform vec3 u_tint;
uniform float u_alpha;
uniform int u_use_vertex_color;
uniform vec3 u_light_dir;
uniform vec3 u_light_color;
uniform vec3 u_ambient;
out vec4 frag_color;
void main() {
    vec3 base = mix(u_tint, v_color.rgb, float(u_use_vertex_color));
    vec3 n = normalize(v_normal);
    float diff = max(dot(n, -normalize(u_light_dir)), 0.0);
    vec3 lit = base * (u_ambient + u_light_color * diff);
    frag_color = vec4(lit, u_alpha * v_color.a);
}