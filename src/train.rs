use crate::chess::Board;
use crate::eval::{Features, GROUPS, Model, feature_count, features};
use crate::pgn;

const SKIPPED_OPENING_PLIES: usize = 10;
const SAMPLE_EVERY_PLIES: usize = 3;
const VALIDATION_GAMES_ONE_IN: usize = 10;
const EPOCHS: usize = 20;
const BATCH_SIZE: usize = 4096;
const LEARNING_RATE: f32 = 0.002;
const WEIGHT_DECAY: f32 = 0.0001;
const MOMENTUM: f32 = 0.9;
const SCALE_MEMORY: f32 = 0.999;
const SHUFFLE_SEED: u64 = 1;

struct Sample {
    features: Features,
    white_score: f32,
}

fn samples_from(game: &pgn::Game) -> Vec<Sample> {
    let mut board = Board::new().expect("start position is valid");
    let mut samples = Vec::new();
    let mut after_capture = false;

    for (ply, san) in game.moves.iter().enumerate() {
        let Some(mv) = pgn::find_move(&mut board, san) else {
            return Vec::new();
        };
        let capture = mv.piece_taken.is_some();
        let quiet = !capture && !after_capture && !board.in_check(board.turn());

        if quiet && ply >= SKIPPED_OPENING_PLIES && ply % SAMPLE_EVERY_PLIES == 0 {
            samples.push(Sample {
                features: features(&board),
                white_score: game.white_score,
            });
        }

        if board.make_move(mv).is_err() {
            return Vec::new();
        }
        after_capture = capture;
    }

    samples
}

fn win_probability(model: &Model, sample: &Sample) -> f32 {
    1.0 / (1.0 + (-model.score(&sample.features)).exp())
}

fn loss(model: &Model, samples: &[Sample]) -> f64 {
    let total: f64 = samples
        .iter()
        .map(|sample| {
            let predicted = win_probability(model, sample).clamp(1e-6, 1.0 - 1e-6) as f64;
            let actual = sample.white_score as f64;
            -(actual * predicted.ln() + (1.0 - actual) * (1.0 - predicted).ln())
        })
        .sum();

    total / samples.len().max(1) as f64
}

fn shuffle(samples: &mut [Sample], state: &mut u64) {
    for last in (1..samples.len()).rev() {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        samples.swap(last, (*state % (last as u64 + 1)) as usize);
    }
}

struct Optimizer {
    average: Vec<[f32; 2]>,
    scale: Vec<[f32; 2]>,
    steps: i32,
}

impl Optimizer {
    fn new() -> Self {
        Self {
            average: vec![[0.0; 2]; feature_count()],
            scale: vec![[0.0; 2]; feature_count()],
            steps: 0,
        }
    }

    fn step(&mut self, model: &mut Model, batch: &[Sample]) {
        let mut gradient = vec![[0.0; 2]; model.weights.len()];

        for sample in batch {
            let error = win_probability(model, sample) - sample.white_score;
            let phase = sample.features.phase;

            for &(index, value) in &sample.features.values {
                gradient[index as usize][0] += error * value * phase;
                gradient[index as usize][1] += error * value * (1.0 - phase);
            }
        }

        self.steps += 1;
        let average_correction = 1.0 - MOMENTUM.powi(self.steps);
        let scale_correction = 1.0 - SCALE_MEMORY.powi(self.steps);

        for (index, weights) in model.weights.iter_mut().enumerate() {
            for part in 0..2 {
                let slope =
                    gradient[index][part] / batch.len() as f32 + WEIGHT_DECAY * weights[part];

                let average = &mut self.average[index][part];
                let scale = &mut self.scale[index][part];
                *average = MOMENTUM * *average + (1.0 - MOMENTUM) * slope;
                *scale = SCALE_MEMORY * *scale + (1.0 - SCALE_MEMORY) * slope * slope;

                weights[part] -= LEARNING_RATE * (*average / average_correction)
                    / ((*scale / scale_correction).sqrt() + 1e-8);
            }
        }
    }
}

pub fn train(pgn_path: &str, model_path: &str) -> Result<(), String> {
    let games = pgn::read_games(pgn_path)?;

    let mut training = Vec::new();
    let mut validation = Vec::new();
    let mut unreadable = 0;

    for (index, game) in games.iter().enumerate() {
        let samples = samples_from(game);
        if samples.is_empty() {
            unreadable += 1;
        } else if index % VALIDATION_GAMES_ONE_IN == 0 {
            validation.extend(samples);
        } else {
            training.extend(samples);
        }
    }

    println!(
        "{} games ({} skipped), {} training positions, {} validation positions",
        games.len(),
        unreadable,
        training.len(),
        validation.len(),
    );
    println!(
        "{} features in {} groups, {} weights",
        feature_count(),
        GROUPS.len(),
        feature_count() * 2
    );

    if training.is_empty() {
        return Err(format!("no usable games in {pgn_path}"));
    }

    let mut model = Model::zeros();
    let mut optimizer = Optimizer::new();
    let mut shuffle_state = SHUFFLE_SEED;

    for epoch in 0..=EPOCHS {
        println!(
            "epoch {epoch:>3}  training loss {:.4}  validation loss {:.4}",
            loss(&model, &training),
            loss(&model, &validation)
        );

        if epoch < EPOCHS {
            shuffle(&mut training, &mut shuffle_state);
            for batch in training.chunks(BATCH_SIZE) {
                optimizer.step(&mut model, batch);
            }
        }
    }

    model.save(model_path)?;
    println!("saved {model_path}, see the weights with: jerry show {model_path}");

    Ok(())
}
