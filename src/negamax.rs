use crate::chess::{Board, Move, MoveKind, Piece};
use crate::eval::Model;
use std::time::{Duration, Instant};

const MATE_SCORE: f32 = 1000.0;
const MATE_THRESHOLD: f32 = 900.0;
const TABLE_ENTRIES: usize = 1 << 19;
const MAX_PLY: usize = 64;
const NULL_MOVE_MIN_DEPTH: u32 = 3;
const NULL_MOVE_REDUCTION: u32 = 2;
const NULL_WINDOW: f32 = 0.001;
const VICTIM_ORDER: &str = "QRBNP";
const REDUCTION_MIN_DEPTH: u32 = 3;
const REDUCTION_AFTER_MOVES: usize = 3;
const BIGGER_REDUCTION_AFTER_MOVES: usize = 8;
const BIGGER_REDUCTION_MIN_DEPTH: u32 = 6;

type MoveId = ((u8, u8), (u8, u8), MoveKind);

const CLOCK_CHECK_INTERVAL: u64 = 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Limit {
    Depth(u32),
    Time(Duration),
}

impl Limit {
    pub fn parse(text: &str) -> Result<Self, String> {
        let bad = || format!("bad limit {text}, use a depth like 6 or a time like 500ms");
        match text.strip_suffix("ms") {
            Some(millis) => millis
                .parse()
                .map(|millis| Limit::Time(Duration::from_millis(millis)))
                .map_err(|_| bad()),
            None => text.parse().map(Limit::Depth).map_err(|_| bad()),
        }
    }
}

fn id(mv: &Move) -> MoveId {
    (mv.from, mv.to, mv.kind)
}

#[derive(Clone, Copy, PartialEq)]
enum Bound {
    Exact,
    Lower,
    Upper,
}

#[derive(Clone, Copy)]
struct Entry {
    hash: u64,
    depth: u32,
    score: f32,
    bound: Bound,
    best: Option<MoveId>,
}

fn victim_order(mv: &Move) -> usize {
    mv.piece_taken
        .and_then(|piece| VICTIM_ORDER.find(piece.symbol().to_ascii_uppercase()))
        .unwrap_or(VICTIM_ORDER.len())
}

fn is_loud(mv: &Move) -> bool {
    mv.piece_taken.is_some() || matches!(mv.kind, MoveKind::Promotion(_))
}

fn has_a_piece_besides_pawns(board: &Board) -> bool {
    board.pieces().any(|(_, _, piece)| {
        piece.color() == Some(board.turn())
            && !matches!(
                piece,
                Piece::WhitePawn | Piece::BlackPawn | Piece::WhiteKing | Piece::BlackKing
            )
    })
}

pub struct Search<'a> {
    model: &'a Model,
    table: Vec<Option<Entry>>,
    killers: [[Option<MoveId>; 2]; MAX_PLY],
    history: [[u32; 64]; 13],
    pub nodes: u64,
    pub depth_reached: u32,
    deadline: Option<Instant>,
    stopped: bool,
}

impl<'a> Search<'a> {
    pub fn new(model: &'a Model) -> Self {
        Self {
            model,
            table: vec![None; TABLE_ENTRIES],
            killers: [[None; 2]; MAX_PLY],
            history: [[0; 64]; 13],
            nodes: 0,
            depth_reached: 0,
            deadline: None,
            stopped: false,
        }
    }

    fn out_of_time(&mut self) -> bool {
        if !self.stopped && self.nodes % CLOCK_CHECK_INTERVAL == 0 {
            self.stopped = self
                .deadline
                .is_some_and(|deadline| Instant::now() >= deadline);
        }
        self.stopped
    }

    fn lookup(&self, hash: u64) -> Option<Entry> {
        self.table[hash as usize % TABLE_ENTRIES].filter(|entry| entry.hash == hash)
    }

    fn store(&mut self, hash: u64, depth: u32, score: f32, bound: Bound, best: Option<MoveId>) {
        if score.abs() < MATE_THRESHOLD {
            self.table[hash as usize % TABLE_ENTRIES] = Some(Entry {
                hash,
                depth,
                score,
                bound,
                best,
            });
        }
    }

