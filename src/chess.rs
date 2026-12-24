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
    pub fn symbol(self) -> char {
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
    pub fn color(self) -> Option<Turn> {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CastlingRights {
    pub white_kingside: bool,
    pub white_queenside: bool,
    pub black_kingside: bool,
    pub black_queenside: bool,
}

impl CastlingRights {
    pub const ALL: Self = Self {
        white_kingside: true,
        white_queenside: true,
        black_kingside: true,
        black_queenside: true,
    };

    pub const NONE: Self = Self {
        white_kingside: false,
        white_queenside: false,
        black_kingside: false,
        black_queenside: false,
    };

    fn revoke_for_square(&mut self, square: (u8, u8)) {
        match square {
            (0, 4) => {
                self.white_kingside = false;
                self.white_queenside = false;
            }
            (0, 0) => self.white_queenside = false,
            (0, 7) => self.white_kingside = false,
            (7, 4) => {
                self.black_kingside = false;
                self.black_queenside = false;
            }
            (7, 0) => self.black_queenside = false,
            (7, 7) => self.black_kingside = false,
            _ => {}
        }
    }
}

fn castle_rook_cols(king_to_col: u8) -> (u8, u8) {
    if king_to_col == 6 { (7, 5) } else { (0, 3) }
}

// might be fun to ensure the board state is cache aligned because it perfectly fits
// in a line, later problem
pub struct Board {
    state: [Piece; 64],

    turn: Turn,
    castling: CastlingRights,
    en_passant: Option<(u8, u8)>,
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
            castling: CastlingRights::ALL,
            en_passant: None,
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

    pub fn turn(&self) -> Turn {
        self.turn
    }

    pub fn pieces(&self) -> impl Iterator<Item = (u8, u8, Piece)> + '_ {
        self.state
            .iter()
            .enumerate()
            .filter(|(_, piece)| **piece != Piece::Empty)
            .map(|(index, piece)| ((index / 8) as u8, (index % 8) as u8, *piece))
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

        let piece_placed = match move_played.kind {
            MoveKind::Promotion(piece) => piece,
            _ => move_played.piece_moved,
        };

        self.insert(from_row, from_col, Piece::Empty)?;
        self.insert(to_row, to_col, piece_placed)?;

        match move_played.kind {
            MoveKind::EnPassant => self.insert(from_row, to_col, Piece::Empty)?,
            MoveKind::Castle => {
                let (rook_from, rook_to) = castle_rook_cols(to_col);
                let rook = self.piece_at(to_row, rook_from)?;
                self.insert(to_row, rook_from, Piece::Empty)?;
                self.insert(to_row, rook_to, rook)?;
            }
            _ => {}
        }

        let is_pawn = matches!(move_played.piece_moved, Piece::WhitePawn | Piece::BlackPawn);
        self.en_passant = if is_pawn && from_row.abs_diff(to_row) == 2 {
            Some(((from_row + to_row) / 2, from_col))
        } else {
            None
        };

        self.castling.revoke_for_square(move_played.from);
        self.castling.revoke_for_square(move_played.to);

        self.turn = self.turn.opposite();

        Ok(())
    }

    pub fn undo_move(&mut self, move_played: Move) -> Result<(), BoardError> {
        let (from_row, from_col) = move_played.from;
        let (to_row, to_col) = move_played.to;

        self.insert(from_row, from_col, move_played.piece_moved)?;

        let piece_replaced = move_played.piece_taken.unwrap_or(Piece::Empty);

        match move_played.kind {
            MoveKind::EnPassant => {
                self.insert(to_row, to_col, Piece::Empty)?;
                self.insert(from_row, to_col, piece_replaced)?;
            }
            MoveKind::Castle => {
                let (rook_from, rook_to) = castle_rook_cols(to_col);
                let rook = self.piece_at(to_row, rook_to)?;
                self.insert(to_row, to_col, Piece::Empty)?;
                self.insert(to_row, rook_to, Piece::Empty)?;
                self.insert(to_row, rook_from, rook)?;
            }
            _ => self.insert(to_row, to_col, piece_replaced)?,
        }

        self.castling = move_played.prev_castling;
        self.en_passant = move_played.prev_en_passant;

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
                        self.step_moves(row, col, piece, &ALL_DIRS, &mut moves);
                        self.castle_moves(row, col, piece, &mut moves);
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
        let (dir, start_row, promotion_row, enemy_pawn, promotions) = match piece {
            Piece::WhitePawn => (
                1,
                1,
                7,
                Piece::BlackPawn,
                [
                    Piece::WhiteQueen,
                    Piece::WhiteRook,
                    Piece::WhiteBishop,
                    Piece::WhiteKnight,
                ],
            ),
            _ => (
                -1,
                6,
                0,
                Piece::WhitePawn,
                [
                    Piece::BlackQueen,
                    Piece::BlackRook,
                    Piece::BlackBishop,
                    Piece::BlackKnight,
                ],
            ),
        };

        let from = (row, col);
        let mut push = |to: (i8, i8), target: Piece, kind: MoveKind| {
            if to.0 == promotion_row {
                for promoted in promotions {
                    moves.push(self.new_move(
                        piece,
                        from,
                        to,
                        target,
                        MoveKind::Promotion(promoted),
                    ));
                }
            } else {
                moves.push(self.new_move(piece, from, to, target, kind));
            }
        };

        if self.get(row + dir, col) == Some(Piece::Empty) {
            push((row + dir, col), Piece::Empty, MoveKind::Normal);

            if row == start_row && self.get(row + 2 * dir, col) == Some(Piece::Empty) {
                push((row + 2 * dir, col), Piece::Empty, MoveKind::Normal);
            }
        }

        for dc in [-1, 1] {
            let to = (row + dir, col + dc);

            if let Some(target) = self.get(to.0, to.1) {
                if target != Piece::Empty && target.color() != piece.color() {
                    push(to, target, MoveKind::Normal);
                } else if self.en_passant == Some((to.0 as u8, to.1 as u8)) {
                    push(to, enemy_pawn, MoveKind::EnPassant);
                }
            }
        }
    }

    fn castle_moves(&self, row: i8, col: i8, king: Piece, moves: &mut Vec<Move>) {
        let (home_row, rook, kingside, queenside) = match king {
            Piece::WhiteKing => (
                0,
                Piece::WhiteRook,
                self.castling.white_kingside,
                self.castling.white_queenside,
            ),
            _ => (
                7,
                Piece::BlackRook,
                self.castling.black_kingside,
                self.castling.black_queenside,
            ),
        };

        if row != home_row || col != 4 {
            return;
        }

        let enemy = self.turn.opposite();
        if self.is_square_attacked(row, col, enemy) {
            return;
        }

        let empty = |cols: &[i8]| cols.iter().all(|&c| self.get(row, c) == Some(Piece::Empty));
        let safe = |cols: &[i8]| {
            cols.iter()
                .all(|&c| !self.is_square_attacked(row, c, enemy))
        };

        if kingside && self.get(row, 7) == Some(rook) && empty(&[5, 6]) && safe(&[5, 6]) {
            moves.push(self.new_move(king, (row, col), (row, 6), Piece::Empty, MoveKind::Castle));
        }

        if queenside && self.get(row, 0) == Some(rook) && empty(&[1, 2, 3]) && safe(&[2, 3]) {
            moves.push(self.new_move(king, (row, col), (row, 2), Piece::Empty, MoveKind::Castle));
        }
    }

    fn new_move(
        &self,
        piece_moved: Piece,
        from: (i8, i8),
        to: (i8, i8),
        target: Piece,
        kind: MoveKind,
    ) -> Move {
        Move {
            piece_moved,
            from: (from.0 as u8, from.1 as u8),
            to: (to.0 as u8, to.1 as u8),
            piece_taken: match target {
                Piece::Empty => None,
                piece => Some(piece),
            },
            kind,
            prev_castling: self.castling,
            prev_en_passant: self.en_passant,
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
                    moves.push(self.new_move(
                        piece,
                        (row, col),
                        (row + dr, col + dc),
                        target,
                        MoveKind::Normal,
                    ));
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

                moves.push(self.new_move(piece, (row, col), (r, c), target, MoveKind::Normal));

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

    pub fn play_move(
        &mut self,
        from: (u8, u8),
        to: (u8, u8),
        promotion: Option<Piece>,
    ) -> Result<Move, BoardError> {
        let mv = self
            .legal_moves()
            .into_iter()
            .find(|mv| {
                let promotes_to = match mv.kind {
                    MoveKind::Promotion(piece) => Some(piece),
                    _ => None,
                };
                mv.from == from && mv.to == to && promotes_to == promotion
            })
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
pub enum MoveKind {
    Normal,
    EnPassant,
    Castle,
    Promotion(Piece),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub piece_moved: Piece,
    pub from: (u8, u8),
    pub to: (u8, u8),
    pub piece_taken: Option<Piece>,
    pub kind: MoveKind,
    prev_castling: CastlingRights,
    prev_en_passant: Option<(u8, u8)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_board(turn: Turn) -> Board {
        Board {
            state: [Piece::Empty; 64],
            turn,
            castling: CastlingRights::NONE,
            en_passant: None,
        }
    }

    fn from_fen(fen: &str) -> Board {
        let mut fields = fen.split(' ');
        let mut board = empty_board(Turn::White);

        for (i, rank) in fields.next().unwrap().split('/').enumerate() {
            let row = 7 - i as u8;
            let mut col = 0;

            for ch in rank.chars() {
                if let Some(skip) = ch.to_digit(10) {
                    col += skip as u8;
                    continue;
                }

                let piece = match ch {
                    'P' => Piece::WhitePawn,
                    'B' => Piece::WhiteBishop,
                    'N' => Piece::WhiteKnight,
                    'R' => Piece::WhiteRook,
                    'Q' => Piece::WhiteQueen,
                    'K' => Piece::WhiteKing,
                    'p' => Piece::BlackPawn,
                    'b' => Piece::BlackBishop,
                    'n' => Piece::BlackKnight,
                    'r' => Piece::BlackRook,
                    'q' => Piece::BlackQueen,
                    'k' => Piece::BlackKing,
                    _ => panic!("bad fen piece {ch}"),
                };
                board.insert(row, col, piece).unwrap();
                col += 1;
            }
        }

        if fields.next().unwrap() == "b" {
            board.turn = Turn::Black;
        }

        let rights = fields.next().unwrap();
        board.castling = CastlingRights {
            white_kingside: rights.contains('K'),
            white_queenside: rights.contains('Q'),
            black_kingside: rights.contains('k'),
            black_queenside: rights.contains('q'),
        };

        let en_passant = fields.next().unwrap().as_bytes();
        if en_passant != b"-" {
            board.en_passant = Some((en_passant[1] - b'1', en_passant[0] - b'a'));
        }

        board
    }

    fn snapshot(board: &Board) -> (String, CastlingRights, Option<(u8, u8)>) {
        (board.to_string(), board.castling, board.en_passant)
    }

    fn assert_perft(fen: &str, expected: &[u64]) {
        let mut board = from_fen(fen);
        let before = snapshot(&board);

        for (i, &nodes) in expected.iter().enumerate() {
            assert_eq!(perft(&mut board, i as u32 + 1), nodes, "depth {}", i + 1);
        }

        assert_eq!(snapshot(&board), before);
    }

    /// "e2e4" -> ((1, 4), (3, 4))
    fn play(board: &mut Board, mv: &str) {
        let b = mv.as_bytes();
        let from = (b[1] - b'1', b[0] - b'a');
        let to = (b[3] - b'1', b[2] - b'a');
        board.play_move(from, to, None).unwrap();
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
        assert!(board.play_move((0, 0), (3, 0), None).is_err());
        assert!(board.play_move((6, 4), (4, 4), None).is_err());
        assert!(board.play_move((0, 9), (1, 1), None).is_err());

        assert_eq!(board.to_string(), before);
    }

    #[test]
    fn undo_restores_capture_and_turn() {
        let mut board = Board::new().unwrap();
        for mv in ["e2e4", "d7d5"] {
            play(&mut board, mv);
        }
        let before = board.to_string();

        let capture = board.play_move((3, 4), (4, 3), None).unwrap();
        assert_eq!(capture.piece_taken, Some(Piece::BlackPawn));
        board.undo_move(capture).unwrap();

        assert_eq!(board.to_string(), before);
    }

    #[test]
    fn perft_castling_heavy() {
        assert_perft(
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -",
            &[48, 2_039, 97_862],
        );
    }

    #[test]
    fn perft_en_passant_heavy() {
        assert_perft(
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - -",
            &[14, 191, 2_812, 43_238],
        );
    }

    #[test]
    fn perft_promotion_heavy() {
        assert_perft(
            "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ -",
            &[44, 1_486, 62_379],
        );
        assert_perft("n1n5/PPPk4/8/8/8/8/4Kppp/5N1N b - -", &[24, 496, 9_483]);
    }

    #[test]
    fn castling_moves_the_rook_and_undoes() {
        let mut board = from_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq -");
        let before = snapshot(&board);

        let kingside = board.play_move((0, 4), (0, 6), None).unwrap();
        assert_eq!(board.piece_at(0, 6).unwrap(), Piece::WhiteKing);
        assert_eq!(board.piece_at(0, 5).unwrap(), Piece::WhiteRook);
        assert_eq!(board.piece_at(0, 7).unwrap(), Piece::Empty);
        assert!(!board.castling.white_kingside && !board.castling.white_queenside);
        assert!(board.castling.black_kingside && board.castling.black_queenside);

        let queenside = board.play_move((7, 4), (7, 2), None).unwrap();
        assert_eq!(board.piece_at(7, 2).unwrap(), Piece::BlackKing);
        assert_eq!(board.piece_at(7, 3).unwrap(), Piece::BlackRook);
        assert_eq!(board.piece_at(7, 0).unwrap(), Piece::Empty);

        board.undo_move(queenside).unwrap();
        board.undo_move(kingside).unwrap();
        assert_eq!(snapshot(&board), before);
    }

    #[test]
    fn no_castling_out_of_through_or_into_check() {
        let mut through = from_fen("4k3/8/8/8/8/8/8/R3K2r w Q -");
        assert!(through.in_check(Turn::White));
        assert!(through.play_move((0, 4), (0, 2), None).is_err());

        let mut passing = from_fen("3rkr2/8/8/8/8/8/8/R3K2R w KQ -");
        assert!(passing.play_move((0, 4), (0, 6), None).is_err());
        assert!(passing.play_move((0, 4), (0, 2), None).is_err());

        let mut rook_attacked = from_fen("1r2k3/8/8/8/8/8/8/R3K3 w Q -");
        assert!(rook_attacked.play_move((0, 4), (0, 2), None).is_ok());
    }

    #[test]
    fn moving_or_losing_a_rook_drops_the_right() {
        let mut board = from_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq -");

        play(&mut board, "h1h8");
        assert!(!board.castling.white_kingside);
        assert!(board.castling.white_queenside);
        assert!(!board.castling.black_kingside);
        assert!(board.castling.black_queenside);
    }

    #[test]
    fn en_passant_only_right_after_the_double_push() {
        let mut board = Board::new().unwrap();
        for mv in ["e2e4", "a7a6", "e4e5", "d7d5"] {
            play(&mut board, mv);
        }
        assert_eq!(board.en_passant, Some((5, 3)));
        let before = snapshot(&board);

        let capture = board.play_move((4, 4), (5, 3), None).unwrap();
        assert_eq!(capture.kind, MoveKind::EnPassant);
        assert_eq!(board.piece_at(5, 3).unwrap(), Piece::WhitePawn);
        assert_eq!(board.piece_at(4, 3).unwrap(), Piece::Empty);

        board.undo_move(capture).unwrap();
        assert_eq!(snapshot(&board), before);

        for mv in ["h2h3", "h7h6"] {
            play(&mut board, mv);
        }
        assert!(board.play_move((4, 4), (5, 3), None).is_err());
    }

    #[test]
    fn promotion_needs_a_piece_and_undoes_to_a_pawn() {
        let mut board = from_fen("1r2k3/P7/8/8/8/8/8/4K3 w - -");
        let before = snapshot(&board);

        assert!(board.play_move((6, 0), (7, 0), None).is_err());
        assert!(
            board
                .play_move((6, 0), (7, 0), Some(Piece::BlackQueen))
                .is_err()
        );

        let capture = board
            .play_move((6, 0), (7, 1), Some(Piece::WhiteKnight))
            .unwrap();
        assert_eq!(board.piece_at(7, 1).unwrap(), Piece::WhiteKnight);
        assert_eq!(capture.piece_taken, Some(Piece::BlackRook));

        board.undo_move(capture).unwrap();
        assert_eq!(snapshot(&board), before);
    }
}
