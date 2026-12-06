//! `procedura`: headless generation and export.

#![expect(clippy::print_stdout, reason = "CLI output goes to stdout")]

use std::path::PathBuf;
use std::sync::Arc;

use clap::{Parser, Subcommand};
use color_eyre::eyre::{Result, WrapErr, bail};
use procedura_arch::build_meshes;
use procedura_core::{Document, Value};
use procedura_export::{Profile, export_glb};
use procedura_style_medieval::{HUT_TEMPLATE, HutGenerator, default_hut_recipe};
use tracing_subscriber::EnvFilter;

#[derive(Debug, Parser)]
#[command(name = "procedura", version, about = "ProceduraSuite building generator")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// List available templates and their parameters.
    Templates,
    /// Generate a building and write it as a binary glTF.
    Export {
        /// Template name, see `procedura templates`.
        #[arg(long, default_value = HUT_TEMPLATE)]
        template: String,
        /// Seed for hashed randomness.
        #[arg(long, default_value_t = 1)]
        seed: u32,
        /// Parameter override, repeatable: `--set width=7.5`.
        #[arg(long = "set", value_name = "KEY=VALUE")]
        overrides: Vec<String>,
        /// Output `.glb` path.
        #[arg(short, long)]
        output: PathBuf,
    },
}

fn main() -> Result<()> {
    color_eyre::install()?;
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn")))
        .with_writer(std::io::stderr)
        .init();
    match Cli::parse().command {
        Command::Templates => {
            let recipe = default_hut_recipe(1);
            println!("{HUT_TEMPLATE}");
            for (key, value) in &recipe.params {
                println!("  {key} = {value:?}");
            }
            Ok(())
        }
        Command::Export {
            template,
            seed,
            overrides,
            output,
        } => export(&template, seed, &overrides, &output),
    }
}

fn export(template: &str, seed: u32, overrides: &[String], output: &PathBuf) -> Result<()> {
    if template != HUT_TEMPLATE {
        bail!("unknown template `{template}`; run `procedura templates`");
    }
    let mut recipe = default_hut_recipe(seed);
    for entry in overrides {
        let Some((key, text)) = entry.split_once('=') else {
            bail!("expected KEY=VALUE, got `{entry}`")
        };
        if !recipe.params.contains_key(key) {
            bail!("unknown parameter `{key}`");
        }
        let value: f64 = text.parse().wrap_err_with(|| format!("`{text}` is not a number"))?;
        recipe.params.insert(key.to_owned(), Value::Float(value));
    }
    let document = Document::new(recipe, Arc::new(HutGenerator)).wrap_err("generation failed")?;
    let meshes = build_meshes(document.tree());
    let glb = export_glb(document.tree(), &meshes, Profile::GodotFpp).wrap_err("export failed")?;
    std::fs::write(output, &glb).wrap_err_with(|| format!("cannot write {}", output.display()))?;
    let triangles: usize = meshes.iter().map(|mesh| mesh.mesh.triangle_count()).sum();
    println!(
        "wrote {} ({} bytes, {triangles} triangles)",
        output.display(),
        glb.len()
    );
    Ok(())
}