    fn remember_killer(&mut self, ply: usize, killer: MoveId) {
        if ply < MAX_PLY && self.killers[ply][0] != Some(killer) {
            self.killers[ply][1] = self.killers[ply][0];
            self.killers[ply][0] = Some(killer);
        }
    }

    fn history_of(&mut self, mv: &Move) -> &mut u32 {
        &mut self.history[mv.piece_moved as usize][mv.to.0 as usize * 8 + mv.to.1 as usize]
    }

    fn ordered_moves(&mut self, board: &mut Board, ply: usize, first: Option<MoveId>) -> Vec<Move> {
        let killers = self.killers.get(ply).copied().unwrap_or_default();
        let mut moves = board.legal_moves();

        moves.sort_by_key(|mv| {
            let id = Some(id(mv));
            if id == first {
                (0, 0)
            } else if mv.piece_taken.is_some() {
                (1 + victim_order(mv), 0)
            } else if killers.contains(&id) {
                (10, 0)
            } else {
                (11, u32::MAX - *self.history_of(mv))
            }
        });

        moves
    }

    pub fn quiescence(&mut self, board: &mut Board, ply: usize, mut alpha: f32, beta: f32) -> f32 {
        self.nodes += 1;

        if self.out_of_time() || board.is_insufficient_material() {
            return 0.0;
        }

        let in_check = board.in_check(board.turn());

        if !in_check {
            let stand_pat = self.model.score_for_side_to_move(board);
            if stand_pat >= beta {
                return beta;
            }
            alpha = alpha.max(stand_pat);
        }

        let moves = self.ordered_moves(board, MAX_PLY, None);

        if moves.is_empty() {
            return if in_check {
                -(MATE_SCORE - ply as f32)
            } else {
                0.0
            };
        }

        for mv in moves.into_iter().filter(|mv| in_check || is_loud(mv)) {
            board.make_move(mv).expect("legal move is on the board");
            let score = -self.quiescence(board, ply + 1, -beta, -alpha);
            board.undo_move(mv).expect("legal move is on the board");

            if score >= beta {
                return beta;
            }
            alpha = alpha.max(score);
        }

        alpha
    }

    pub fn negamax(
        &mut self,
        board: &mut Board,
        depth: u32,
        ply: usize,
        mut alpha: f32,
        beta: f32,
        null_move_allowed: bool,
    ) -> f32 {
        if board.repetitions() >= 2 || board.is_insufficient_material() {
            return 0.0;
        }

        if depth == 0 {
            return self.quiescence(board, ply, alpha, beta);
        }

        self.nodes += 1;
        if self.out_of_time() {
            return 0.0;
        }
        let hash = board.hash();
        let entry = self.lookup(hash);

        if let Some(entry) = entry.filter(|entry| entry.depth >= depth) {
            match entry.bound {
                Bound::Exact => return entry.score,
                Bound::Lower if entry.score >= beta => return beta,
                Bound::Upper if entry.score <= alpha => return alpha,
                _ => {}
            }
        }

        let table_move = entry.and_then(|entry| entry.best);
        let moves = self.ordered_moves(board, ply, table_move);
        let in_check = board.in_check(board.turn());

        if moves.is_empty() {
            return if in_check {
                -(MATE_SCORE - ply as f32)
            } else {
                0.0
            };
        }

        if board.halfmove_clock() >= 100 {
            return 0.0;
        }

        if null_move_allowed
            && depth >= NULL_MOVE_MIN_DEPTH
            && !in_check
            && beta.abs() < MATE_THRESHOLD
            && has_a_piece_besides_pawns(board)
        {
            let en_passant = board.make_null_move();
            let score = -self.negamax(
                board,
                depth - 1 - NULL_MOVE_REDUCTION,
                ply + 1,
                -beta,
                -beta + NULL_WINDOW,
                false,
            );
            board.undo_null_move(en_passant);

            if self.stopped {
                return 0.0;
            }
            if score >= beta {
                return beta;
            }
        }

        let mut best = None;
        let killers = self.killers.get(ply).copied().unwrap_or_default();

        for (index, mv) in moves.into_iter().enumerate() {
            board.make_move(mv).expect("legal move is on the board");

            let score = if index == 0 {
                -self.negamax(board, depth - 1, ply + 1, -beta, -alpha, true)
            } else {
                let reducible = depth >= REDUCTION_MIN_DEPTH
                    && index >= REDUCTION_AFTER_MOVES
                    && !is_loud(&mv)
                    && !killers.contains(&Some(id(&mv)))
                    && !in_check
                    && !board.in_check(board.turn());
                let bigger = depth >= BIGGER_REDUCTION_MIN_DEPTH
                    && index >= BIGGER_REDUCTION_AFTER_MOVES;
                let reduction = match (reducible, bigger) {
                    (false, _) => 0,
                    (true, false) => 1,
                    (true, true) => 2,
                };

                let mut score = -self.negamax(
                    board,
                    depth - 1 - reduction,
                    ply + 1,
                    -alpha - NULL_WINDOW,
                    -alpha,
                    true,
                );
                if score > alpha && reduction > 0 {
                    score = -self.negamax(
                        board,
                        depth - 1,
                        ply + 1,
                        -alpha - NULL_WINDOW,
                        -alpha,
                        true,
                    );
                }
                if score > alpha && score < beta {
                    score = -self.negamax(board, depth - 1, ply + 1, -beta, -alpha, true);
                }
                score
            };

            board.undo_move(mv).expect("legal move is on the board");

            if self.stopped {
                return 0.0;
            }
            if score >= beta {
                if mv.piece_taken.is_none() {
                    self.remember_killer(ply, id(&mv));
                    let bonus = self.history_of(&mv).saturating_add(depth * depth);
                    *self.history_of(&mv) = bonus;
                }
                self.store(hash, depth, beta, Bound::Lower, Some(id(&mv)));
                return beta;
            }

            if score > alpha {
                alpha = score;
                best = Some(id(&mv));
            }
        }

        let bound = if best.is_some() {
            Bound::Exact
        } else {
            Bound::Upper
        };
        self.store(hash, depth, alpha, bound, best.or(table_move));

        alpha
    }

