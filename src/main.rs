//! ouroboros-rs CLI entry point.

use clap::{Parser, Subcommand};
use ouroboros_rs::config::OuroborosConfig;

#[derive(Parser)]
#[command(
    name = "ouroboros-rs",
    version,
    about = "Spec-driven evolutionary workflow engine"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start a new interview session to crystallize requirements.
    Interview {
        /// Project description or initial prompt.
        #[arg(short, long)]
        prompt: Option<String>,

        /// Use brownfield mode (existing codebase).
        #[arg(long)]
        brownfield: bool,

        /// Ambiguity threshold (default: 0.2).
        #[arg(long, default_value = "0.2")]
        threshold: f64,
    },

    /// Run the evolutionary loop on an existing seed.
    Evolve {
        /// Path to seed JSON file.
        #[arg(short, long)]
        seed: String,

        /// Maximum generations (default: 30).
        #[arg(long, default_value = "30")]
        max_generations: u32,

        /// Database path for event store.
        #[arg(long, default_value = "ouroboros_events.db")]
        db: String,
    },

    /// Evaluate artifacts against a seed specification.
    Evaluate {
        /// Path to seed JSON file.
        #[arg(short, long)]
        seed: String,

        /// Path to artifacts to evaluate.
        #[arg(short, long)]
        artifacts: String,
    },

    /// Show configuration.
    Config,

    /// Show version and system info.
    Info,
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Interview {
            prompt,
            brownfield,
            threshold,
        } => {
            println!("Starting interview session...");
            println!("  Mode: {}", if brownfield { "brownfield" } else { "greenfield" });
            println!("  Threshold: {threshold}");
            if let Some(p) = &prompt {
                println!("  Prompt: {p}");
            }
            println!("\nNote: Connect an LLM provider to run interactive interviews.");
            println!("Implement the LlmAdapter trait for your provider.");
        }
        Commands::Evolve {
            seed,
            max_generations,
            db,
        } => {
            println!("Starting evolutionary loop...");
            println!("  Seed: {seed}");
            println!("  Max generations: {max_generations}");
            println!("  Database: {db}");
            println!("\nNote: Connect an LLM provider to run the evolution loop.");
        }
        Commands::Evaluate { seed, artifacts } => {
            println!("Evaluating artifacts...");
            println!("  Seed: {seed}");
            println!("  Artifacts: {artifacts}");
            println!("\nNote: Connect an LLM provider for semantic and consensus evaluation.");
        }
        Commands::Config => {
            let config = OuroborosConfig::default();
            println!("Default Configuration:");
            println!(
                "{}",
                serde_json::to_string_pretty(&config).unwrap()
            );
        }
        Commands::Info => {
            println!("ouroboros-rs v{}", env!("CARGO_PKG_VERSION"));
            println!("Spec-driven evolutionary workflow engine");
            println!("Inspired by ouroboros (Python). Reimplemented from scratch in Rust.");
            println!("\nRepository: https://github.com/JSLEEKR/ouroboros-rs");
            println!("Original:   https://github.com/Q00/ouroboros");
        }
    }
}
