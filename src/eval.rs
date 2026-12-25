use crate::chess::{Board, Turn};

pub struct Group {
    pub name: &'static str,
    pub size: usize,
    pub emit: fn(&Side, &Side, &mut dyn FnMut(usize, f32)),
}

pub const GROUPS: &[Group] = &[
    Group {
        name: "material",
        size: 5,
        emit: material,
    },
    Group {
        name: "pawn_squares",
        size: 64,
        emit: |own, _, add| squares(own, 'P', add),
    },
    Group {
        name: "knight_squares",
        size: 64,
        emit: |own, _, add| squares(own, 'N', add),
    },
    Group {
        name: "bishop_squares",
        size: 64,
        emit: |own, _, add| squares(own, 'B', add),
    },
    Group {
        name: "rook_squares",
        size: 64,
        emit: |own, _, add| squares(own, 'R', add),
    },
    Group {
        name: "queen_squares",
        size: 64,
        emit: |own, _, add| squares(own, 'Q', add),
    },
    Group {
        name: "king_squares",
        size: 64,
        emit: |own, _, add| squares(own, 'K', add),
    },
    Group {
        name: "bishop_pair",
        size: 1,
        emit: |own, _, add| {
            if own.count('B') >= 2 {
                add(0, 1.0)
            }
        },
    },
    Group {
        name: "doubled_pawns",
        size: 1,
        emit: doubled_pawns,
    },
    Group {
        name: "isolated_pawns",
        size: 1,
        emit: isolated_pawns,
    },
    Group {
        name: "passed_pawns_by_rank",
        size: 8,
        emit: passed_pawns,
    },
    Group {
        name: "rooks_on_open_files",
        size: 1,
        emit: rooks_on_open_files,
    },
    Group {
        name: "king_shelter",
        size: 1,
        emit: king_shelter,
    },
    Group {
        name: "knight_mobility",
        size: 1,
        emit: |own, _, add| mobility(own, 'N', add),
    },
    Group {
        name: "bishop_mobility",
        size: 1,
        emit: |own, _, add| mobility(own, 'B', add),
    },
    Group {
        name: "rook_mobility",
        size: 1,
        emit: |own, _, add| mobility(own, 'R', add),
    },
    Group {
        name: "queen_mobility",
        size: 1,
        emit: |own, _, add| mobility(own, 'Q', add),
    },
    Group {
        name: "castling_rights",
        size: 2,
        emit: |own, _, add| {
            if own.can_castle_kingside {
                add(0, 1.0)
            }
            if own.can_castle_queenside {
                add(1, 1.0)
            }
        },
    },
    Group {
        name: "attacked_by_pawn",
        size: 8,
        emit: attacked_by_pawn,
    },
    Group {
        name: "attacked_by_lesser_piece",
        size: 4,
        emit: attacked_by_lesser_piece,
    },
    Group {
        name: "hanging",
        size: 10,
        emit: hanging,
    },
    Group {
        name: "king_attackers",
        size: 5,
        emit: |own, _, add| add((own.king_attackers as usize).min(4), 1.0),
    },
    Group {
        name: "tempo",
        size: 1,
        emit: |own, _, add| {
            if own.to_move {
                add(0, 1.0)
            }
        },
    },
];

const MATERIAL_ORDER: &str = "PNBRQ";
const PHASE_WEIGHTS: [(char, usize); 4] = [('N', 1), ('B', 1), ('R', 2), ('Q', 4)];
const FULL_PHASE: f32 = 24.0;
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

