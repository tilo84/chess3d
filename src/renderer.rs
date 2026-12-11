use std::collections::HashMap;

use glow::HasContext;

use crate::math::{ortho_px, Mat4};
use crate::mesh::Mesh;

pub struct GpuMesh {
    vao: glow::VertexArray,
    #[allow(dead_code)]
    ebo: glow::Buffer,
    count: gl::types::GLsizei,
}

pub struct SceneItem<'a> {
    pub mesh: &'a Mesh,
    pub model: Mat4,
    pub tint: [f32; 3],
    pub alpha: f32,
    pub use_vertex_color: bool,
}

pub struct UiRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color: [f32; 4],
}

pub struct TextRun {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub color: [f32; 4],
}

struct SceneUniforms {
    proj: glow::UniformLocation,
    view: glow::UniformLocation,
    model: glow::UniformLocation,
    tint: glow::UniformLocation,
    alpha: glow::UniformLocation,
    use_vertex_color: glow::UniformLocation,
    light_dir: glow::UniformLocation,
    light_color: glow::UniformLocation,
    ambient: glow::UniformLocation,
}

struct UiUniforms {
    proj: glow::UniformLocation,
}

struct TextUniforms {
    proj: glow::UniformLocation,
    tex: glow::UniformLocation,
}

pub struct Renderer {
    ctx: glow::Context,
    scene_prog: glow::Program,
    ui_prog: glow::Program,
    text_prog: glow::Program,
    scene_u: SceneUniforms,
    ui_u: UiUniforms,
    text_u: TextUniforms,
    font_tex: glow::Texture,
    meshes: HashMap<usize, GpuMesh>,
    ui_vao: glow::VertexArray,
    ui_vbo: glow::Buffer,
    text_vao: glow::VertexArray,
    text_vbo: glow::Buffer,
    flat: bool,
}

unsafe fn compile(ctx: &glow::Context, vs_src: &str, fs_src: &str) -> Result<glow::Program, String> {
    unsafe {
        let prog = ctx.create_program().map_err(|e| format!("create_program: {e:?}"))?;
        let vs = ctx.create_shader(glow::VERTEX_SHADER).unwrap();
        ctx.shader_source(vs, vs_src);
        ctx.compile_shader(vs);
        if !ctx.get_shader_compile_status(vs) {
            return Err(format!("vertex shader: {}", ctx.get_shader_info_log(vs)));
        }
        let fs = ctx.create_shader(glow::FRAGMENT_SHADER).unwrap();
        ctx.shader_source(fs, fs_src);
        ctx.compile_shader(fs);
        if !ctx.get_shader_compile_status(fs) {
            return Err(format!("fragment shader: {}", ctx.get_shader_info_log(fs)));
        }
        ctx.attach_shader(prog, vs);
        ctx.attach_shader(prog, fs);
        ctx.link_program(prog);
        if !ctx.get_program_link_status(prog) {
            return Err(format!("link: {}", ctx.get_program_info_log(prog)));
        }
        ctx.detach_shader(prog, vs);
        ctx.detach_shader(prog, fs);
        ctx.delete_shader(vs);
        ctx.delete_shader(fs);
        Ok(prog)
    }
}

fn build_font_atlas() -> Vec<u8> {
    let mut atlas = vec![0u8; 128 * 64];
    for gi in 0..128usize {
        let col = gi % 16;
        let row_cell = gi / 16;
        let glyph = &font8x8::BASIC_UNICODE[gi].1;
        for row in 0..8usize {
            let byte = glyph[row];
            for x in 0..8usize {
                if byte & (1 << x) != 0 {
                    let px = row_cell * 8 + row;
                    let py = col * 8 + x;
                    atlas[px * 128 + py] = 255;
                }
            }
        }
    }
    atlas
}

