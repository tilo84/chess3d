use chess::{File, Rank, Square};
use crate::mesh::{Mesh, Vertex};

pub const LIGHT_SQUARE: [f32; 3] = [0.90, 0.82, 0.68];
pub const DARK_SQUARE: [f32; 3] = [0.55, 0.36, 0.22];
pub const FRAME_COLOR: [f32; 3] = [0.30, 0.20, 0.13];

pub fn square_world_center(sq: Square) -> (f32, f32) {
    (
        3.5 - sq.get_file().to_index() as f32,
        sq.get_rank().to_index() as f32 - 3.5,
    )
}

pub fn world_to_square(x: f32, z: f32) -> Option<Square> {
    let file = (4.0 - x - 1e-6).floor();
    let rank = (z + 4.0).floor();
    if file < 0.0 || file > 7.0 || rank < 0.0 || rank > 7.0 {
        return None;
    }
    Some(Square::make_square(
        Rank::from_index(rank as usize),
        File::from_index(file as usize),
    ))
}

fn push_quad(mesh: &mut Mesh, cx: f32, cz: f32, y: f32, half: f32, color: [f32; 3]) {
    let base = mesh.vertices.len() as u32;
    let n = [0.0f32, 1.0, 0.0];
    let c = [color[0], color[1], color[2], 1.0];
    mesh.vertices.push(Vertex { pos: [cx - half, y, cz - half], normal: n, color: c });
    mesh.vertices.push(Vertex { pos: [cx + half, y, cz - half], normal: n, color: c });
    mesh.vertices.push(Vertex { pos: [cx + half, y, cz + half], normal: n, color: c });
    mesh.vertices.push(Vertex { pos: [cx - half, y, cz + half], normal: n, color: c });
    mesh.indices.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
}

pub fn build_board_mesh() -> Mesh {
    let mut mesh = Mesh::new();
    push_quad(&mut mesh, 0.0, 0.0, -0.02, 4.6, FRAME_COLOR);
    for rank in 0..8 {
        for file in 0..8 {
            let light = (rank + file) % 2 == 1;
            let color = if light { LIGHT_SQUARE } else { DARK_SQUARE };
            push_quad(&mut mesh, 3.5 - file as f32, rank as f32 - 3.5, 0.0, 0.5, color);
        }
    }
    mesh
}

pub fn build_highlight_mesh() -> Mesh {
    let mut mesh = Mesh::new();
    push_quad(&mut mesh, 0.0, 0.0, 0.0, 0.5, [1.0, 1.0, 1.0]);
    mesh
}