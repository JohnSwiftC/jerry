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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    Repetition,
    FiftyMoves,
    InsufficientMaterial,
}

fn row_or_col_off_board(mv: Move) -> bool {
    [mv.from.0, mv.from.1, mv.to.0, mv.to.1]
        .iter()
        .any(|&coordinate| coordinate >= 8)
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
    halfmove_clock: u32,
    piece_hash: u64,
    earlier_positions: Vec<u64>,
}

const fn random_keys<const N: usize>(mut seed: u64) -> [u64; N] {
    let mut keys = [0; N];
    let mut i = 0;

    while i < N {
        seed = seed.wrapping_add(0x9E3779B97F4A7C15);
        let mut key = seed;
        key = (key ^ (key >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        key = (key ^ (key >> 27)).wrapping_mul(0x94D049BB133111EB);
        keys[i] = key ^ (key >> 31);
        i += 1;
    }

    keys
}

const PIECE_KEYS: [u64; 13 * 64] = random_keys(1);
const CASTLING_KEYS: [u64; 4] = random_keys(2);
const EN_PASSANT_KEYS: [u64; 8] = random_keys(3);
const BLACK_TO_MOVE_KEY: u64 = random_keys::<1>(4)[0];

impl Board {
    fn insert(&mut self, row: u8, col: u8, piece: Piece) -> Result<(), BoardError> {
        if row >= 8 || col >= 8 {
            return Err(BoardError::InvalidLocation(row, col));
        }

        let index = row as usize * 8 + col as usize;
        self.piece_hash ^= PIECE_KEYS[self.state[index] as usize * 64 + index]
            ^ PIECE_KEYS[piece as usize * 64 + index];
        self.state[index] = piece;

        Ok(())
    }

    pub fn new() -> Result<Self, BoardError> {
        let mut board = Self {
            state: [Piece::Empty; 64],
            turn: Turn::White,
            castling: CastlingRights::ALL,
            en_passant: None,
            halfmove_clock: 0,
            piece_hash: 0,
            earlier_positions: Vec::new(),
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

    pub fn from_fen(fen: &str) -> Result<Self, String> {
        let fields: Vec<&str> = fen.split_whitespace().collect();
        if fields.len() < 4 {
            return Err(
                "a position needs pieces, side to move, castling and en passant".to_string(),
            );
        }

        let mut board = Self {
            state: [Piece::Empty; 64],
            turn: Turn::White,
            castling: CastlingRights::NONE,
            en_passant: None,
            halfmove_clock: 0,
            piece_hash: 0,
            earlier_positions: Vec::new(),
        };

        let ranks: Vec<&str> = fields[0].split('/').collect();
        if ranks.len() != 8 {
            return Err(format!("expected 8 ranks, found {}", ranks.len()));
        }

        for (rank_index, rank) in ranks.iter().enumerate() {
            let row = 7 - rank_index as u8;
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
                    _ => return Err(format!("unknown piece {ch}")),
                };

                let is_pawn = matches!(piece, Piece::WhitePawn | Piece::BlackPawn);
                if is_pawn && (row == 0 || row == 7) {
                    return Err("pawns cannot stand on the first or last rank".to_string());
                }

                board
                    .insert(row, col, piece)
                    .map_err(|_| format!("rank {} is too long", row + 1))?;
                col += 1;
            }

            if col != 8 {
                return Err(format!("rank {} does not have 8 squares", row + 1));
            }
        }

        for king in [Piece::WhiteKing, Piece::BlackKing] {
            if board.state.iter().filter(|piece| **piece == king).count() != 1 {
                return Err("each side needs exactly one king".to_string());
            }
        }

        board.turn = match fields[1] {
            "w" => Turn::White,
            "b" => Turn::Black,
            other => return Err(format!("side to move must be w or b, not {other}")),
        };

        if fields[2] != "-" && !fields[2].chars().all(|ch| "KQkq".contains(ch)) {
            return Err(format!("bad castling rights {}", fields[2]));
        }
        board.castling = CastlingRights {
            white_kingside: fields[2].contains('K'),
            white_queenside: fields[2].contains('Q'),
            black_kingside: fields[2].contains('k'),
            black_queenside: fields[2].contains('q'),
        };

        if fields[3] != "-" {
            let square = fields[3].as_bytes();
            let valid = square.len() == 2
                && (b'a'..=b'h').contains(&square[0])
                && (square[1] == b'3' || square[1] == b'6');
            if !valid {
                return Err(format!("bad en passant square {}", fields[3]));
            }
            board.en_passant = Some((square[1] - b'1', square[0] - b'a'));
        }

        if let Some(clock) = fields.get(4) {
            board.halfmove_clock = clock
                .parse()
                .map_err(|_| format!("bad halfmove clock {clock}"))?;
        }

        if board.in_check(board.turn.opposite()) {
            return Err("the side that just moved is still in check".to_string());
        }

        Ok(board)
    }

    pub fn turn(&self) -> Turn {
        self.turn
    }

    pub fn castling(&self) -> CastlingRights {
        self.castling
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

        if row_or_col_off_board(move_played) {
            return Err(BoardError::InvalidLocation(to_row, to_col));
        }
        self.earlier_positions.push(self.hash());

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

        self.halfmove_clock = if is_pawn || move_played.piece_taken.is_some() {
            0
        } else {
            self.halfmove_clock + 1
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
        self.halfmove_clock = move_played.prev_halfmove_clock;
        self.earlier_positions.pop();

        self.turn = self.turn.opposite();

        Ok(())
    }

    fn capturable_en_passant(&self) -> Option<(u8, u8)> {
        let (row, col) = self.en_passant?;
        let (pawn, pawn_row) = match self.turn {
            Turn::White => (Piece::WhitePawn, row as i8 - 1),
            Turn::Black => (Piece::BlackPawn, row as i8 + 1),
        };

        [-1, 1]
            .iter()
            .any(|dc| self.get(pawn_row, col as i8 + dc) == Some(pawn))
            .then_some((row, col))
    }

    pub fn hash(&self) -> u64 {
        let mut hash = self.piece_hash;

        if self.turn == Turn::Black {
            hash ^= BLACK_TO_MOVE_KEY;
        }

        let rights = [
            self.castling.white_kingside,
            self.castling.white_queenside,
            self.castling.black_kingside,
            self.castling.black_queenside,
        ];
        for (held, key) in rights.iter().zip(CASTLING_KEYS) {
            if *held {
                hash ^= key;
            }
        }

        if let Some((_, col)) = self.capturable_en_passant() {
            hash ^= EN_PASSANT_KEYS[col as usize];
        }

        hash
    }

    pub fn make_null_move(&mut self) -> Option<(u8, u8)> {
        self.earlier_positions.push(self.hash());
        self.turn = self.turn.opposite();
        self.en_passant.take()
    }

    pub fn undo_null_move(&mut self, en_passant: Option<(u8, u8)>) {
        self.en_passant = en_passant;
        self.turn = self.turn.opposite();
        self.earlier_positions.pop();
    }

    pub fn repetitions(&self) -> usize {
        let current = self.hash();

        1 + self
            .earlier_positions
            .iter()
            .rev()
            .take(self.halfmove_clock as usize)
            .filter(|earlier| **earlier == current)
            .count()
    }

    pub fn halfmove_clock(&self) -> u32 {
        self.halfmove_clock
    }

    pub fn is_insufficient_material(&self) -> bool {
        let mut minor_pieces = 0;

        for (_, _, piece) in self.pieces() {
            match piece {
                Piece::WhiteKing | Piece::BlackKing => {}
                Piece::WhiteKnight
                | Piece::BlackKnight
                | Piece::WhiteBishop
                | Piece::BlackBishop => minor_pieces += 1,
                _ => return false,
            }
        }

        minor_pieces <= 1
    }

    pub fn draw(&self) -> Option<Draw> {
        if self.repetitions() >= 3 {
            Some(Draw::Repetition)
        } else if self.halfmove_clock >= 100 {
            Some(Draw::FiftyMoves)
        } else if self.is_insufficient_material() {
            Some(Draw::InsufficientMaterial)
        } else {
            None
        }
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
            prev_halfmove_clock: self.halfmove_clock,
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
    prev_halfmove_clock: u32,
}

impl std::fmt::Display for Move {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (row, col) in [self.from, self.to] {
            write!(f, "{}{}", (b'a' + col) as char, row + 1)?;
        }

        match self.kind {
            MoveKind::Promotion(piece) => write!(f, "{}", piece.symbol().to_ascii_lowercase()),
            _ => Ok(()),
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
            castling: CastlingRights::NONE,
            en_passant: None,
            halfmove_clock: 0,
            piece_hash: 0,
            earlier_positions: Vec::new(),
        }
    }

    fn from_fen(fen: &str) -> Board {
        Board::from_fen(fen).unwrap()
    }

    fn snapshot(board: &Board) -> (String, CastlingRights, Option<(u8, u8)>, u32, usize, u64) {
        (
            board.to_string(),
            board.castling,
            board.en_passant,
            board.halfmove_clock,
            board.earlier_positions.len(),
            board.hash(),
        )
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

    #[test]
    fn threefold_repetition() {
        let mut board = Board::new().unwrap();
        assert_eq!(board.repetitions(), 1);

        for mv in ["g1f3", "g8f6", "f3g1", "f6g8"] {
            play(&mut board, mv);
        }
        assert_eq!(board.repetitions(), 2);
        assert_eq!(board.draw(), None);

        for mv in ["g1f3", "g8f6", "f3g1"] {
            play(&mut board, mv);
        }
        let last = board.play_move((5, 5), (7, 6), None).unwrap();
        assert_eq!(board.repetitions(), 3);
        assert_eq!(board.draw(), Some(Draw::Repetition));

        board.undo_move(last).unwrap();
        assert_eq!(board.repetitions(), 2);
        assert_eq!(board.draw(), None);
    }

    #[test]
    fn pawn_moves_and_captures_break_repetition() {
        let mut board = Board::new().unwrap();
        for mv in ["g1f3", "g8f6", "f3g1", "f6g8", "e2e4"] {
            play(&mut board, mv);
        }
        assert_eq!(board.halfmove_clock(), 0);

        for mv in ["g8f6", "g1f3", "f6g8", "f3g1"] {
            play(&mut board, mv);
        }
        assert_eq!(board.halfmove_clock(), 4);
        assert_eq!(board.repetitions(), 2);

        play(&mut board, "g8f6");
        play(&mut board, "e4e5");
        play(&mut board, "f6e4");
        play(&mut board, "d2d3");
        play(&mut board, "e4f2");
        assert_eq!(board.halfmove_clock(), 0);
        assert_eq!(board.repetitions(), 1);
    }

    #[test]
    fn fifty_move_rule() {
        let mut board = from_fen("4k3/8/8/8/8/8/8/R3K3 w - -");
        board.halfmove_clock = 99;
        assert_eq!(board.draw(), None);

        let mv = board.play_move((0, 0), (0, 1), None).unwrap();
        assert_eq!(board.draw(), Some(Draw::FiftyMoves));

        board.undo_move(mv).unwrap();
        assert_eq!(board.halfmove_clock(), 99);
        assert_eq!(board.draw(), None);
    }

    #[test]
    fn insufficient_material() {
        for (fen, insufficient) in [
            ("4k3/8/8/8/8/8/8/4K3 w - -", true),
            ("4k3/8/8/8/8/8/8/4KN2 w - -", true),
            ("4kb2/8/8/8/8/8/8/4K3 w - -", true),
            ("4kb2/8/8/8/8/8/8/4KN2 w - -", false),
            ("4k3/8/8/8/8/8/4P3/4K3 w - -", false),
            ("4k3/8/8/8/8/8/8/R3K3 w - -", false),
        ] {
            let board = from_fen(fen);
            assert_eq!(board.is_insufficient_material(), insufficient, "{fen}");
        }

        assert_eq!(
            from_fen("4k3/8/8/8/8/8/8/4K3 w - -").draw(),
            Some(Draw::InsufficientMaterial)
        );
    }

    fn played(moves: &[&str]) -> Board {
        let mut board = Board::new().unwrap();
        for mv in moves {
            play(&mut board, mv);
        }
        board
    }

    #[test]
    fn hash_depends_on_the_position_not_the_move_order() {
        let one = played(&["g1f3", "g8f6", "b1c3", "b8c6"]);
        let other = played(&["b1c3", "b8c6", "g1f3", "g8f6"]);
        assert_eq!(one.hash(), other.hash());
        assert_ne!(one.hash(), Board::new().unwrap().hash());
    }

    #[test]
    fn hash_sees_turn_castling_and_en_passant() {
        let start = Board::new().unwrap();

        let rook_shuffled = played(&["h2h4", "h7h5", "h1h2", "h8h7", "h2h1", "h7h8"]);
        let pawns_only = played(&["h2h4", "h7h5"]);
        assert_eq!(rook_shuffled.to_string(), pawns_only.to_string());
        assert_ne!(rook_shuffled.hash(), pawns_only.hash());

        let mut passed = played(&["g1f3", "g8f6", "f3g1", "f6g8"]);
        assert_eq!(passed.hash(), start.hash());
        let en_passant = passed.make_null_move();
        assert_ne!(passed.hash(), start.hash());
        passed.undo_null_move(en_passant);
        assert_eq!(passed.hash(), start.hash());

        let capturable = from_fen("4k3/8/8/8/3pP3/8/8/4K3 b - e3");
        let not_capturable = from_fen("4k3/8/8/8/3pP3/8/8/4K3 b - -");
        assert_ne!(capturable.hash(), not_capturable.hash());
    }

    #[test]
    fn hash_matches_a_board_built_from_scratch() {
        let played = played(&["e2e4", "c7c5", "g1f3"]);
        let built = from_fen("rnbqkbnr/pp1ppppp/8/2p5/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq -");
        assert_eq!(played.hash(), built.hash());
    }

    #[test]
    fn from_fen_reads_a_full_position() {
        let board = Board::from_fen("r3k2r/8/8/3pP3/8/8/8/R3K2R w Kq d6 12 30").unwrap();

        assert_eq!(board.turn(), Turn::White);
        assert_eq!(board.halfmove_clock(), 12);
        assert_eq!(board.en_passant, Some((5, 3)));
        assert!(board.castling.white_kingside && board.castling.black_queenside);
        assert!(!board.castling.white_queenside && !board.castling.black_kingside);
        assert_eq!(board.piece_at(4, 4).unwrap(), Piece::WhitePawn);

        let start = Board::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        assert_eq!(start.unwrap().hash(), Board::new().unwrap().hash());
    }

    #[test]
    fn from_fen_rejects_broken_positions() {
        for fen in [
            "",
            "8/8/8/8/8/8/8/8 w - -",
            "4k3/8/8/8/8/8/8/4K3",
            "4k3/8/8/8/8/8/8 w - -",
            "4k3/8/8/8/8/8/8/4K2 w - -",
            "4k3/8/8/8/8/8/8/4K4 w - -",
            "4k3/8/8/8/8/8/8/4KK2 w - -",
            "4k3/8/8/8/8/8/8/4KX2 w - -",
            "P3k3/8/8/8/8/8/8/4K3 w - -",
            "4k3/8/8/8/8/8/8/4K3 x - -",
            "4k3/8/8/8/8/8/8/4K3 w Z -",
            "4k3/8/8/8/8/8/8/4K3 w - e5",
            "4k3/8/8/8/8/8/8/4K3 w - - many",
            "4k3/8/8/8/8/8/8/R3K2r b - -",
        ] {
            assert!(Board::from_fen(fen).is_err(), "{fen}");
        }
    }
}