impl Renderer {
    pub fn new(ctx: glow::Context) -> Result<Self, String> {
        let flat = std::env::var("CHESS3D_FLAT").is_ok();
        unsafe {
            let scene_prog = compile(
                &ctx,
                include_str!("../shaders/scene.vert"),
                include_str!("../shaders/scene.frag"),
            )?;
            let ui_prog = compile(
                &ctx,
                include_str!("../shaders/ui.vert"),
                include_str!("../shaders/ui.frag"),
            )?;
            let text_prog = compile(
                &ctx,
                include_str!("../shaders/text.vert"),
                include_str!("../shaders/text.frag"),
            )?;

            let scene_u = SceneUniforms {
                proj: ctx.get_uniform_location(scene_prog, "u_proj").unwrap(),
                view: ctx.get_uniform_location(scene_prog, "u_view").unwrap(),
                model: ctx.get_uniform_location(scene_prog, "u_model").unwrap(),
                tint: ctx.get_uniform_location(scene_prog, "u_tint").unwrap(),
                alpha: ctx.get_uniform_location(scene_prog, "u_alpha").unwrap(),
                use_vertex_color: ctx
                    .get_uniform_location(scene_prog, "u_use_vertex_color")
                    .unwrap(),
                light_dir: ctx.get_uniform_location(scene_prog, "u_light_dir").unwrap(),
                light_color: ctx.get_uniform_location(scene_prog, "u_light_color").unwrap(),
                ambient: ctx.get_uniform_location(scene_prog, "u_ambient").unwrap(),
            };
            let ui_u = UiUniforms {
                proj: ctx.get_uniform_location(ui_prog, "u_proj").unwrap(),
            };
            let text_u = TextUniforms {
                proj: ctx.get_uniform_location(text_prog, "u_proj").unwrap(),
                tex: ctx.get_uniform_location(text_prog, "u_tex").unwrap(),
            };

            let font_tex = ctx
                .create_texture()
                .map_err(|e| format!("texture: {e:?}"))?;
            ctx.bind_texture(glow::TEXTURE_2D, Some(font_tex));
            let atlas = build_font_atlas();
            ctx.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::R8 as i32,
                128,
                64,
                0,
                glow::RED,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&atlas)),
            );
            ctx.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
            ctx.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
            ctx.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_S,
                glow::CLAMP_TO_EDGE as i32,
            );
            ctx.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_T,
                glow::CLAMP_TO_EDGE as i32,
            );

            let ui_vao = ctx.create_vertex_array().map_err(|e| format!("vao: {e:?}"))?;
            let ui_vbo = ctx.create_buffer().map_err(|e| format!("vbo: {e:?}"))?;
            ctx.bind_vertex_array(Some(ui_vao));
            ctx.bind_buffer(glow::ARRAY_BUFFER, Some(ui_vbo));
            ctx.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 24, 0);
            ctx.vertex_attrib_pointer_f32(1, 4, glow::FLOAT, false, 24, 8);
            ctx.enable_vertex_attrib_array(0);
            ctx.enable_vertex_attrib_array(1);

            let text_vao = ctx.create_vertex_array().map_err(|e| format!("vao: {e:?}"))?;
            let text_vbo = ctx.create_buffer().map_err(|e| format!("vbo: {e:?}"))?;
            ctx.bind_vertex_array(Some(text_vao));
            ctx.bind_buffer(glow::ARRAY_BUFFER, Some(text_vbo));
            ctx.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 32, 0);
            ctx.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 32, 8);
            ctx.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, 32, 16);
            ctx.enable_vertex_attrib_array(0);
            ctx.enable_vertex_attrib_array(1);
            ctx.enable_vertex_attrib_array(2);

            ctx.bind_vertex_array(None);
            ctx.bind_buffer(glow::ARRAY_BUFFER, None);
            ctx.enable(glow::DEPTH_TEST);

            Ok(Self {
                ctx,
                scene_prog,
                ui_prog,
                text_prog,
                scene_u,
                ui_u,
                text_u,
                font_tex,
                meshes: HashMap::new(),
                ui_vao,
                ui_vbo,
                text_vao,
                text_vbo,
                flat,
            })
        }
    }

    pub fn begin_frame(&mut self, width: f32, height: f32) {
        unsafe {
            let ctx = &self.ctx;
            ctx.clear_color(0.07, 0.08, 0.12, 1.0);
            ctx.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            ctx.viewport(0, 0, width as i32, height as i32);
            ctx.enable(glow::DEPTH_TEST);
            ctx.disable(glow::BLEND);
        }
    }

    fn upload_mesh(&mut self, mesh: &Mesh) -> GpuMesh {
        unsafe {
            let ctx = &self.ctx;
            let mut data: Vec<f32> = Vec::with_capacity(mesh.vertices.len() * 10);
            for v in &mesh.vertices {
                data.extend_from_slice(&v.pos);
                data.extend_from_slice(&v.normal);
                data.extend_from_slice(&v.color);
            }
            let bytes: &[u8] =
                std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 4);
            let idx_bytes: &[u8] = std::slice::from_raw_parts(
                mesh.indices.as_ptr() as *const u8,
                mesh.indices.len() * 4,
            );
            let vao = ctx.create_vertex_array().unwrap();
            let vbo = ctx.create_buffer().unwrap();
            let ebo = ctx.create_buffer().unwrap();
            ctx.bind_vertex_array(Some(vao));
            ctx.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            ctx.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
            ctx.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
            ctx.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, idx_bytes, glow::STATIC_DRAW);
            ctx.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 40, 0);
            ctx.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, 40, 12);
            ctx.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, 40, 24);
            ctx.enable_vertex_attrib_array(0);
            ctx.enable_vertex_attrib_array(1);
            ctx.enable_vertex_attrib_array(2);
            GpuMesh {
                vao,
                ebo,
                count: mesh.indices.len() as gl::types::GLsizei,
            }
        }
    }

    pub fn draw_scene(&mut self, view: &Mat4, proj: &Mat4, items: &[SceneItem]) {
        let mut opaque: Vec<&SceneItem> = Vec::new();
        let mut transparent: Vec<&SceneItem> = Vec::new();
        for item in items {
            if item.alpha >= 1.0 {
                opaque.push(item);
            } else {
                transparent.push(item);
            }
        }

        unsafe {
            let ctx = &self.ctx;
            ctx.use_program(Some(self.scene_prog));
            ctx.uniform_matrix_4_f32_slice(Some(&self.scene_u.proj), false, proj);
            ctx.uniform_matrix_4_f32_slice(Some(&self.scene_u.view), false, view);
            if self.flat {
                ctx.uniform_3_f32(Some(&self.scene_u.ambient), 1.0, 1.0, 1.0);
                ctx.uniform_3_f32(Some(&self.scene_u.light_color), 0.0, 0.0, 0.0);
            } else {
                ctx.uniform_3_f32(Some(&self.scene_u.ambient), 0.38, 0.38, 0.42);
                ctx.uniform_3_f32(Some(&self.scene_u.light_color), 0.72, 0.70, 0.66);
            }
            ctx.uniform_3_f32(Some(&self.scene_u.light_dir), 0.35, -0.8, 0.45);
        }

        for item in opaque.iter() {
            self.draw_scene_item(item);
        }
        if !transparent.is_empty() {
            unsafe {
                let ctx = &self.ctx;
                ctx.enable(glow::BLEND);
                ctx.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            }
            for item in transparent.iter() {
                self.draw_scene_item(item);
            }
        }
        unsafe {
            self.ctx.bind_vertex_array(None);
        }
    }

    fn draw_scene_item(&mut self, item: &SceneItem) {
        let key = item.mesh as *const Mesh as usize;
        if !self.meshes.contains_key(&key) {
            let gpu = self.upload_mesh(item.mesh);
            self.meshes.insert(key, gpu);
        }
        unsafe {
            let ctx = &self.ctx;
            let gpu = &self.meshes[&key];
            ctx.bind_vertex_array(Some(gpu.vao));
            ctx.uniform_matrix_4_f32_slice(Some(&self.scene_u.model), false, &item.model);
            ctx.uniform_3_f32(
                Some(&self.scene_u.tint),
                item.tint[0],
                item.tint[1],
                item.tint[2],
            );
            ctx.uniform_1_f32(Some(&self.scene_u.alpha), item.alpha);
            ctx.uniform_1_i32(
                Some(&self.scene_u.use_vertex_color),
                if item.use_vertex_color { 1 } else { 0 },
            );
            ctx.draw_elements(glow::TRIANGLES, gpu.count, glow::UNSIGNED_INT, 0);
        }
    }

    pub fn draw_ui(&mut self, width: f32, height: f32, rects: &[UiRect]) {
        if rects.is_empty() {
            return;
        }
        unsafe {
            let ctx = &self.ctx;
            let mut data: Vec<f32> = Vec::with_capacity(rects.len() * 6 * 6);
            for r in rects {
                let (x0, y0, x1, y1) = (r.x, r.y, r.x + r.w, r.y + r.h);
                let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y0), (x1, y1), (x0, y1)];
                for (cx, cy) in corners {
                    data.push(cx);
                    data.push(cy);
                    data.extend_from_slice(&r.color);
                }
            }
            let bytes: &[u8] =
                std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 4);
            ctx.use_program(Some(self.ui_prog));
            ctx.uniform_matrix_4_f32_slice(Some(&self.ui_u.proj), false, &ortho_px(width, height));
            ctx.bind_vertex_array(Some(self.ui_vao));
            ctx.bind_buffer(glow::ARRAY_BUFFER, Some(self.ui_vbo));
            ctx.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
            ctx.disable(glow::DEPTH_TEST);
            ctx.enable(glow::BLEND);
            ctx.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            ctx.draw_arrays(glow::TRIANGLES, 0, (rects.len() * 6) as i32);
            ctx.bind_vertex_array(None);
            ctx.enable(glow::DEPTH_TEST);
        }
    }

    pub fn draw_text(&mut self, width: f32, height: f32, runs: &[TextRun]) {
        if runs.is_empty() {
            return;
        }
        unsafe {
            let ctx = &self.ctx;
            let mut data: Vec<f32> = Vec::new();
            for run in runs {
                let s = run.scale;
                let mut cursor = run.x;
                for ch in run.text.chars() {
                    if ch == ' ' {
                        cursor += 8.0 * s;
                        continue;
                    }
                    let gi = (ch as usize) & 0x7F;
                    let col = gi % 16;
                    let row = gi / 16;
                    let u0 = col as f32 * 8.0 / 128.0;
                    let v0 = row as f32 * 8.0 / 64.0;
                    let u1 = u0 + 8.0 / 128.0;
                    let v1 = v0 + 8.0 / 64.0;
                    let x = cursor;
                    let y = run.y;
                    let quad = [
                        (x, y, u0, v0),
                        (x + 8.0 * s, y, u1, v0),
                        (x + 8.0 * s, y + 8.0 * s, u1, v1),
                        (x, y, u0, v0),
                        (x + 8.0 * s, y + 8.0 * s, u1, v1),
                        (x, y + 8.0 * s, u0, v1),
                    ];
                    for (px, py, u, v) in quad {
                        data.push(px);
                        data.push(py);
                        data.push(u);
                        data.push(v);
                        data.extend_from_slice(&run.color);
                    }
                    cursor += 8.0 * s;
                }
            }
            let vert_count = (data.len() / 8) as i32;
            let bytes: &[u8] =
                std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 4);
            ctx.use_program(Some(self.text_prog));
            ctx.uniform_matrix_4_f32_slice(Some(&self.text_u.proj), false, &ortho_px(width, height));
            ctx.active_texture(glow::TEXTURE0);
            ctx.bind_texture(glow::TEXTURE_2D, Some(self.font_tex));
            ctx.uniform_1_i32(Some(&self.text_u.tex), 0);
            ctx.bind_vertex_array(Some(self.text_vao));
            ctx.bind_buffer(glow::ARRAY_BUFFER, Some(self.text_vbo));
            ctx.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
            ctx.disable(glow::DEPTH_TEST);
            ctx.enable(glow::BLEND);
            ctx.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            ctx.draw_arrays(glow::TRIANGLES, 0, vert_count);
            ctx.bind_vertex_array(None);
            ctx.enable(glow::DEPTH_TEST);
        }
    }

    pub fn read_pixels(&self, width: u32, height: u32) -> Vec<u8> {
        unsafe {
            let mut pixels = vec![0u8; (width * height * 4) as usize];
            self.ctx.read_pixels(
                0,
                0,
                width as i32,
                height as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixels)),
            );
            pixels
        }
    }
}