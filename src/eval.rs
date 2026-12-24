use crate::chess::{Board, Turn};

pub type Feature = (&'static str, fn(&Board, Turn) -> f32);

pub const FEATURES: &[Feature] = &[
    ("pawns", |board, side| count(board, side, 'P')),
    ("knights", |board, side| count(board, side, 'N')),
    ("bishops", |board, side| count(board, side, 'B')),
    ("rooks", |board, side| count(board, side, 'R')),
    ("queens", |board, side| count(board, side, 'Q')),
    ("bishop_pair", bishop_pair),
    ("pawn_advance", pawn_advance),
    ("center_pawns", center_pawns),
    ("doubled_pawns", doubled_pawns),
    ("passed_pawns", passed_pawns),
    ("central_knights", central_knights),
    ("rooks_on_open_files", rooks_on_open_files),
    ("king_shelter", king_shelter),
    ("tempo", |board, side| (board.turn() == side) as u8 as f32),
];

pub struct Placed {
    pub kind: char,
    pub rank: u8,
    pub col: u8,
}

pub fn own(board: &Board, side: Turn) -> impl Iterator<Item = Placed> + '_ {
    board
        .pieces()
        .filter(move |(_, _, piece)| piece.color() == Some(side))
        .map(move |(row, col, piece)| Placed {
            kind: piece.symbol().to_ascii_uppercase(),
            rank: if side == Turn::White { row } else { 7 - row },
            col,
        })
}

fn own_kind(board: &Board, side: Turn, kind: char) -> impl Iterator<Item = Placed> + '_ {
    own(board, side).filter(move |placed| placed.kind == kind)
}

fn count(board: &Board, side: Turn, kind: char) -> f32 {
    own_kind(board, side, kind).count() as f32
}

fn bishop_pair(board: &Board, side: Turn) -> f32 {
    (count(board, side, 'B') >= 2.0) as u8 as f32
}

fn pawn_advance(board: &Board, side: Turn) -> f32 {
    own_kind(board, side, 'P')
        .map(|pawn| pawn.rank as f32 - 1.0)
        .sum()
}

fn center_pawns(board: &Board, side: Turn) -> f32 {
    own_kind(board, side, 'P')
        .filter(|pawn| (3..=4).contains(&pawn.col) && (3..=4).contains(&pawn.rank))
        .count() as f32
}

fn pawns_per_col(board: &Board, side: Turn) -> [u8; 8] {
    let mut cols = [0; 8];
    for pawn in own_kind(board, side, 'P') {
        cols[pawn.col as usize] += 1;
    }
    cols
}

fn doubled_pawns(board: &Board, side: Turn) -> f32 {
    pawns_per_col(board, side)
        .iter()
        .map(|&pawns| pawns.saturating_sub(1) as f32)
        .sum()
}

fn passed_pawns(board: &Board, side: Turn) -> f32 {
    let enemy_pawns: Vec<Placed> = own_kind(board, side.opposite(), 'P').collect();

    own_kind(board, side, 'P')
        .filter(|pawn| {
            !enemy_pawns
                .iter()
                .any(|enemy| enemy.col.abs_diff(pawn.col) <= 1 && 7 - enemy.rank > pawn.rank)
        })
        .count() as f32
}

fn central_knights(board: &Board, side: Turn) -> f32 {
    own_kind(board, side, 'N')
        .filter(|knight| (2..=5).contains(&knight.col) && (2..=5).contains(&knight.rank))
        .count() as f32
}

fn rooks_on_open_files(board: &Board, side: Turn) -> f32 {
    let pawns = pawns_per_col(board, side);

    own_kind(board, side, 'R')
        .filter(|rook| pawns[rook.col as usize] == 0)
        .count() as f32
}

fn king_shelter(board: &Board, side: Turn) -> f32 {
    let Some(king) = own_kind(board, side, 'K').next() else {
        return 0.0;
    };

    own_kind(board, side, 'P')
        .filter(|pawn| pawn.col.abs_diff(king.col) <= 1 && pawn.rank == king.rank + 1)
        .count() as f32
}

pub fn features(board: &Board) -> Vec<f32> {
    FEATURES
        .iter()
        .map(|(_, feature)| feature(board, Turn::White) - feature(board, Turn::Black))
        .collect()
}

pub struct Model {
    pub weights: Vec<f32>,
}

impl Model {
    pub fn zeros() -> Self {
        Self {
            weights: vec![0.0; FEATURES.len()],
        }
    }

    pub fn score(&self, features: &[f32]) -> f32 {
        self.weights
            .iter()
            .zip(features)
            .map(|(weight, value)| weight * value)
            .sum()
    }

    pub fn score_for_white(&self, board: &Board) -> f32 {
        self.score(&features(board))
    }

    pub fn score_for_side_to_move(&self, board: &Board) -> f32 {
        match board.turn() {
            Turn::White => self.score_for_white(board),
            Turn::Black => -self.score_for_white(board),
        }
    }

    pub fn save(&self, path: &str) -> Result<(), String> {
        let text: String = FEATURES
            .iter()
            .zip(&self.weights)
            .map(|((name, _), weight)| format!("{name} {weight}\n"))
            .collect();

        std::fs::write(path, text).map_err(|error| format!("{path}: {error}"))
    }

    pub fn load(path: &str) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;

        let saved: Vec<(&str, f32)> = text
            .lines()
            .filter_map(|line| {
                let (name, weight) = line.split_once(' ')?;
                Some((name, weight.trim().parse().ok()?))
            })
            .collect();

        let weights = FEATURES
            .iter()
            .map(|(name, _)| {
                saved
                    .iter()
                    .find(|(saved_name, _)| saved_name == name)
                    .map(|(_, weight)| *weight)
                    .ok_or(format!(
                        "{path} has no weight for {name}, retrain the model"
                    ))
            })
            .collect::<Result<_, _>>()?;

        Ok(Self { weights })
    }

    pub fn explain(&self, board: &Board) {
        println!(
            "{:<22}{:>8}{:>10}{:>10}",
            "feature", "value", "weight", "score"
        );

        for (((name, _), value), weight) in FEATURES.iter().zip(features(board)).zip(&self.weights)
        {
            println!(
                "{name:<22}{value:>8.1}{weight:>10.3}{:>10.3}",
                value * weight
            );
        }

        println!(
            "{:<40}{:>10.3}",
            "total for white",
            self.score_for_white(board)
        );
    }
}
