//! Emit one demo verdict record.
//!
//! ```sh
//! cargo run --example emit_demo
//! ```

use verdict_weight::{Coverage, Outcome, WeightRun};

fn main() {
    let run = WeightRun {
        session_id: [0x11; 32],
        journal_head: [0x22; 32],
        actors: vec![7],
        changed_regions: vec![(0, 4096, [0x33; 32], [0x44; 32])],
        coverage: Coverage {
            checked: 4096,
            total: 8192,
        },
        outcome: Outcome::Accepted,
        started_ms: 1_700_000_000_000,
        ended_ms: 1_700_000_000_500,
    };
    println!("{}", run.to_verdict_record().expect("valid run"));
}
