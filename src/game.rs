use chess::{Board, ChessMove, Color, Game, GameResult, MoveGen, Piece, Square};

use crate::net::protocol::MoveDto;

pub fn legal_moves_from(board: &Board, from: Square) -> Vec<ChessMove> {
    MoveGen::new_legal(board)
        .filter(|m| m.get_source() == from)
        .collect()
}

pub fn piece_at(board: &Board, sq: Square) -> Option<(Piece, Color)> {
    let piece = board.piece_on(sq)?;
    let color = board.color_on(sq)?;
    Some((piece, color))
}

pub fn apply_move(game: &mut Game, m: ChessMove) -> bool {
    game.make_move(m)
}

pub fn move_to_dto(m: &ChessMove) -> MoveDto {
    MoveDto {
        from: m.get_source().to_string(),
        to: m.get_dest().to_string(),
        promo: m.get_promotion().map(|p| promotion_char(p).to_string()),
    }
}

pub fn move_from_dto(dto: &MoveDto) -> Option<ChessMove> {
    let from: Square = dto.from.parse().ok()?;
    let to: Square = dto.to.parse().ok()?;
    let promo = dto.promo.as_deref().and_then(promotion_piece);
    Some(ChessMove::new(from, to, promo))
}

fn promotion_char(p: Piece) -> char {
    match p {
        Piece::Queen => 'q',
        Piece::Rook => 'r',
        Piece::Bishop => 'b',
        Piece::Knight => 'n',
        _ => 'q',
    }
}

fn promotion_piece(c: &str) -> Option<Piece> {
    match c {
        "q" => Some(Piece::Queen),
        "r" => Some(Piece::Rook),
        "b" => Some(Piece::Bishop),
        "n" => Some(Piece::Knight),
        _ => None,
    }
}

pub fn game_from_moves(moves: &[MoveDto]) -> Option<Game> {
    let mut game = Game::new();
    for dto in moves {
        let m = move_from_dto(dto)?;
        if !game.make_move(m) {
            return None;
        }
    }
    Some(game)
}

pub fn result_text(result: &GameResult) -> &'static str {
    match result {
        GameResult::WhiteCheckmates => "Schachmatt - Weiss gewinnt",
        GameResult::BlackCheckmates => "Schachmatt - Schwarz gewinnt",
        GameResult::WhiteResigns => "Weiss gibt auf - Schwarz gewinnt",
        GameResult::BlackResigns => "Schwarz gibt auf - Weiss gewinnt",
        GameResult::Stalemate => "Patt - Remis",
        GameResult::DrawAccepted => "Remis - Draw akzeptiert",
        GameResult::DrawDeclared => "Remis - Draw erklaert",
    }
}

pub fn status_line(game: &Game) -> String {
    if let Some(result) = game.result() {
        return result_text(&result).to_string();
    }
    let board = game.current_position();
    let side = if board.side_to_move() == Color::White {
        "Weiss"
    } else {
        "Schwarz"
    };
    if board.checkers().popcnt() > 0 {
        format!("Schach! {side} ist am Zug")
    } else {
        format!("{side} ist am Zug")
    }
}

pub const MIDGAME_MOVES: [&str; 5] = ["e4", "e5", "Nf3", "Nc6", "Bc4"];
pub const MATE_MOVES: [&str; 7] = ["e4", "e5", "Qh5", "Nc6", "Bc4", "Nf6", "Qxf7"];

pub fn scenario_game(scenario: &str) -> Option<Game> {
    let mut game = Game::new();
    let moves: &[&str] = match scenario {
        "start" => &[],
        "midgame" => &MIDGAME_MOVES,
        "mate" => &MATE_MOVES,
        _ => return None,
    };
    for s in moves {
        let m = ChessMove::from_san(&game.current_position(), s).ok()?;
        if !game.make_move(m) {
            return None;
        }
    }
    Some(game)
}