    fn root(
        &mut self,
        board: &mut Board,
        depth: u32,
        first: Option<MoveId>,
    ) -> Option<(Move, f32)> {
        let mut best = None;
        let mut alpha = f32::NEG_INFINITY;

        for mv in self.ordered_moves(board, 0, first) {
            board.make_move(mv).expect("legal move is on the board");
            let score = -self.negamax(board, depth - 1, 1, f32::NEG_INFINITY, -alpha, true);
            board.undo_move(mv).expect("legal move is on the board");

            if self.stopped {
                break;
            }
            if best.is_none() || score > alpha {
                alpha = score;
                best = Some((mv, score));
            }
        }

        best
    }

    pub fn best_move(&mut self, board: &mut Board, max_depth: u32) -> Option<(Move, f32)> {
        self.best_move_within(board, Limit::Depth(max_depth))
    }

    pub fn best_move_within(&mut self, board: &mut Board, limit: Limit) -> Option<(Move, f32)> {
        self.killers = [[None; 2]; MAX_PLY];
        self.history = [[0; 64]; 13];
        self.nodes = 0;
        self.depth_reached = 0;
        self.deadline = None;
        self.stopped = false;

        let started = Instant::now();
        let (max_depth, budget) = match limit {
            Limit::Depth(depth) => (depth.max(1), None),
            Limit::Time(budget) => (MAX_PLY as u32, Some(budget)),
        };

        let mut best = None;

        for depth in 1..=max_depth {
            let first = best.as_ref().map(|(mv, _)| id(mv));
            let found = self.root(board, depth, first);

            // A cut-short depth still tried the previous best move first, so
            // anything it found is at least as good as what we had.
            if found.is_some() {
                best = found;
            }
            if self.stopped {
                break;
            }
            self.depth_reached = depth;

            match best {
                Some((_, score)) if score.abs() < MATE_THRESHOLD => {}
                _ => break,
            }

            // The first depth always finishes, so there is always a move to play.
            // After that, don't start a depth that is unlikely to finish.
            if let Some(budget) = budget {
                if started.elapsed() * 2 >= budget {
                    break;
                }
                self.deadline = Some(started + budget);
            }
        }

        self.deadline = None;
        self.stopped = false;
        best
    }
}

