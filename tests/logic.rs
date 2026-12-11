use chess::{Color, Game, GameResult, Piece, Square, Rank, File};
use chess3d::game::{
    game_from_moves, move_from_dto, move_to_dto, scenario_game, status_line, MIDGAME_MOVES,
    MATE_MOVES,
};

fn sq(file: usize, rank: usize) -> Square {
    Square::make_square(Rank::from_index(rank), File::from_index(file))
}

fn grid(board: &chess::Board) -> Vec<Option<(Piece, Color)>> {
    (0..64usize)
        .map(|i| {
            let s = sq(i % 8, i / 8);
            board.piece_on(s).map(|p| (p, board.color_on(s).expect("color")))
        })
        .collect()
}

#[test]
fn start_scenario_is_initial_position() {
    let game = scenario_game("start").expect("start scenario");
    let board = game.current_position();
    assert_eq!(board.side_to_move(), Color::White);
    let pieces = grid(&board);
    assert_eq!(pieces.iter().filter(|p| p.is_some()).count(), 32);
    assert_eq!(pieces[0 * 8 + 4], Some((Piece::King, Color::White)));
    assert_eq!(pieces[7 * 8 + 4], Some((Piece::King, Color::Black)));
    assert_eq!(pieces[0 * 8 + 0], Some((Piece::Rook, Color::White)));
    assert_eq!(pieces[3 * 8 + 3], None);
}

#[test]
fn midgame_scenario_applies_five_moves() {
    let game = scenario_game("midgame").expect("midgame scenario");
    let board = game.current_position();
    assert_eq!(board.side_to_move(), Color::Black);
    let pieces = grid(&board);
    assert_eq!(pieces[3 * 8 + 2], Some((Piece::Bishop, Color::White)));
    assert_eq!(pieces[2 * 8 + 5], Some((Piece::Knight, Color::White)));
    assert_eq!(pieces[3 * 8 + 4], Some((Piece::Pawn, Color::White)));
    assert_eq!(pieces[5 * 8 + 2], Some((Piece::Knight, Color::Black)));
    assert_eq!(pieces[4 * 8 + 4], Some((Piece::Pawn, Color::Black)));
    assert_eq!(pieces[6 * 8 + 4], None);
}

#[test]
fn mate_scenario_ends_with_white_checkmate() {
    let game = scenario_game("mate").expect("mate scenario");
    assert_eq!(game.result(), Some(GameResult::WhiteCheckmates));
    let line = status_line(&game);
    assert!(line.contains("Schachmatt"), "{line}");
}

#[test]
fn illegal_move_is_rejected() {
    let mut game = Game::new();
    let before = grid(&game.current_position());
    let bad = chess::ChessMove::new(sq(4, 1), sq(4, 4), None);
    assert!(!game.make_move(bad));
    assert_eq!(&grid(&game.current_position()), &before);
}

#[test]
fn move_dto_roundtrip() {
    let game = scenario_game("midgame").expect("midgame");
    let board = game.current_position();
    let m = chess3d::ai::best_move(&board, 1).expect("move");
    let dto = move_to_dto(&m);
    let back = move_from_dto(&dto).expect("dto move");
    assert_eq!(back, m);
}

#[test]
fn game_from_moves_matches_scenario() {
    let mut g = Game::new();
    let dtos: Vec<_> = MIDGAME_MOVES
        .iter()
        .map(|s| {
            let m = chess::ChessMove::from_san(&g.current_position(), s).expect("san");
            g.make_move(m);
            move_to_dto(&m)
        })
        .collect();
    let built = game_from_moves(&dtos).expect("game from moves");
    let scenario = scenario_game("midgame").expect("midgame");
    assert_eq!(grid(&built.current_position()), grid(&scenario.current_position()));

    let mut g = Game::new();
    let mate_dtos: Vec<_> = MATE_MOVES
        .iter()
        .map(|s| {
            let m = chess::ChessMove::from_san(&g.current_position(), s).expect("san");
            g.make_move(m);
            move_to_dto(&m)
        })
        .collect();
    let mate = game_from_moves(&mate_dtos).expect("mate game");
    assert_eq!(mate.result(), Some(GameResult::WhiteCheckmates));
}