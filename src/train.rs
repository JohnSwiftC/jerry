use crate::chess::Board;
use crate::eval::{FEATURES, Model, features};
use crate::pgn;

const SKIPPED_OPENING_PLIES: usize = 10;
const VALIDATION_GAMES_ONE_IN: usize = 10;
const EPOCHS: usize = 400;
const LEARNING_RATE: f32 = 0.5;

struct Sample {
    features: Vec<f32>,
    white_score: f32,
}

fn samples_from(game: &pgn::Game) -> Vec<Sample> {
    let mut board = Board::new().expect("start position is valid");
    let mut samples = Vec::new();

    for (ply, san) in game.moves.iter().enumerate() {
        if pgn::play(&mut board, san).is_err() {
            return Vec::new();
        }

        if ply >= SKIPPED_OPENING_PLIES {
            samples.push(Sample {
                features: features(&board),
                white_score: game.white_score,
            });
        }
    }

    samples
}

fn win_probability(model: &Model, sample: &Sample) -> f32 {
    1.0 / (1.0 + (-model.score(&sample.features)).exp())
}

fn loss(model: &Model, samples: &[Sample]) -> f32 {
    let total: f32 = samples
        .iter()
        .map(|sample| {
            let predicted = win_probability(model, sample).clamp(1e-6, 1.0 - 1e-6);
            -(sample.white_score * predicted.ln()
                + (1.0 - sample.white_score) * (1.0 - predicted).ln())
        })
        .sum();

    total / samples.len().max(1) as f32
}

fn gradient_step(model: &mut Model, samples: &[Sample]) {
    let mut gradient = vec![0.0; model.weights.len()];

    for sample in samples {
        let error = win_probability(model, sample) - sample.white_score;
        for (slot, value) in gradient.iter_mut().zip(&sample.features) {
            *slot += error * value;
        }
    }

    for (weight, slope) in model.weights.iter_mut().zip(&gradient) {
        *weight -= LEARNING_RATE * slope / samples.len() as f32;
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
        "{} games ({} skipped), {} training positions, {} validation positions, {} features",
        games.len(),
        unreadable,
        training.len(),
        validation.len(),
        FEATURES.len()
    );

    if training.is_empty() {
        return Err(format!("no usable games in {pgn_path}"));
    }

    let mut model = Model::zeros();

    for epoch in 0..=EPOCHS {
        if epoch % (EPOCHS / 10) == 0 {
            println!(
                "epoch {epoch:>4}  training loss {:.4}  validation loss {:.4}",
                loss(&model, &training),
                loss(&model, &validation)
            );
        }
        gradient_step(&mut model, &training);
    }

    for ((name, _), weight) in FEATURES.iter().zip(&model.weights) {
        println!("{name:<22}{weight:>8.3}");
    }

    model.save(model_path)?;
    println!("saved {model_path}");

    Ok(())
}
