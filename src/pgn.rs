use crate::chess::{Board, Move, MoveKind};

pub struct Game {
    pub white_score: f32,
    pub moves: Vec<String>,
}

pub fn read_games(path: &str) -> Result<Vec<Game>, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;

    let mut games = Vec::new();
    let mut moves = Vec::new();
    let mut depth = 0;

    for line in text.lines() {
        if depth == 0 && line.starts_with('[') {
            continue;
        }

        let mut movetext = String::new();
        for ch in line.chars() {
            match ch {
                '{' | '(' => depth += 1,
                '}' | ')' => depth -= 1,
                _ if depth == 0 => movetext.push(ch),
                _ => {}
            }
        }

        for token in movetext.split_whitespace() {
            let white_score = match token {
                "1-0" => Some(1.0),
                "0-1" => Some(0.0),
                "1/2-1/2" => Some(0.5),
                _ => None,
            };

            if let Some(white_score) = white_score {
                games.push(Game {
                    white_score,
                    moves: std::mem::take(&mut moves),
                });
                continue;
            }

            if token == "*" {
                moves.clear();
                continue;
            }

            let san = match token.rfind('.') {
                Some(dot) => &token[dot + 1..],
                None => token,
            };

            if !san.is_empty() && !san.starts_with('$') {
                moves.push(san.to_string());
            }
        }
    }

    Ok(games)
}

pub fn find_move(board: &mut Board, san: &str) -> Option<Move> {
    let san = san.trim_end_matches(['+', '#', '!', '?']);
    let mut legal = board.legal_moves().into_iter();

    if let Some(mv) = legal.clone().find(|mv| mv.to_string() == san) {
        return Some(mv);
    }

    let castle_col = match san {
        "O-O" | "0-0" => Some(6),
        "O-O-O" | "0-0-0" => Some(2),
        _ => None,
    };
    if let Some(col) = castle_col {
        return legal.find(|mv| mv.kind == MoveKind::Castle && mv.to.1 == col);
    }

    let (body, promotion) = match san.split_once('=') {
        Some((body, piece)) => (body, piece.chars().next()),
        None => (san, None),
    };

    let mut chars: Vec<char> = body.chars().filter(|&ch| ch != 'x').collect();
    if chars.is_empty() {
        return None;
    }

    let kind = if chars[0].is_ascii_uppercase() {
        chars.remove(0)
    } else {
        'P'
    };
    if chars.len() < 2 {
        return None;
    }

    let to_row = (chars.pop()? as u8).wrapping_sub(b'1');
    let to_col = (chars.pop()? as u8).wrapping_sub(b'a');

    legal.find(|mv| {
        let promotes_to = match mv.kind {
            MoveKind::Promotion(piece) => Some(piece.symbol().to_ascii_uppercase()),
            _ => None,
        };

        let from_matches = chars.iter().all(|&ch| {
            if ch.is_ascii_digit() {
                mv.from.0 == (ch as u8).wrapping_sub(b'1')
            } else {
                mv.from.1 == (ch as u8).wrapping_sub(b'a')
            }
        });

        mv.piece_moved.symbol().to_ascii_uppercase() == kind
            && mv.to == (to_row, to_col)
            && promotes_to == promotion
            && from_matches
    })
}

pub fn play(board: &mut Board, san: &str) -> Result<Move, String> {
    let mv = find_move(board, san).ok_or(format!("cannot play {san}"))?;
    board.make_move(mv).map_err(|error| format!("{error:?}"))?;
    Ok(mv)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPERA_GAME: &str = "[Event \"Paris\"]\n[Result \"1-0\"]\n\n\
        1. e4 e5 2. Nf3 d6 3. d4 Bg4 {a comment} 4. dxe5 Bxf3 5. Qxf3 dxe5 6. Bc4 Nf6\n\
        7. Qb3 Qe7 8. Nc3 c6 9. Bg5 b5 (9... Qb4) 10. Nxb5 cxb5 11. Bxb5+ Nbd7 12. O-O-O Rd8\n\
        13. Rxd7 Rxd7 14. Rd1 Qe6 15. Bxd7+ Nxd7 16. Qb8+ $1 Nxb8 17. Rd8# 1-0\n\n\
        [Event \"Next\"]\n\n1.e4 e5 2.Ke2 1/2-1/2\n";

    #[test]
    fn reads_and_replays_a_game() {
        let path = std::env::temp_dir().join("jerry_opera_game.pgn");
        std::fs::write(&path, OPERA_GAME).unwrap();
        let games = read_games(path.to_str().unwrap()).unwrap();

        assert_eq!(games.len(), 2);
        assert_eq!(games[0].white_score, 1.0);
        assert_eq!(games[0].moves.len(), 33);
        assert_eq!(games[1].white_score, 0.5);
        assert_eq!(games[1].moves, ["e4", "e5", "Ke2"]);

        let mut board = Board::new().unwrap();
        for san in &games[0].moves {
            play(&mut board, san).unwrap();
        }
        assert!(board.is_checkmate());
    }

    #[test]
    fn rejects_moves_that_are_not_legal() {
        let mut board = Board::new().unwrap();
        assert!(find_move(&mut board, "Ke2").is_none());
        assert!(find_move(&mut board, "e5").is_none());
        assert!(find_move(&mut board, "x").is_none());
        assert!(find_move(&mut board, "Nf3").is_some());
    }
}
