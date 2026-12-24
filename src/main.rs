pub mod chess;
pub mod eval;
pub mod pgn;
pub mod train;

use chess::Board;
use eval::Model;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    match args.as_slice() {
        ["train", pgn_path, model_path] => train::train(pgn_path, model_path),
        ["eval", model_path, moves @ ..] => {
            let model = Model::load(model_path)?;
            let mut board = Board::new().map_err(|error| format!("{error:?}"))?;

            for san in moves {
                pgn::play(&mut board, san)?;
            }

            println!("{board}\n");
            model.explain(&board);
            Ok(())
        }
        _ => {
            println!("{}\n", Board::new().map_err(|error| format!("{error:?}"))?);
            println!("jerry train <games.pgn> <model.txt>");
            println!("jerry eval <model.txt> [moves in SAN...]");
            Ok(())
        }
    }
}
