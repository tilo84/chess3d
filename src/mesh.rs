#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4],
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn compute_smooth_normals(&mut self) {
        for v in &mut self.vertices {
            v.normal = [0.0; 3];
        }
        for chunk in self.indices.chunks(3) {
            if chunk.len() < 3 {
                continue;
            }
            let a = self.vertices[chunk[0] as usize].pos;
            let b = self.vertices[chunk[1] as usize].pos;
            let c = self.vertices[chunk[2] as usize].pos;
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            for &idx in chunk {
                let vn = &mut self.vertices[idx as usize].normal;
                vn[0] += n[0];
                vn[1] += n[1];
                vn[2] += n[2];
            }
        }
        for v in &mut self.vertices {
            let l =
                (v.normal[0] * v.normal[0] + v.normal[1] * v.normal[1] + v.normal[2] * v.normal[2])
                    .sqrt();
            if l > 1e-8 {
                v.normal = [v.normal[0] / l, v.normal[1] / l, v.normal[2] / l];
            } else {
                v.normal = [0.0, 1.0, 0.0];
            }
        }
    }
}