#![cfg_attr(coverage_nightly, feature(coverage_attribute))]

mod app;
mod catalog;
mod cli;
mod config;
mod core;

use cli::interaction::InteractionMode;
use cli::{Cli, Commands};
use config::load_config;

use catalog::io::{
    CatalogTransaction, catalog_path as resolve_catalog_path, load_catalog, save_catalog,
};

use catalog::types::AliasCatalog;
use core::Outcome;

use app::CommandOutcome;
use app::add::handle_add;
use app::disable::handle_disable;
use app::doctor::handle_doctor;
use app::edit::handle_edit;
use app::enable::handle_enable;
use app::file_path::{CatalogPathDecision, determine_catalog_path};
use app::import::handle_import;
use app::init::handle_init;
use app::list::handle_list;
use app::remove::handle_remove;
use app::rename::handle_rename;
use app::sync::{handle_shell_sync, handle_sync};

use app::shell::{DEFAULT_SHELL, determine_shell};

use log::{LevelFilter, debug};

#[cfg_attr(coverage_nightly, coverage(off))]
fn main() {
    let cli = Cli::parse();
    if let Err(error) = cli.validate_prompt_controls() {
        error.exit();
    }
    let quiet = cli.quiet;
    let interaction_mode = if cli.yes {
        InteractionMode::Yes
    } else if cli.no {
        InteractionMode::No
    } else if cli.no_input {
        InteractionMode::NoInput
    } else {
        InteractionMode::Interactive
    };

    let config_result = match &cli.command {
        // The generated script exports this path for later commands. The file may not exist yet.
        Commands::Init(cmd) if cmd.config.is_some() => Ok(config::LoadedConfig::default()),
        _ => load_config(),
    };
    let loaded_config = match config_result {
        Ok(config) => config,
        Err(error) => {
            eprintln!("ERROR: {error:#}");
            std::process::exit(1);
        }
    };
    let config = loaded_config.config;
    let color_mode = cli.color.unwrap_or(config.color);

    let level = if cli.quiet {
        LevelFilter::Error
    } else if cli.verbose {
        LevelFilter::Info
    } else if cli.debug {
        LevelFilter::Debug
    } else {
        LevelFilter::Warn
    };

    env_logger::Builder::new()
        .format_timestamp(None)
        .format_target(false)
        .filter_level(level)
        .parse_default_env()
        .write_style(color_mode.write_style())
        .init();

    for warning in loaded_config.warnings {
        log::warn!("{warning}");
    }
    let colors_enabled = color_mode.enabled();

    let mut catalog = AliasCatalog::new();
    let mut catalog_path = None;
    let mut catalog_transaction = None;
    let mut shell = DEFAULT_SHELL;

    let is_doctor = matches!(&cli.command, Commands::Doctor(_));

    if !matches!(cli.command, Commands::Init(_)) {
        shell = determine_shell();
        debug!("Determined shell: {}", shell);

        catalog_path = match determine_catalog_path(interaction_mode, cli.command.mutates_catalog())
        {
            CatalogPathDecision::Use(path) => path,
            CatalogPathDecision::Decline => {
                if !quiet {
                    println!("Catalog path was declined. No changes made.");
                }
                return;
            }
        };
        debug!("Using catalog path: {:?}", catalog_path);

        let mut resolved_catalog_path = match resolve_catalog_path(catalog_path.as_ref()) {
            Ok(path) => path,
            Err(error) => {
                eprintln!("ERROR: {error:#}");
                std::process::exit(1);
            }
        };
        if cli.command.mutates_catalog() {
            let transaction = match CatalogTransaction::begin(&resolved_catalog_path) {
                Ok(transaction) => transaction,
                Err(error) => {
                    eprintln!("ERROR: {error:#}");
                    std::process::exit(1);
                }
            };
            resolved_catalog_path = transaction.path().clone();
            catalog_transaction = Some(transaction);
        }
        catalog_path = Some(resolved_catalog_path.clone());
        catalog = match load_catalog(&resolved_catalog_path) {
            Ok(catalog) => catalog,
            Err(error) => {
                eprintln!(
                    "ERROR: Could not load catalog '{}': {error}",
                    resolved_catalog_path.display()
                );
                std::process::exit(1);
            }
        };
        debug!("Loaded catalog: {:?}", catalog);
    }

    let result = match cli.command {
        Commands::Add(cmd) => {
            handle_add(&mut catalog, cmd, &shell, interaction_mode).map(CommandOutcome::from)
        }
        Commands::Remove(cmd) => handle_remove(&mut catalog, cmd, interaction_mode),
        Commands::List(cmd) => {
            handle_list(&catalog, cmd, &shell, &config, colors_enabled).map(CommandOutcome::from)
        }
        Commands::Rename(cmd) => handle_rename(&mut catalog, cmd),
        Commands::Edit(cmd) => handle_edit(&mut catalog, cmd, &shell).map(CommandOutcome::from),
        Commands::Import(cmd) => handle_import(&mut catalog, cmd, interaction_mode),
        Commands::Enable(cmd) => handle_enable(&mut catalog, cmd),
        Commands::Disable(cmd) => handle_disable(&mut catalog, cmd),
        Commands::Doctor(_) => handle_doctor(&catalog, &shell, quiet).map(CommandOutcome::from),
        Commands::Sync(_) => handle_sync().map(CommandOutcome::from),
        Commands::ShellSync(cmd) => {
            print!("{}", handle_shell_sync(&catalog, &shell, cmd));
            Ok(CommandOutcome::from(Outcome::NoChanges))
        }
        Commands::Init(cmd) => {
            let content = handle_init(cmd);
            debug!("Generated init script content");
            println!("{}", content);
            Ok(CommandOutcome::from(Outcome::NoChanges))
        }
    };

    match result {
        Ok(CommandOutcome { outcome, message }) => {
            match outcome {
                Outcome::NoChanges => debug!("No changes made to catalog or shell."),
                Outcome::CatalogChanged => {
                    if let Err(error) = resolve_catalog_path(catalog_path.as_ref())
                        .and_then(|path| save_catalog(&mut catalog, &path))
                    {
                        eprintln!("ERROR: {error:#}");
                        std::process::exit(1);
                    }
                    debug!("New catalog saved.");
                }
            }

            if let Some(message) = message
                && !quiet
            {
                println!("{message}");
            }
        }
        Err(error) => {
            debug!("An error occurred during command execution.");
            if !is_doctor {
                eprintln!("ERROR: {error}");
            }
            std::process::exit(1);
        }
    }
    drop(catalog_transaction);
}