const PAWN: u8 = 1;
const KNIGHT: u8 = 2;
const BISHOP: u8 = 4;
const ROOK: u8 = 8;
const QUEEN: u8 = 16;
const KING: u8 = 32;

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
const ROOK_DIRS: [(i8, i8); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const BISHOP_DIRS: [(i8, i8); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];

fn attacker_bit(kind: char) -> u8 {
    match kind {
        'P' => PAWN,
        'N' => KNIGHT,
        'B' => BISHOP,
        'R' => ROOK,
        'Q' => QUEEN,
        _ => KING,
    }
}

fn seen_from_the_other_side(square: usize) -> usize {
    square ^ 56
}

#[derive(Clone, Copy)]
pub struct Placed {
    pub kind: char,
    pub rank: u8,
    pub col: u8,
    pub mobility: u8,
}

impl Placed {
    pub fn square(&self) -> usize {
        self.rank as usize * 8 + self.col as usize
    }
}

pub struct Side {
    placed: [Placed; 16],
    placed_count: usize,
    pub to_move: bool,
    pub can_castle_kingside: bool,
    pub can_castle_queenside: bool,
    pub grid: [u8; 64],
    pub attacks: [u8; 64],
    pub king_attackers: u8,
}

impl Side {
    fn new(to_move: bool, can_castle_kingside: bool, can_castle_queenside: bool) -> Self {
        Self {
            placed: [Placed {
                kind: ' ',
                rank: 0,
                col: 0,
                mobility: 0,
            }; 16],
            placed_count: 0,
            to_move,
            can_castle_kingside,
            can_castle_queenside,
            grid: [b'.'; 64],
            attacks: [0; 64],
            king_attackers: 0,
        }
    }

    fn pawn_attacks(&self) -> [bool; 64] {
        let mut attacked = [false; 64];

        for pawn in self.of('P') {
            for dc in [-1, 1] {
                let col = pawn.col as i8 + dc;
                if pawn.rank < 7 && (0..8).contains(&col) {
                    attacked[(pawn.rank as usize + 1) * 8 + col as usize] = true;
                }
            }
        }

        attacked
    }

    fn look_from(&mut self, enemy_pawn_attacks: &[bool; 64]) {
        let enemy_king = self.grid.iter().position(|&piece| piece == b'k');

        for (square, attacked) in self.pawn_attacks().iter().enumerate() {
            if *attacked {
                self.attacks[square] |= PAWN;
            }
        }

        for index in 0..self.placed_count {
            let piece = self.placed[index];
            let (steps, slides): (&[(i8, i8)], bool) = match piece.kind {
                'N' => (&KNIGHT_STEPS, false),
                'B' => (&BISHOP_DIRS, true),
                'R' => (&ROOK_DIRS, true),
                'Q' | 'K' => (&ALL_DIRS, piece.kind == 'Q'),
                _ => continue,
            };

            let bit = attacker_bit(piece.kind);
            let mut mobility = 0;
            let mut reaches_king = false;

            for &(dr, dc) in steps {
                let (mut rank, mut col) = (piece.rank as i8 + dr, piece.col as i8 + dc);

                while (0..8).contains(&rank) && (0..8).contains(&col) {
                    let square = rank as usize * 8 + col as usize;
                    let occupant = self.grid[square];

                    self.attacks[square] |= bit;
                    if !occupant.is_ascii_uppercase() && !enemy_pawn_attacks[square] {
                        mobility += 1;
                    }
                    if let Some(king) = enemy_king {
                        let near = (king / 8).abs_diff(square / 8) <= 1
                            && (king % 8).abs_diff(square % 8) <= 1;
                        reaches_king |= near;
                    }

                    if !slides || occupant != b'.' {
                        break;
                    }
                    rank += dr;
                    col += dc;
                }
            }

            self.placed[index].mobility = mobility;
            if reaches_king && piece.kind != 'K' {
                self.king_attackers += 1;
            }
        }
    }

    pub fn attackers_of(&self, own_piece: &Placed, enemy: &Side) -> u8 {
        enemy.attacks[seen_from_the_other_side(own_piece.square())]
    }

    pub fn pieces(&self) -> &[Placed] {
        &self.placed[..self.placed_count]
    }

    pub fn of(&self, kind: char) -> impl Iterator<Item = &Placed> {
        self.pieces()
            .iter()
            .filter(move |placed| placed.kind == kind)
    }

    pub fn count(&self, kind: char) -> usize {
        self.of(kind).count()
    }

    pub fn pawns_per_col(&self) -> [u8; 8] {
        let mut cols = [0; 8];
        for pawn in self.of('P') {
            cols[pawn.col as usize] += 1;
        }
        cols
    }
}

fn material(own: &Side, _: &Side, add: &mut dyn FnMut(usize, f32)) {
    for (slot, kind) in MATERIAL_ORDER.chars().enumerate() {
        add(slot, own.count(kind) as f32);
    }
}

fn squares(own: &Side, kind: char, add: &mut dyn FnMut(usize, f32)) {
    for placed in own.of(kind) {
        add(placed.rank as usize * 8 + placed.col as usize, 1.0);
    }
}

fn doubled_pawns(own: &Side, _: &Side, add: &mut dyn FnMut(usize, f32)) {
    let doubled: u8 = own
        .pawns_per_col()
        .iter()
        .map(|pawns| pawns.saturating_sub(1))
        .sum();
    add(0, doubled as f32);
}

fn isolated_pawns(own: &Side, _: &Side, add: &mut dyn FnMut(usize, f32)) {
    let cols = own.pawns_per_col();
    let isolated = own
        .of('P')
        .filter(|pawn| {
            let col = pawn.col as usize;
            (col == 0 || cols[col - 1] == 0) && (col == 7 || cols[col + 1] == 0)
        })
        .count();
    add(0, isolated as f32);
}

fn passed_pawns(own: &Side, enemy: &Side, add: &mut dyn FnMut(usize, f32)) {
    for pawn in own.of('P') {
        let blocked = enemy
            .of('P')
            .any(|other| other.col.abs_diff(pawn.col) <= 1 && 7 - other.rank > pawn.rank);
        if !blocked {
            add(pawn.rank as usize, 1.0);
        }
    }
}

fn rooks_on_open_files(own: &Side, _: &Side, add: &mut dyn FnMut(usize, f32)) {
    let cols = own.pawns_per_col();
    let rooks = own.of('R').filter(|rook| cols[rook.col as usize] == 0);
    add(0, rooks.count() as f32);
}

fn king_shelter(own: &Side, _: &Side, add: &mut dyn FnMut(usize, f32)) {
    if let Some(king) = own.of('K').next() {
        let shelter = own
            .of('P')
            .filter(|pawn| pawn.col.abs_diff(king.col) <= 1 && pawn.rank == king.rank + 1);
        add(0, shelter.count() as f32);
    }
}

fn mobility(own: &Side, kind: char, add: &mut dyn FnMut(usize, f32)) {
    let moves: u32 = own.of(kind).map(|piece| piece.mobility as u32).sum();
    add(0, moves as f32);
}

fn attacked_by_pawn(own: &Side, enemy: &Side, add: &mut dyn FnMut(usize, f32)) {
    for (slot, kind) in "NBRQ".chars().enumerate() {
        for piece in own.of(kind) {
            if own.attackers_of(piece, enemy) & PAWN != 0 {
                add(slot * 2 + own.to_move as usize, 1.0);
            }
        }
    }
}

fn attacked_by_lesser_piece(own: &Side, enemy: &Side, add: &mut dyn FnMut(usize, f32)) {
    for (slot, (kind, lesser)) in [('R', KNIGHT | BISHOP), ('Q', KNIGHT | BISHOP | ROOK)]
        .into_iter()
        .enumerate()
    {
        for piece in own.of(kind) {
            if own.attackers_of(piece, enemy) & lesser != 0 {
                add(slot * 2 + own.to_move as usize, 1.0);
            }
        }
    }
}

fn hanging(own: &Side, enemy: &Side, add: &mut dyn FnMut(usize, f32)) {
    for (slot, kind) in MATERIAL_ORDER.chars().enumerate() {
        for piece in own.of(kind) {
            let attacked = own.attackers_of(piece, enemy) != 0;
            let defended = own.attacks[piece.square()] != 0;
            if attacked && !defended {
                add(slot * 2 + own.to_move as usize, 1.0);
            }
        }
    }
}

pub fn feature_count() -> usize {
    GROUPS.iter().map(|group| group.size).sum()
}

pub fn index_of(group_name: &str, slot: usize) -> Option<usize> {
    let mut offset = 0;

    for group in GROUPS {
        if group.name == group_name {
            return (slot < group.size).then_some(offset + slot);
        }
        offset += group.size;
    }

    None
}

fn sides(board: &Board) -> (Side, Side) {
    let rights = board.castling();
    let mut white = Side::new(
        board.turn() == Turn::White,
        rights.white_kingside,
        rights.white_queenside,
    );
    let mut black = Side::new(
        board.turn() == Turn::Black,
        rights.black_kingside,
        rights.black_queenside,
    );

    for (row, col, piece) in board.pieces() {
        let square = row as usize * 8 + col as usize;
        let symbol = piece.symbol() as u8;
        let is_white = piece.color() == Some(Turn::White);

        white.grid[square] = symbol;
        black.grid[seen_from_the_other_side(square)] = if is_white {
            symbol.to_ascii_lowercase()
        } else {
            symbol.to_ascii_uppercase()
        };

        let (side, rank) = if is_white {
            (&mut white, row)
        } else {
            (&mut black, 7 - row)
        };

        if side.placed_count < side.placed.len() {
            side.placed[side.placed_count] = Placed {
                kind: symbol.to_ascii_uppercase() as char,
                rank,
                col,
                mobility: 0,
            };
            side.placed_count += 1;
        }
    }

    let flipped = |attacked: [bool; 64]| {
        let mut other_view = [false; 64];
        for (square, value) in attacked.iter().enumerate() {
            other_view[seen_from_the_other_side(square)] = *value;
        }
        other_view
    };
    let white_pawn_attacks = flipped(white.pawn_attacks());
    let black_pawn_attacks = flipped(black.pawn_attacks());

    white.look_from(&black_pawn_attacks);
    black.look_from(&white_pawn_attacks);

    (white, black)
}

fn phase(white: &Side, black: &Side) -> f32 {
    let total: usize = PHASE_WEIGHTS
        .iter()
        .map(|&(kind, weight)| weight * (white.count(kind) + black.count(kind)))
        .sum();

    (total as f32 / FULL_PHASE).min(1.0)
}

fn visit(white: &Side, black: &Side, add: &mut dyn FnMut(usize, f32)) {
    let mut offset = 0;

    for group in GROUPS {
        (group.emit)(white, black, &mut |slot, value| {
            debug_assert!(slot < group.size, "{} slot {slot}", group.name);
            add(offset + slot, value)
        });
        (group.emit)(black, white, &mut |slot, value| add(offset + slot, -value));
        offset += group.size;
    }
}

pub struct Features {
    pub phase: f32,
    pub values: Vec<(u16, f32)>,
}

pub fn features(board: &Board) -> Features {
    let (white, black) = sides(board);

    let mut raw = Vec::new();
    visit(&white, &black, &mut |index, value| {
        raw.push((index as u16, value))
    });
    raw.sort_by_key(|&(index, _)| index);

    let mut values: Vec<(u16, f32)> = Vec::with_capacity(raw.len());
    for (index, value) in raw {
        match values.last_mut() {
            Some(last) if last.0 == index => last.1 += value,
            _ => values.push((index, value)),
        }
    }
    values.retain(|&(_, value)| value != 0.0);

    Features {
        phase: phase(&white, &black),
        values,
    }
}

pub struct Model {
    pub weights: Vec<[f32; 2]>,
}

impl Model {
    pub fn zeros() -> Self {
        Self {
            weights: vec![[0.0; 2]; feature_count()],
        }
    }

    pub fn set(&mut self, group_name: &str, slot: usize, weight: f32) {
        let index = index_of(group_name, slot).expect("group and slot exist");
        self.weights[index] = [weight; 2];
    }

    fn blended(&self, index: usize, phase: f32) -> f32 {
        let [middlegame, endgame] = self.weights[index];
        endgame + phase * (middlegame - endgame)
    }

    pub fn score(&self, features: &Features) -> f32 {
        features
            .values
            .iter()
            .map(|&(index, value)| value * self.blended(index as usize, features.phase))
            .sum()
    }

    pub fn score_for_white(&self, board: &Board) -> f32 {
        let (white, black) = sides(board);
        let phase = phase(&white, &black);
        let mut total = 0.0;

        visit(&white, &black, &mut |index, value| {
            total += value * self.blended(index, phase)
        });

        total
    }

    pub fn score_for_side_to_move(&self, board: &Board) -> f32 {
        match board.turn() {
            Turn::White => self.score_for_white(board),
            Turn::Black => -self.score_for_white(board),
        }
    }

    pub fn save(&self, path: &str) -> Result<(), String> {
        let mut text = String::new();
        let mut weights = self.weights.iter();

        for group in GROUPS {
            for (slot, [middlegame, endgame]) in weights.by_ref().take(group.size).enumerate() {
                text += &format!("{} {slot} {middlegame} {endgame}\n", group.name);
            }
        }

        std::fs::write(path, text).map_err(|error| format!("{path}: {error}"))
    }

    pub fn load(path: &str) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
        let mut model = Self::zeros();
        let mut found = vec![false; model.weights.len()];

        for line in text.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            let [name, slot, middlegame, endgame] = words.as_slice() else {
                continue;
            };
            let parsed = (slot.parse(), middlegame.parse(), endgame.parse());
            let (Ok(slot), Ok(middlegame), Ok(endgame)) = parsed else {
                continue;
            };

            if let Some(index) = index_of(name, slot) {
                model.weights[index] = [middlegame, endgame];
                found[index] = true;
            }
        }

        let missing = found.iter().filter(|found| !**found).count();
        if missing == found.len() {
            return Err(format!("{path} has no weights this build understands"));
        }
        if missing > 0 {
            eprintln!(
                "{path} has no weight for {missing} of {} features, they count as zero until you retrain",
                found.len()
            );
        }

        Ok(model)
    }

    pub fn explain(&self, board: &Board) {
        let features = features(board);
        let mut active = features.values.iter().peekable();
        let mut offset = 0;

        println!(
            "phase {:.2} (1 is middlegame, 0 is endgame)",
            features.phase
        );
        println!("{:<24}{:>8}{:>10}", "group", "active", "score");

        for group in GROUPS {
            let mut count = 0;
            let mut score = 0.0;

            while let Some(&&(index, value)) = active.peek() {
                if index as usize >= offset + group.size {
                    break;
                }
                count += 1;
                score += value * self.blended(index as usize, features.phase);
                active.next();
            }

            println!("{:<24}{count:>8}{score:>10.3}", group.name);
            offset += group.size;
        }

        println!("{:<32}{:>10.3}", "total for white", self.score(&features));
    }

    pub fn show(&self) {
        let mut offset = 0;

        for group in GROUPS {
            let weights = &self.weights[offset..offset + group.size];
            offset += group.size;

            if group.size != 64 {
                for (slot, [middlegame, endgame]) in weights.iter().enumerate() {
                    println!(
                        "{:<24}{slot:>3}  middlegame {middlegame:>7.3}  endgame {endgame:>7.3}",
                        group.name
                    );
                }
                continue;
            }

            for (phase, title) in ["middlegame", "endgame"].iter().enumerate() {
                println!("\n{} {title} (own back rank at the bottom)", group.name);
                for rank in (0..8).rev() {
                    let row: String = (0..8)
                        .map(|col| format!("{:>7.2}", weights[rank * 8 + col][phase]))
                        .collect();
                    println!("{} {row}", rank + 1);
                }
                println!("        a      b      c      d      e      f      g      h");
            }
            println!();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pgn;

    fn board_after(moves: &[&str]) -> Board {
        let mut board = Board::new().unwrap();
        for san in moves {
            pgn::play(&mut board, san).unwrap();
        }
        board
    }

    fn patterned_model() -> Model {
        let mut model = Model::zeros();
        for (index, weight) in model.weights.iter_mut().enumerate() {
            *weight = [
                (index % 13) as f32 * 0.1 - 0.5,
                (index % 7) as f32 * 0.2 - 0.6,
            ];
        }
        model
    }

    #[test]
    fn start_position_is_balanced_apart_from_tempo() {
        let board = Board::new().unwrap();
        let features = features(&board);
        let tempo = index_of("tempo", 0).unwrap() as u16;

        assert_eq!(features.values, [(tempo, 1.0)]);
        assert_eq!(features.phase, 1.0);
    }

    #[test]
    fn squares_are_seen_from_each_side() {
        let features = features(&board_after(&["Nf3"]));
        let f3 = index_of("knight_squares", 2 * 8 + 5).unwrap() as u16;
        let g1 = index_of("knight_squares", 6).unwrap() as u16;

        assert!(features.values.contains(&(f3, 1.0)));
        assert!(features.values.contains(&(g1, -1.0)));

        let mirrored = self::features(&board_after(&["Nf3", "Nf6"]));
        assert!(!mirrored.values.iter().any(|&(index, _)| index == f3));
    }

    #[test]
    fn direct_score_matches_the_feature_list() {
        let model = patterned_model();

        for moves in [
            &["e4", "d5", "exd5", "Qxd5", "Nc3", "Qa5"][..],
            &["e4", "e5", "Nf3", "Nc6", "Bb5", "a6", "Bxc6", "dxc6", "O-O"][..],
            &["d4", "f5", "Bg5", "h6", "Bh4", "g5", "e3"][..],
        ] {
            let board = board_after(moves);
            let direct = model.score_for_white(&board);
            let listed = model.score(&features(&board));
            assert!((direct - listed).abs() < 1e-4, "{direct} {listed}");
        }
    }

    #[test]
    fn mirrored_position_has_the_opposite_score() {
        let model = patterned_model();
        let white_developed = board_after(&["e4", "e5", "Nf3"]);
        let black_developed = board_after(&["e3", "e5", "e4", "Nf6"]);

        let one = model.score_for_white(&white_developed);
        let other = model.score_for_white(&black_developed);
        assert!((one + other).abs() < 1e-5, "{one} {other}");
        assert!(one.abs() > 0.01);

        let mover_one = model.score_for_side_to_move(&white_developed);
        let mover_other = model.score_for_side_to_move(&black_developed);
        assert!((mover_one - mover_other).abs() < 1e-5);
    }

    fn value_of(features: &Features, group: &str, slot: usize) -> f32 {
        let index = index_of(group, slot).unwrap() as u16;
        features
            .values
            .iter()
            .find(|&&(found, _)| found == index)
            .map_or(0.0, |&(_, value)| value)
    }

    #[test]
    fn mobility_counts_safe_squares() {
        let features = features(&board_after(&["e4", "a6"]));

        assert_eq!(value_of(&features, "bishop_mobility", 0), 3.0);
        assert_eq!(value_of(&features, "queen_mobility", 0), 4.0);
        assert_eq!(value_of(&features, "knight_mobility", 0), 2.0);
        assert_eq!(value_of(&features, "rook_mobility", 0), -1.0);
    }

    #[test]
    fn threats_depend_on_defenders_and_who_moves() {
        let features = features(&board_after(&["e4", "d5"]));
        assert_eq!(value_of(&features, "hanging", 1), 1.0);
        assert_eq!(value_of(&features, "hanging", 0), 0.0);

        let features = self::features(&board_after(&["e4", "d5", "Nc3", "d4"]));
        assert_eq!(value_of(&features, "attacked_by_pawn", 1), 1.0);
        assert_eq!(value_of(&features, "hanging", 1), 0.0);

        let features = self::features(&board_after(&["e4", "e5", "Qh5", "Nf6"]));
        assert_eq!(value_of(&features, "attacked_by_lesser_piece", 3), 1.0);
        assert_eq!(value_of(&features, "king_attackers", 1), 1.0);
        assert_eq!(value_of(&features, "king_attackers", 0), -1.0);
    }

    #[test]
    fn castling_rights_are_features() {
        let features = features(&board_after(&["e4", "e5", "Ke2"]));
        assert_eq!(value_of(&features, "castling_rights", 0), -1.0);
        assert_eq!(value_of(&features, "castling_rights", 1), -1.0);

        let features = self::features(&board_after(&["h4", "e5", "Rh3"]));
        assert_eq!(value_of(&features, "castling_rights", 0), -1.0);
        assert_eq!(value_of(&features, "castling_rights", 1), 0.0);
    }

    #[test]
    fn phase_drops_as_pieces_come_off() {
        let full = features(&Board::new().unwrap()).phase;
        let queens_off = features(&board_after(&[
            "e4", "d5", "exd5", "Qxd5", "Qf3", "Qxf3", "Nxf3",
        ]))
        .phase;

        assert_eq!(full, 1.0);
        assert_eq!(queens_off, 16.0 / 24.0);
    }

    #[test]
    fn saves_and_loads_the_same_weights() {
        let model = patterned_model();
        let path = std::env::temp_dir().join("jerry_model_round_trip.txt");
        let path = path.to_str().unwrap();

        model.save(path).unwrap();
        assert_eq!(Model::load(path).unwrap().weights, model.weights);

        std::fs::write(path, "material 0 1.5 2.5\n").unwrap();
        let partial = Model::load(path).unwrap();
        assert_eq!(partial.weights[0], [1.5, 2.5]);
        assert!(
            partial.weights[1..]
                .iter()
                .all(|weight| *weight == [0.0; 2])
        );

        std::fs::write(path, "not a model\n").unwrap();
        assert!(Model::load(path).is_err());
    }
}
