mod board;

use board::Board;

fn main() {
    let board = Board::new().unwrap();

    print!("{}", board);
}
