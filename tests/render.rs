use chess::{Square, Rank, File};
use chess3d::board::{
    build_board_mesh, build_highlight_mesh, square_world_center, world_to_square,
    DARK_SQUARE, FRAME_COLOR, LIGHT_SQUARE,
};
use chess3d::math::{mat_identity, mat_mul, mat_translate, look_at_rh, ortho_px};
use chess3d::pieces::{load_piece_library, piece_name};
use chess3d::ui::{button, hit};
use chess::Piece;

#[test]
fn ortho_px_maps_screen_to_clip_space() {
    let m = ortho_px(1280.0, 720.0);
    let px = |x: f32, y: f32| (m[0] * x + m[12], m[5] * y + m[13]);
    let (a, b) = px(0.0, 0.0);
    assert!((a + 1.0).abs() < 1e-6 && (b - 1.0).abs() < 1e-6);
    let (c, d) = px(1280.0, 720.0);
    assert!((c - 1.0).abs() < 1e-6 && (d + 1.0).abs() < 1e-6);
    let (e, f) = px(640.0, 360.0);
    assert!(e.abs() < 1e-6 && f.abs() < 1e-6);
}

#[test]
fn look_at_puts_origin_in_front() {
    let view = look_at_rh([0.0, 0.0, 5.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let z = view[10] * 0.0 + view[14] * 1.0;
    assert!((z + 5.0).abs() < 1e-6, "origin should be at z=-5, got {z}");
}

#[test]
fn mat_mul_identity() {
    let t = mat_translate(1.0, 2.0, 3.0);
    assert_eq!(mat_mul(&mat_identity(), &t), t);
    assert_eq!(mat_mul(&t, &mat_identity()), t);
}

#[test]
fn square_world_roundtrip() {
    for idx in 0..64u32 {
        let sq = Square::make_square(Rank::from_index((idx / 8) as usize), File::from_index((idx % 8) as usize));
        let (x, z) = square_world_center(sq);
        assert!(x.abs() <= 4.0 && z.abs() <= 4.0, "square {sq} out of board");
        let back = world_to_square(x, z).expect("roundtrip");
        assert_eq!(back, sq);
    }
}

#[test]
fn a1_sits_on_queenside_near_white() {
    let sq = Square::make_square(Rank::from_index(0), File::from_index(0));
    let (x, z) = square_world_center(sq);
    // Kamera steht auf Weiss-Seite (-z); Screen-right ist -x.
    // Damit a1 unten links (Dammseite von Weiss) liegt, muss x positiv sein.
    assert!(x > 0.0 && z < 0.0, "a1 at ({x}, {z})");
    assert_eq!(world_to_square(x, z), Some(sq));
}

#[test]
fn board_mesh_has_two_square_colors() {
    let mesh = build_board_mesh();
    assert!(!mesh.vertices.is_empty());
    assert!(!mesh.indices.is_empty());
    assert_eq!(mesh.indices.len() % 3, 0);
    let mut light = 0;
    let mut dark = 0;
    let mut frame = 0;
    for v in &mesh.vertices {
        let c = v.color;
        if (c[0] - LIGHT_SQUARE[0]).abs() < 0.01 {
            light += 1;
        } else if (c[0] - DARK_SQUARE[0]).abs() < 0.01 {
            dark += 1;
        } else if (c[0] - FRAME_COLOR[0]).abs() < 0.01 {
            frame += 1;
        }
    }
    assert!(light > 0 && dark > 0 && frame > 0, "l={light} d={dark} f={frame}");
}

#[test]
fn highlight_mesh_is_a_quad() {
    let mesh = build_highlight_mesh();
    assert!(!mesh.vertices.is_empty());
    assert_eq!(mesh.indices.len() % 3, 0);
}

#[test]
fn piece_library_covers_all_types() {
    let lib = load_piece_library().expect("piece library");
    for (name, mesh) in &lib {
        assert!(!mesh.vertices.is_empty(), "{name} is empty");
        assert!(!mesh.indices.is_empty(), "{name} has no indices");
    }
    assert_eq!(lib.len(), 6);
    let king = Piece::King;
    assert!(lib.contains_key(piece_name(king)));
    assert!(lib.contains_key("pawn"));
}

#[test]
fn button_hit_test() {
    let b = button(7, 10.0, 20.0, 100.0, 40.0, "Test");
    assert!(hit(&b, 50.0, 40.0));
    assert!(!hit(&b, 5.0, 40.0));
    assert!(!hit(&b, 50.0, 10.0));
    assert!(!hit(&b, 200.0, 40.0));
}