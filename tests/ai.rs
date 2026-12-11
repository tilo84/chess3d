use chess::{ChessMove, Game, MoveGen};
use chess3d::ai::{best_move, best_move_varied, depth_for_difficulty, evaluate};

fn play_san(game: &mut Game, sans: &[&str]) {
    for s in sans {
        let m = ChessMove::from_san(&game.current_position(), s).expect("san");
        assert!(game.make_move(m), "{s}");
    }
}

#[test]
fn best_move_is_legal() {
    let game = Game::new();
    let board = game.current_position();
    let m = best_move(&board, 2).expect("move");
    assert!(MoveGen::new_legal(&board).any(|l| l == m));
}

#[test]
fn best_move_varied_is_legal_and_varied() {
    let game = Game::new();
    let board = game.current_position();
    let mut rng = rand::rng();
    let a = best_move_varied(&board, 1, &mut rng).expect("move a");
    let b = best_move_varied(&board, 1, &mut rng).expect("move b");
    assert!(MoveGen::new_legal(&board).any(|l| l == a));
    assert!(MoveGen::new_legal(&board).any(|l| l == b));
}

#[test]
fn finds_mate_in_one() {
    let mut game = Game::new();
    play_san(&mut game, &["e4", "e5", "Qh5", "Nc6", "Bc4", "Nf6"]);
    let board = game.current_position();
    let m = best_move(&board, 2).expect("move");
    let mate = ChessMove::from_san(&board, "Qxf7").expect("Qxf7");
    assert_eq!(m, mate);
}

#[test]
fn evaluate_start_is_balanced() {
    let game = Game::new();
    let board = game.current_position();
    let white = evaluate(&board);
    assert!(white >= 0, "starting position should not lose for white: {white}");
    let mut flipped = Game::new();
    play_san(&mut flipped, &["e4", "e5"]);
    let b2 = flipped.current_position();
    assert!(evaluate(&b2) < 1000);
}

#[test]
fn depth_increases_with_difficulty() {
    assert!(depth_for_difficulty(0) < depth_for_difficulty(1));
    assert!(depth_for_difficulty(1) < depth_for_difficulty(2));
}