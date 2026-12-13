#[repr(u8)]
#[derive(Clone, Copy, Debug)]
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
}

pub enum Turn {
    White,
    Black,
}

#[derive(Debug)]
pub enum BoardError {
    InvalidLocation(u8, u8),
}

// might be fun to ensure the board state is cache aligned because it perfectly fits
// in a line, later problem
pub struct Board {
    state: [Piece; 64],

    turn: Turn,
}

impl Board {
    fn insert(&mut self, row: u8, col: u8, piece: Piece) -> Result<(), BoardError> {
        let index = row as usize * 8 + col as usize;
        if index >= 64 {
            return Err(BoardError::InvalidLocation(row, col));
        }

        self.state[index] = piece;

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
        let index = row as usize * 8 + col as usize;

        if index >= 64 {
            Err(BoardError::InvalidLocation(row, col))
        } else {
            Ok(self.state[index])
        }
    }

    // TODO: needs a legality check
    fn make_move(&mut self, move_played: Move) -> Result<(), BoardError> {
        let (from_row, from_col) = move_played.from;
        let (to_row, to_col) = move_played.to;

        self.insert(from_row, from_col, Piece::Empty)?;
        self.insert(to_row, to_col, move_played.piece_moved)?;

        Ok(())
    }

    fn undo_move(&mut self, move_played: Move) -> Result<(), BoardError> {
        let (from_row, from_col) = move_played.from;
        let (to_row, to_col) = move_played.to;

        self.insert(from_row, from_col, move_played.piece_moved)?;

        let piece_replaced = move_played.piece_taken.unwrap_or(Piece::Empty);

        self.insert(to_row, to_col, piece_replaced)?;

        Ok(())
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

struct Move {
    piece_moved: Piece,
    from: (u8, u8),
    to: (u8, u8),
    piece_taken: Option<Piece>,
}
