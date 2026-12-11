use chess::{Board, BoardStatus, ChessMove, Color, MoveGen, Piece, Square};
use rand::seq::IndexedRandom;

pub const MATERIAL: [i32; 6] = [100, 320, 330, 500, 900, 0];

const PAWN_PST: [i32; 64] = [
    0, 0, 0, 0, 0, 0, 0, 0, 5, 10, 10, -20, -20, 10, 10, 5, 5, -5, -10, 0, 0, -10, -5, 5, 0, 0, 0,
    20, 20, 0, 0, 0, 5, 5, 10, 25, 25, 10, 5, 5, 10, 10, 20, 30, 30, 20, 10, 10, 50, 50, 50, 50,
    50, 50, 50, 50, 0, 0, 0, 0, 0, 0, 0, 0,
];
const KNIGHT_PST: [i32; 64] = [
    -50, -40, -30, -30, -30, -30, -40, -50, -40, -20, 0, 0, 0, 0, -20, -40, -30, 0, 10, 15, 15,
    10, 0, -30, -30, 5, 15, 20, 20, 15, 5, -30, -30, 0, 15, 20, 20, 15, 0, -30, -30, 5, 10, 15,
    15, 10, 5, -30, -40, -20, 0, 5, 5, 0, -20, -40, -50, -40, -30, -30, -30, -30, -40, -50,
];
const BISHOP_PST: [i32; 64] = [
    -20, -10, -10, -10, -10, -10, -10, -20, -10, 0, 0, 0, 0, 0, 0, -10, -10, 0, 5, 10, 10, 5, 0,
    -10, -10, 5, 5, 10, 10, 5, 5, -10, -10, 0, 10, 10, 10, 10, 0, -10, -10, 10, 10, 10, 10, 10,
    10, -10, -10, 5, 0, 0, 0, 0, 5, -10, -20, -10, -10, -10, -10, -10, -10, -20,
];
const ROOK_PST: [i32; 64] = [
    0, 0, 0, 0, 0, 0, 0, 0, 5, 10, 10, 10, 10, 10, 10, 5, -5, 0, 0, 0, 0, 0, 0, -5, -5, 0, 0, 0,
    0, 0, 0, -5, -5, 0, 0, 0, 0, 0, 0, -5, -5, 0, 0, 0, 0, 0, 0, -5, -5, 0, 0, 0, 0, 0, 0, -5, 0,
    0, 0, 5, 5, 0, 0, 0,
];
const QUEEN_PST: [i32; 64] = [0; 64];
const KING_PST: [i32; 64] = [
    20, 30, 10, 0, 0, 10, 30, 20, 20, 20, 0, 0, 0, 0, 20, 20, -10, -20, -20, -20, -20, -20, -20,
    -10, -20, -30, -30, -40, -40, -30, -30, -20, -30, -30, -30, -40, -40, -30, -30, -30, -30,
    -30, -30, -40, -40, -30, -30, -30, -30, -30, -30, -40, -40, -30, -30, -30, -30, -30, -30,
    -40, -40, -30, -30, -30,
];

fn pst_for(piece: Piece) -> Option<&'static [i32; 64]> {
    match piece {
        Piece::Pawn => Some(&PAWN_PST),
        Piece::Knight => Some(&KNIGHT_PST),
        Piece::Bishop => Some(&BISHOP_PST),
        Piece::Rook => Some(&ROOK_PST),
        Piece::Queen => Some(&QUEEN_PST),
        Piece::King => Some(&KING_PST),
    }
}

pub fn evaluate(board: &Board) -> i32 {
    let mut score = 0i32;
    for idx in 0..64usize {
        let rank = idx / 8;
        let file = idx % 8;
        let sq = Square::make_square(
            chess::Rank::from_index(rank),
            chess::File::from_index(file),
        );
        let Some(piece) = board.piece_on(sq) else { continue };
        let Some(color) = board.color_on(sq) else { continue };
        let pst_idx = if color == Color::White {
            idx
        } else {
            (7 - rank) * 8 + file
        };
        let value = MATERIAL[piece.to_index()]
            + pst_for(piece).map(|t| t[pst_idx]).unwrap_or(0);
        score = if color == Color::White {
            score + value
        } else {
            score - value
        };
    }
    score
}

fn ordered_moves(board: &Board) -> Vec<ChessMove> {
    let mut moves: Vec<ChessMove> = MoveGen::new_legal(board).collect();
    moves.sort_by(|a, b| {
        let ca = board.piece_on(b.get_dest()).is_some();
        let cb = board.piece_on(a.get_dest()).is_some();
        cb.cmp(&ca)
    });
    moves
}

fn negamax(board: &Board, depth: i32, mut alpha: i32, beta: i32) -> (i32, Option<ChessMove>) {
    let moves = ordered_moves(board);
    if moves.is_empty() {
        return match board.status() {
            BoardStatus::Checkmate => (-30000 + depth, None),
            _ => (0, None),
        };
    }
    if depth <= 0 {
        return (evaluate(board), None);
    }
    let mut best = (i32::MIN + 1, None);
    for m in moves {
        let next = board.make_move_new(m);
        let (s, _) = negamax(&next, depth - 1, -beta, -alpha);
        let s = -s;
        if s > best.0 {
            best = (s, Some(m));
        }
        if s > alpha {
            alpha = s;
        }
        if alpha >= beta {
            break;
        }
    }
    best
}

pub fn best_move(board: &Board, depth: i32) -> Option<ChessMove> {
    negamax(board, depth, i32::MIN + 1, i32::MAX).1
}

pub fn best_move_varied(board: &Board, depth: i32, rng: &mut impl rand::Rng) -> Option<ChessMove> {
    let moves = ordered_moves(board);
    if moves.is_empty() {
        return None;
    }
    let mut scored: Vec<(i32, ChessMove)> = Vec::with_capacity(moves.len());
    for m in moves.iter().cloned() {
        let next = board.make_move_new(m);
        let (s, _) = negamax(&next, depth - 1, i32::MIN + 1, i32::MAX);
        scored.push((-s, m));
    }
    let best = scored.iter().map(|(s, _)| *s).max().unwrap_or(0);
    let candidates: Vec<ChessMove> = scored
        .into_iter()
        .filter(|(s, _)| best - s <= 15)
        .map(|(_, m)| m)
        .collect();
    candidates.choose(rng).cloned().or_else(|| Some(moves[0]))
}

pub fn depth_for_difficulty(difficulty: u8) -> i32 {
    match difficulty {
        0 => 1,
        1 => 2,
        _ => 3,
    }
}

#[allow(dead_code)]
fn _piece_ref(p: Piece) -> usize {
    p.to_index()
}