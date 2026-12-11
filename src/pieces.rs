use chess::{Color, Piece};
use std::collections::HashMap;

use crate::assets;
use crate::mesh::Mesh;

pub const WHITE_TINT: [f32; 3] = [0.93, 0.89, 0.82];
pub const BLACK_TINT: [f32; 3] = [0.23, 0.18, 0.15];

pub fn piece_name(piece: Piece) -> &'static str {
    match piece {
        Piece::Pawn => "pawn",
        Piece::Knight => "knight",
        Piece::Bishop => "bishop",
        Piece::Rook => "rook",
        Piece::Queen => "queen",
        Piece::King => "king",
    }
}

pub fn tint_for(color: Color) -> [f32; 3] {
    match color {
        Color::White => WHITE_TINT,
        Color::Black => BLACK_TINT,
    }
}

pub fn load_piece_library() -> Result<HashMap<String, Mesh>, String> {
    let defs: [(&str, &[u8]); 6] = [
        ("pawn", include_bytes!("../assets/models/pawn.glb")),
        ("knight", include_bytes!("../assets/models/knight.glb")),
        ("bishop", include_bytes!("../assets/models/bishop.glb")),
        ("rook", include_bytes!("../assets/models/rook.glb")),
        ("queen", include_bytes!("../assets/models/queen.glb")),
        ("king", include_bytes!("../assets/models/king.glb")),
    ];
    let mut out = HashMap::new();
    for (name, bytes) in defs {
        let mesh = assets::load_glb_mesh(bytes, 0.72)?;
        out.insert(name.to_string(), mesh);
    }
    Ok(out)
}