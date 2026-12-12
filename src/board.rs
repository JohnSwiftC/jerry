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

pub enum Turn {
    White,
    Black,
}

// might be fun to ensure the board state is cache aligned because it perfectly fits
// in a line, later problem
struct Board {
    state: [Piece; 64],

    turn: Turn,
}

impl Board {
    fn insert(&mut self, row: usize, col: usize, piece: Piece) -> Result<(), String> {
        let index = row * 8 + col;
        if index >= 64 {
            return Err(format!("invalid location: {} {}", row, col));
        }

        self.state[index] = piece;

        Ok(())
    }

    fn new() -> Result<Self, String> {
        let mut board = Self {
            state: [Piece::Empty; 64],
            turn: Turn::White,
        };

        for i in 0..8 {
            board.insert(1, i, Piece::WhitePawn)?;
            board.insert(6, i, Piece::BlackPawn)?;
        }

        board.insert(0, 0, Piece::WhiteRook)?;

        Ok(board)
    }
}