pub fn best_move(board: &mut Board, model: &Model, depth: u32) -> Option<(Move, f32)> {
    Search::new(model).best_move(board, depth)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pgn;

    fn material_model() -> Model {
        let mut model = Model::zeros();
        for (slot, weight) in [1.0, 3.0, 3.0, 5.0, 9.0].into_iter().enumerate() {
            model.set("material", slot, weight);
        }
        model
    }

    fn board_after(moves: &[&str]) -> Board {
        let mut board = Board::new().unwrap();
        for san in moves {
            pgn::play(&mut board, san).unwrap();
        }
        board
    }

    #[test]
    fn finds_mate_in_one() {
        let mut board = board_after(&["f3", "e5", "g4"]);
        let (mv, score) = best_move(&mut board, &material_model(), 2).unwrap();

        assert_eq!(mv.to_string(), "d8h4");
        assert_eq!(score, MATE_SCORE - 1.0);
    }

    #[test]
    fn finds_scholars_mate_at_depth_one() {
        let mut board = board_after(&["e4", "e5", "Bc4", "Nc6", "Qh5", "Nf6"]);
        let (mv, score) = best_move(&mut board, &material_model(), 1).unwrap();

        assert_eq!(mv.to_string(), "h5f7");
        assert_eq!(score, MATE_SCORE - 1.0);
    }

    #[test]
    fn takes_a_hanging_queen_and_keeps_its_own() {
        let mut board = board_after(&["e4", "e5", "Qg4", "d6", "Qg5"]);
        let (mv, score) = best_move(&mut board, &material_model(), 3).unwrap();

        assert_eq!(mv.to_string(), "d8g5");
        assert_eq!(score, 9.0);
    }

    #[test]
    fn repeated_position_scores_as_a_draw() {
        let queen_up = ["e4", "e5", "Qg4", "d6", "Qg5", "Qxg5"];
        let model = material_model();

        let mut fresh = board_after(&queen_up);
        assert_eq!(
            Search::new(&model).negamax(&mut fresh, 2, 0, f32::NEG_INFINITY, f32::INFINITY, true),
            -9.0
        );

        let mut repeated = board_after(&[&queen_up[..], &["Nf3", "Qd8", "Ng1", "Qg5"]].concat());
        assert_eq!(repeated.repetitions(), 2);
        assert_eq!(
            Search::new(&model).negamax(
                &mut repeated,
                2,
                0,
                f32::NEG_INFINITY,
                f32::INFINITY,
                true
            ),
            0.0
        );
    }

    #[test]
    fn winning_side_avoids_repeating() {
        let mut board = board_after(&["e4", "e5", "Qg4", "d6", "Qg5", "Qxg5", "Nf3", "Qd8", "Ng1"]);
        let (mv, score) = best_move(&mut board, &material_model(), 2).unwrap();

        assert_ne!(mv.to_string(), "d8g5");
        assert!(score >= 9.0);
    }

    #[test]
    fn quiescence_sees_the_recapture_past_the_horizon() {
        let mut board = board_after(&["e4", "d5", "Qh5", "Nf6"]);
        let model = material_model();

        let (mv, score) = best_move(&mut board, &model, 1).unwrap();
        assert_ne!(mv.to_string(), "h5f7");
        assert_ne!(mv.to_string(), "h5h7");
        assert!(score <= 1.0);
    }

    #[test]
    fn quiescence_scores_a_quiet_position_as_the_evaluation() {
        let mut board = board_after(&["e4", "e5", "Nf3", "Nc6"]);
        let model = material_model();

        assert_eq!(
            Search::new(&model).quiescence(&mut board, 0, f32::NEG_INFINITY, f32::INFINITY),
            model.score_for_side_to_move(&board)
        );
    }

    #[test]
    fn quiescence_searches_every_reply_when_in_check() {
        let model = material_model();

        let mut mated = board_after(&["f3", "e5", "g4", "Qh4#"]);
        assert_eq!(
            Search::new(&model).quiescence(&mut mated, 3, f32::NEG_INFINITY, f32::INFINITY),
            -(MATE_SCORE - 3.0)
        );

        let mut checked = board_after(&["e4", "f5", "Qh5+"]);
        assert_eq!(
            Search::new(&model).quiescence(&mut checked, 0, f32::NEG_INFINITY, f32::INFINITY),
            0.0
        );
    }

    #[test]
    fn a_reused_search_gives_the_same_answer() {
        let model = material_model();
        let mut search = Search::new(&model);
        let mut board = board_after(&["e4", "e5", "Qg4", "d6", "Qg5"]);

        let first = search.best_move(&mut board, 4).unwrap();
        let second = search.best_move(&mut board, 4).unwrap();
        assert_eq!(first.0.to_string(), "d8g5");
        assert_eq!(first.0, second.0);
        assert_eq!(first.1, second.1);
    }

    #[test]
    fn deeper_search_still_finds_a_forced_mate() {
        let mut board = board_after(&["e4", "e5", "Qh5", "Nc6", "Bc4", "Nf6", "Qxf7#"]);
        assert!(best_move(&mut board, &material_model(), 4).is_none());

        let mut board = board_after(&["e4", "e5", "Qh5", "Nc6", "Bc4", "Nf6"]);
        let (mv, score) = best_move(&mut board, &material_model(), 6).unwrap();
        assert_eq!(mv.to_string(), "h5f7");
        assert_eq!(score, MATE_SCORE - 1.0);

        let mut board = board_after(&["e4", "e5", "Qh5", "Nc6", "Bc4"]);
        let (mv, score) = best_move(&mut board, &material_model(), 5).unwrap();
        assert!(score.abs() < MATE_THRESHOLD);
        let after = mv.to_string();
        let mut replied = board_after(&["e4", "e5", "Qh5", "Nc6", "Bc4", after.as_str()]);
        let (_, reply_score) = best_move(&mut replied, &material_model(), 2).unwrap();
        assert!(reply_score < MATE_THRESHOLD);
    }

    #[test]
    fn search_leaves_the_board_unchanged() {
        let mut deep = board_after(&["e4", "e5", "Nf3", "Nc6", "Bc4", "Bc5"]);
        let before_hash = deep.hash();
        best_move(&mut deep, &material_model(), 5);
        assert_eq!(deep.hash(), before_hash);

        let mut board = board_after(&["e4", "e5", "Nf3"]);
        let before = board.to_string();

        best_move(&mut board, &material_model(), 3);
        assert_eq!(board.to_string(), before);
    }

    #[test]
    fn limit_parses_depths_and_times() {
        assert_eq!(Limit::parse("6"), Ok(Limit::Depth(6)));
        assert_eq!(
            Limit::parse("250ms"),
            Ok(Limit::Time(Duration::from_millis(250)))
        );
        assert!(Limit::parse("fast").is_err());
    }

    #[test]
    fn a_time_limit_stops_the_search_and_still_gives_a_move() {
        let model = material_model();
        let mut search = Search::new(&model);
        let mut board = board_after(&["e4", "e5", "Nf3", "Nc6", "Bc4", "Bc5"]);
        let before = board.hash();

        let started = Instant::now();
        let found = search.best_move_within(&mut board, Limit::Time(Duration::from_millis(50)));

        assert!(found.is_some());
        assert!(search.depth_reached >= 1);
        assert!(started.elapsed() < Duration::from_millis(1000));
        assert_eq!(board.hash(), before);
    }

    #[test]
    fn a_time_limit_searches_deeper_with_fewer_pieces() {
        let model = material_model();
        let budget = Limit::Time(Duration::from_millis(100));

        let mut search = Search::new(&model);
        let mut opening = board_after(&["e4", "e5", "Nf3", "Nc6", "Bc4", "Bc5"]);
        search.best_move_within(&mut opening, budget);
        let opening_depth = search.depth_reached;

        let mut search = Search::new(&model);
        let mut endgame = Board::from_fen("8/5k2/8/3p4/8/2P5/5K2/8 w - - 0 1").unwrap();
        search.best_move_within(&mut endgame, budget);

        assert!(search.depth_reached > opening_depth);
    }

    #[test]
    fn no_move_when_the_game_is_over() {
        let mut board = board_after(&["f3", "e5", "g4", "Qh4#"]);
        assert!(best_move(&mut board, &material_model(), 3).is_none());
    }
}
