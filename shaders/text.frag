#version 330 core
in vec2 v_uv;
in vec4 v_color;
uniform sampler2D u_tex;
out vec4 frag_color;
void main() {
    float a = texture(u_tex, v_uv).r * v_color.a;
    if (a < 0.05) discard;
    frag_color = vec4(v_color.rgb, a);
}