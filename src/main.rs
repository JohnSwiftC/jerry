pub mod chess;
pub mod eval;
pub mod negamax;
pub mod pgn;
pub mod train;

use chess::{Board, Draw};
use eval::Model;
use negamax::{Limit, Search};

fn board_after(moves: &[&str]) -> Result<Board, String> {
    let (mut board, moves) = match moves {
        [
            "fen",
            pieces,
            turn,
            castling,
            en_passant,
            halfmoves,
            fullmoves,
            rest @ ..,
        ] => {
            let fen = [
                *pieces,
                *turn,
                *castling,
                *en_passant,
                *halfmoves,
                *fullmoves,
            ]
            .join(" ");
            (Board::from_fen(&fen)?, rest)
        }
        _ => (Board::new().map_err(|error| format!("{error:?}"))?, moves),
    };

    for mv in moves {
        pgn::play(&mut board, mv)?;
    }

    Ok(board)
}

fn print_state(board: &mut Board) {
    let mut squares = ['.'; 64];
    for (row, col, piece) in board.pieces() {
        squares[(7 - row as usize) * 8 + col as usize] = piece.symbol();
    }

    let legal: Vec<String> = board
        .legal_moves()
        .iter()
        .map(|mv| mv.to_string())
        .collect();
    let in_check = board.in_check(board.turn());
    let status = match (legal.is_empty(), in_check, board.draw()) {
        (true, true, _) => "checkmate",
        (true, false, _) => "stalemate",
        (_, _, Some(Draw::Repetition)) => "draw by repetition",
        (_, _, Some(Draw::FiftyMoves)) => "draw by fifty-move rule",
        (_, _, Some(Draw::InsufficientMaterial)) => "draw by insufficient material",
        _ => "playing",
    };

    println!("board {}", squares.iter().collect::<String>());
    println!("turn {:?}", board.turn());
    println!("status {status}");
    println!("check {in_check}");
    println!("legal {}", legal.join(" "));
}

fn serve(search: &mut Search, words: &[&str]) -> Result<(), String> {
    match words {
        ["state", moves @ ..] => print_state(&mut board_after(moves)?),
        ["best", limit, moves @ ..] => {
            let limit = Limit::parse(limit)?;
            let mut board = board_after(moves)?;

            match search.best_move_within(&mut board, limit) {
                Some((mv, score)) => println!("best {mv} {score}"),
                None => println!("best none"),
            }
        }
        _ => return Err("unknown command".to_string()),
    }

    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    match args.as_slice() {
        ["train", pgn_path, model_path] => train::train(pgn_path, model_path),
        ["eval", model_path, moves @ ..] => {
            let model = Model::load(model_path)?;
            let board = board_after(moves)?;

            println!("{board}\n");
            model.explain(&board);
            Ok(())
        }
        ["best", model_path, limit, moves @ ..] => {
            let model = Model::load(model_path)?;
            let limit = Limit::parse(limit)?;
            let mut board = board_after(moves)?;

            let mut search = Search::new(&model);

            println!("{board}\n");
            match search.best_move_within(&mut board, limit) {
                Some((mv, score)) => println!("best move {mv}, score {score:.3}"),
                None => println!("no legal moves"),
            }
            println!(
                "{} positions searched, depth {} completed",
                search.nodes, search.depth_reached
            );
            Ok(())
        }
        ["serve", model_path] => {
            let model = Model::load(model_path)?;
            let mut search = Search::new(&model);

            for line in std::io::stdin().lines() {
                let line = line.map_err(|error| error.to_string())?;
                let words: Vec<&str> = line.split_whitespace().collect();

                if let Err(error) = serve(&mut search, &words) {
                    println!("error {error}");
                }
                println!("done");
            }
            Ok(())
        }
        ["state", moves @ ..] => {
            print_state(&mut board_after(moves)?);
            Ok(())
        }
        ["show", model_path] => {
            Model::load(model_path)?.show();
            Ok(())
        }
        _ => {
            println!("{}\n", Board::new().map_err(|error| format!("{error:?}"))?);
            println!("jerry train <games.pgn> <model.txt>");
            println!("jerry eval <model.txt> [moves in SAN...]");
            println!("jerry show <model.txt>");
            println!("jerry best <model.txt> <depth | time like 500ms> [moves in SAN...]");
            println!("jerry state [moves...]");
            println!("jerry serve <model.txt>");
            println!("moves can be SAN (Nf3) or coordinates (g1f3)");
            println!("start from a position by putting fen <six FEN fields> before the moves");
            Ok(())
        }
    }
}
