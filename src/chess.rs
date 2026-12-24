#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Empty,

    WhitePawn,
    WhiteBishop,
    WhiteKnight,
    WhiteRook,
    WhiteQueen,
    WhiteKing,

    BlackPawn,
    BlackBishop,
    BlackKnight,
    BlackRook,
    BlackQueen,
    BlackKing,
}

impl Piece {
    /// FEN-style symbol: uppercase for white, lowercase for black, '.' for empty.
    fn symbol(self) -> char {
        match self {
            Piece::Empty => '.',

            Piece::WhitePawn => 'P',
            Piece::WhiteBishop => 'B',
            Piece::WhiteKnight => 'N',
            Piece::WhiteRook => 'R',
            Piece::WhiteQueen => 'Q',
            Piece::WhiteKing => 'K',

            Piece::BlackPawn => 'p',
            Piece::BlackBishop => 'b',
            Piece::BlackKnight => 'n',
            Piece::BlackRook => 'r',
            Piece::BlackQueen => 'q',
            Piece::BlackKing => 'k',
        }
    }

    /// Which side owns this piece, None for an empty square.
    fn color(self) -> Option<Turn> {
        match self {
            Piece::Empty => None,

            Piece::WhitePawn
            | Piece::WhiteBishop
            | Piece::WhiteKnight
            | Piece::WhiteRook
            | Piece::WhiteQueen
            | Piece::WhiteKing => Some(Turn::White),

            Piece::BlackPawn
            | Piece::BlackBishop
            | Piece::BlackKnight
            | Piece::BlackRook
            | Piece::BlackQueen
            | Piece::BlackKing => Some(Turn::Black),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    White,
    Black,
}

impl Turn {
    pub fn opposite(self) -> Turn {
        match self {
            Turn::White => Turn::Black,
            Turn::Black => Turn::White,
        }
    }
}

// (row, col) offsets
const ROOK_DIRS: [(i8, i8); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const BISHOP_DIRS: [(i8, i8); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
const ALL_DIRS: [(i8, i8); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];
const KNIGHT_STEPS: [(i8, i8); 8] = [
    (2, 1),
    (2, -1),
    (-2, 1),
    (-2, -1),
    (1, 2),
    (1, -2),
    (-1, 2),
    (-1, -2),
];

#[derive(Debug)]
pub enum BoardError {
    InvalidLocation(u8, u8),
    IllegalMove,
}

// might be fun to ensure the board state is cache aligned because it perfectly fits
// in a line, later problem
pub struct Board {
    state: [Piece; 64],

    turn: Turn,
}

impl Board {
    fn insert(&mut self, row: u8, col: u8, piece: Piece) -> Result<(), BoardError> {
        if row >= 8 || col >= 8 {
            return Err(BoardError::InvalidLocation(row, col));
        }

        self.state[row as usize * 8 + col as usize] = piece;

        Ok(())
    }

    pub fn new() -> Result<Self, BoardError> {
        let mut board = Self {
            state: [Piece::Empty; 64],
            turn: Turn::White,
        };

        for i in 0..8 {
            board.insert(1, i, Piece::WhitePawn)?;
            board.insert(6, i, Piece::BlackPawn)?;
        }

        board.insert(0, 0, Piece::WhiteRook)?;
        board.insert(0, 7, Piece::WhiteRook)?;
        board.insert(7, 0, Piece::BlackRook)?;
        board.insert(7, 7, Piece::BlackRook)?;

        board.insert(0, 1, Piece::WhiteKnight)?;
        board.insert(0, 6, Piece::WhiteKnight)?;
        board.insert(7, 1, Piece::BlackKnight)?;
        board.insert(7, 6, Piece::BlackKnight)?;

        board.insert(0, 2, Piece::WhiteBishop)?;
        board.insert(0, 5, Piece::WhiteBishop)?;
        board.insert(7, 2, Piece::BlackBishop)?;
        board.insert(7, 5, Piece::BlackBishop)?;

        board.insert(0, 3, Piece::WhiteQueen)?;
        board.insert(7, 3, Piece::BlackQueen)?;

        board.insert(0, 4, Piece::WhiteKing)?;
        board.insert(7, 4, Piece::BlackKing)?;

        Ok(board)
    }

    fn piece_at(&self, row: u8, col: u8) -> Result<Piece, BoardError> {
        if row >= 8 || col >= 8 {
            Err(BoardError::InvalidLocation(row, col))
        } else {
            Ok(self.state[row as usize * 8 + col as usize])
        }
    }

    pub fn make_move(&mut self, move_played: Move) -> Result<(), BoardError> {
        let (from_row, from_col) = move_played.from;
        let (to_row, to_col) = move_played.to;

        self.insert(from_row, from_col, Piece::Empty)?;
        self.insert(to_row, to_col, move_played.piece_moved)?;

        self.turn = self.turn.opposite();

        Ok(())
    }

    pub fn undo_move(&mut self, move_played: Move) -> Result<(), BoardError> {
        let (from_row, from_col) = move_played.from;
        let (to_row, to_col) = move_played.to;

        self.insert(from_row, from_col, move_played.piece_moved)?;

        let piece_replaced = move_played.piece_taken.unwrap_or(Piece::Empty);

        self.insert(to_row, to_col, piece_replaced)?;

        self.turn = self.turn.opposite();

        Ok(())
    }

    fn get(&self, row: i8, col: i8) -> Option<Piece> {
        if (0..8).contains(&row) && (0..8).contains(&col) {
            Some(self.state[row as usize * 8 + col as usize])
        } else {
            None
        }
    }

    pub fn possible_moves(&self) -> Vec<Move> {
        let mut moves = Vec::new();

        for row in 0..8i8 {
            for col in 0..8i8 {
                let piece = self.state[row as usize * 8 + col as usize];
                if piece.color() != Some(self.turn) {
                    continue;
                }

                match piece {
                    Piece::Empty => {}
                    Piece::WhitePawn | Piece::BlackPawn => {
                        self.pawn_moves(row, col, piece, &mut moves)
                    }
                    Piece::WhiteKnight | Piece::BlackKnight => {
                        self.step_moves(row, col, piece, &KNIGHT_STEPS, &mut moves)
                    }
                    Piece::WhiteKing | Piece::BlackKing => {
                        self.step_moves(row, col, piece, &ALL_DIRS, &mut moves)
                    }
                    Piece::WhiteBishop | Piece::BlackBishop => {
                        self.slide_moves(row, col, piece, &BISHOP_DIRS, &mut moves)
                    }
                    Piece::WhiteRook | Piece::BlackRook => {
                        self.slide_moves(row, col, piece, &ROOK_DIRS, &mut moves)
                    }
                    Piece::WhiteQueen | Piece::BlackQueen => {
                        self.slide_moves(row, col, piece, &ALL_DIRS, &mut moves)
                    }
                }
            }
        }

        moves
    }

    fn pawn_moves(&self, row: i8, col: i8, piece: Piece, moves: &mut Vec<Move>) {
        let (dir, start_row) = match piece {
            Piece::WhitePawn => (1, 1),
            _ => (-1, 6),
        };

        if self.get(row + dir, col) == Some(Piece::Empty) {
            moves.push(Move::new(piece, (row, col), (row + dir, col), Piece::Empty));

            if row == start_row && self.get(row + 2 * dir, col) == Some(Piece::Empty) {
                moves.push(Move::new(
                    piece,
                    (row, col),
                    (row + 2 * dir, col),
                    Piece::Empty,
                ));
            }
        }

        for dc in [-1, 1] {
            if let Some(target) = self.get(row + dir, col + dc) {
                if target != Piece::Empty && target.color() != piece.color() {
                    moves.push(Move::new(piece, (row, col), (row + dir, col + dc), target));
                }
            }
        }
    }

    fn step_moves(
        &self,
        row: i8,
        col: i8,
        piece: Piece,
        steps: &[(i8, i8)],
        moves: &mut Vec<Move>,
    ) {
        for &(dr, dc) in steps {
            if let Some(target) = self.get(row + dr, col + dc) {
                if target.color() != piece.color() {
                    moves.push(Move::new(piece, (row, col), (row + dr, col + dc), target));
                }
            }
        }
    }

    fn slide_moves(
        &self,
        row: i8,
        col: i8,
        piece: Piece,
        dirs: &[(i8, i8)],
        moves: &mut Vec<Move>,
    ) {
        for &(dr, dc) in dirs {
            let (mut r, mut c) = (row + dr, col + dc);

            while let Some(target) = self.get(r, c) {
                if target.color() == piece.color() {
                    break;
                }

                moves.push(Move::new(piece, (row, col), (r, c), target));

                if target != Piece::Empty {
                    break;
                }

                r += dr;
                c += dc;
            }
        }
    }

    fn is_square_attacked(&self, row: i8, col: i8, by: Turn) -> bool {
        let (pawn, knight, bishop, rook, queen, king) = match by {
            Turn::White => (
                Piece::WhitePawn,
                Piece::WhiteKnight,
                Piece::WhiteBishop,
                Piece::WhiteRook,
                Piece::WhiteQueen,
                Piece::WhiteKing,
            ),
            Turn::Black => (
                Piece::BlackPawn,
                Piece::BlackKnight,
                Piece::BlackBishop,
                Piece::BlackRook,
                Piece::BlackQueen,
                Piece::BlackKing,
            ),
        };

        let pawn_row = match by {
            Turn::White => row - 1,
            Turn::Black => row + 1,
        };
        if [-1, 1]
            .iter()
            .any(|dc| self.get(pawn_row, col + dc) == Some(pawn))
        {
            return true;
        }

        if KNIGHT_STEPS
            .iter()
            .any(|&(dr, dc)| self.get(row + dr, col + dc) == Some(knight))
        {
            return true;
        }

        if ALL_DIRS
            .iter()
            .any(|&(dr, dc)| self.get(row + dr, col + dc) == Some(king))
        {
            return true;
        }

        let hit_by_slider = |dirs: &[(i8, i8)], slider: Piece| {
            dirs.iter().any(|&(dr, dc)| {
                let first = self.first_piece_along(row, col, dr, dc);
                first == slider || first == queen
            })
        };

        hit_by_slider(&ROOK_DIRS, rook) || hit_by_slider(&BISHOP_DIRS, bishop)
    }

    fn first_piece_along(&self, row: i8, col: i8, dr: i8, dc: i8) -> Piece {
        let (mut r, mut c) = (row + dr, col + dc);

        while let Some(piece) = self.get(r, c) {
            if piece != Piece::Empty {
                return piece;
            }
            r += dr;
            c += dc;
        }

        Piece::Empty
    }

    pub fn in_check(&self, side: Turn) -> bool {
        let king = match side {
            Turn::White => Piece::WhiteKing,
            Turn::Black => Piece::BlackKing,
        };

        match self.state.iter().position(|&piece| piece == king) {
            Some(index) => {
                self.is_square_attacked((index / 8) as i8, (index % 8) as i8, side.opposite())
            }
            None => false,
        }
    }

    fn leaves_king_safe(&mut self, mv: Move) -> bool {
        let mover = self.turn;

        self.make_move(mv).expect("generated move is on the board");
        let safe = !self.in_check(mover);
        self.undo_move(mv).expect("generated move is on the board");

        safe
    }

    pub fn legal_moves(&mut self) -> Vec<Move> {
        let mut moves = self.possible_moves();
        moves.retain(|&mv| self.leaves_king_safe(mv));
        moves
    }

    pub fn is_checkmate(&mut self) -> bool {
        self.in_check(self.turn) && self.legal_moves().is_empty()
    }

    pub fn is_stalemate(&mut self) -> bool {
        !self.in_check(self.turn) && self.legal_moves().is_empty()
    }

    pub fn play_move(&mut self, from: (u8, u8), to: (u8, u8)) -> Result<Move, BoardError> {
        let mv = self
            .legal_moves()
            .into_iter()
            .find(|mv| mv.from == from && mv.to == to)
            .ok_or(BoardError::IllegalMove)?;

        self.make_move(mv)?;

        Ok(mv)
    }
}

impl std::fmt::Display for Board {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for row in (0..8).rev() {
            write!(f, "{} ", row + 1)?;
            for col in 0..8 {
                write!(f, " {}", self.state[row * 8 + col].symbol())?;
            }
            writeln!(f)?;
        }
        writeln!(f, "   a b c d e f g h")?;

        let turn = match self.turn {
            Turn::White => "white",
            Turn::Black => "black",
        };
        return write!(f, "{} to move", turn);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub piece_moved: Piece,
    pub from: (u8, u8),
    pub to: (u8, u8),
    pub piece_taken: Option<Piece>,
}

impl Move {
    /// Builds a move from generator coordinates, which are already known to
    /// be on the board. `target` is whatever sits on the destination square.
    fn new(piece_moved: Piece, from: (i8, i8), to: (i8, i8), target: Piece) -> Self {
        Self {
            piece_moved,
            from: (from.0 as u8, from.1 as u8),
            to: (to.0 as u8, to.1 as u8),
            piece_taken: match target {
                Piece::Empty => None,
                piece => Some(piece),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_board(turn: Turn) -> Board {
        Board {
            state: [Piece::Empty; 64],
            turn,
        }
    }

    /// "e2e4" -> ((1, 4), (3, 4))
    fn play(board: &mut Board, mv: &str) {
        let b = mv.as_bytes();
        let from = (b[1] - b'1', b[0] - b'a');
        let to = (b[3] - b'1', b[2] - b'a');
        board.play_move(from, to).unwrap();
    }

    fn perft(board: &mut Board, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }

        let mut nodes = 0;
        for mv in board.legal_moves() {
            board.make_move(mv).unwrap();
            nodes += perft(board, depth - 1);
            board.undo_move(mv).unwrap();
        }
        nodes
    }

    #[test]
    fn perft_from_start() {
        let mut board = Board::new().unwrap();
        assert_eq!(perft(&mut board, 1), 20);
        assert_eq!(perft(&mut board, 2), 400);
        assert_eq!(perft(&mut board, 3), 8_902);
        assert_eq!(perft(&mut board, 4), 197_281);
    }

    #[test]
    fn start_position_is_quiet() {
        let mut board = Board::new().unwrap();
        assert!(!board.in_check(Turn::White));
        assert!(!board.in_check(Turn::Black));
        assert!(!board.is_checkmate());
        assert!(!board.is_stalemate());
    }

    #[test]
    fn fools_mate() {
        let mut board = Board::new().unwrap();
        for mv in ["f2f3", "e7e5", "g2g4", "d8h4"] {
            assert!(!board.is_checkmate());
            play(&mut board, mv);
        }

        assert!(board.in_check(Turn::White));
        assert!(board.is_checkmate());
        assert!(!board.is_stalemate());
    }

    #[test]
    fn pinned_piece_stays_on_the_pin_line() {
        let mut board = empty_board(Turn::White);
        board.insert(0, 4, Piece::WhiteKing).unwrap();
        board.insert(1, 4, Piece::WhiteRook).unwrap();
        board.insert(7, 4, Piece::BlackRook).unwrap();
        board.insert(7, 0, Piece::BlackKing).unwrap();

        let moves = board.legal_moves();
        let rook_moves: Vec<_> = moves
            .iter()
            .filter(|mv| mv.piece_moved == Piece::WhiteRook)
            .collect();

        // e3..e8, including the capture on e8
        assert_eq!(rook_moves.len(), 6);
        assert!(rook_moves.iter().all(|mv| mv.to.1 == 4));
        // king: d1, f1, d2, f2
        assert_eq!(moves.len(), 10);
    }

    #[test]
    fn stalemate() {
        let mut board = empty_board(Turn::Black);
        board.insert(7, 0, Piece::BlackKing).unwrap();
        board.insert(5, 1, Piece::WhiteQueen).unwrap();
        board.insert(0, 2, Piece::WhiteKing).unwrap();

        assert!(board.is_stalemate());
        assert!(!board.is_checkmate());
    }

    #[test]
    fn illegal_moves_are_rejected_and_leave_the_board_alone() {
        let mut board = Board::new().unwrap();
        let before = board.to_string();

        // rook through its own pawn, and moving the opponent's piece
        assert!(board.play_move((0, 0), (3, 0)).is_err());
        assert!(board.play_move((6, 4), (4, 4)).is_err());
        assert!(board.play_move((0, 9), (1, 1)).is_err());

        assert_eq!(board.to_string(), before);
    }

    #[test]
    fn undo_restores_capture_and_turn() {
        let mut board = Board::new().unwrap();
        for mv in ["e2e4", "d7d5"] {
            play(&mut board, mv);
        }
        let before = board.to_string();

        let capture = board.play_move((3, 4), (4, 3)).unwrap();
        assert_eq!(capture.piece_taken, Some(Piece::BlackPawn));
        board.undo_move(capture).unwrap();

        assert_eq!(board.to_string(), before);
    }
}
