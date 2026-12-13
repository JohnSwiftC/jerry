pub mod chess;

use chess::Board;

fn main() {
    let board = Board::new().unwrap();

    print!("{}", board);
}
