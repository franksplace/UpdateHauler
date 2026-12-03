use anyhow::{Context, Result};
use std::env;
use std::sync::OnceLock;

use clap::{CommandFactory, Parser};
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap_complete::{Shell, generate};
use updatehauler::config::{Config, has_path_traversal, validate_schedule_value};
use updatehauler::insights::Insights;
use updatehauler::logger::Logger;
use updatehauler::scheduler::Scheduler;
use updatehauler::self_install::SelfInstaller;
use updatehauler::{
    plugins::BrewPlugin, plugins::CargoPlugin, plugins::DenoPlugin, plugins::DockerPlugin,
    plugins::FlatpakPlugin, plugins::GemPlugin, plugins::GoPlugin, plugins::NpmPlugin,
    plugins::NvimPlugin, plugins::OsPlugin, plugins::PipPlugin, plugins::PluginRegistry,
    plugins::RunPlugin, plugins::RustupPlugin, plugins::SnapPlugin, plugins::UvPlugin,
    plugins::VscodePlugin, plugins::YarnPlugin, register_plugins,
};

fn get_help_text() -> &'static str {
    static HELP_TEXT: OnceLock<String> = OnceLock::new();
    HELP_TEXT.get_or_init(build_help_text)
}

fn build_help_text() -> String {
    r#"
 EXAMPLES:
   updatehauler                                            # Run all default actions
   updatehauler brew                                       # Update brew
   updatehauler brew --brew-save                           # Save brew packages
   updatehauler brew --brew-save --brew-sudo               # Save brew with sudo
   updatehauler brew --brew-save --brew-save-file ./Brewfile # Brew save to file
   updatehauler cargo --cargo-save                         # Save cargo packages
   updatehauler npm --npm-save                             # Save npm packages
   updatehauler --save brew cargo                          # Save brew and cargo
   updatehauler --save                                     # Save all plugins that support save
   updatehauler --save brew cargo --brew-no-save           # Save cargo only (skip brew)
   updatehauler run --cmd "echo hello"                     # Run arbitrary command
   updatehauler schedule enable                            # Enable daily updates at 2 AM
   updatehauler schedule enable --sched-hour 3 --sched-minute 30 # Enable at custom time
   updatehauler schedule disable                           # Disable scheduled updates
   updatehauler schedule check                             # Check scheduling status
   updatehauler config init                                # Generate config file
   updatehauler config compare                             # Compare config with defaults
   updatehauler config merge                               # Interactive merge config
   updatehauler --debug brew --brew-save                   # Run with debug output
   updatehauler --dry-run os brew cargo                    # Dry-run update for multiple plugins
   updatehauler --dry-run brew --brew-save                 # Dry-run save for brew
   updatehauler --list-plugins                             # List all plugins and status
   updatehauler install-completions bash zsh               # Install shell completions

FLAGS:
   Any --<plugin>-<action> flag can be negated with --<plugin>-no-<action>
   (e.g., --brew-no-save, --cargo-no-update, --npm-no-restore).
   Negated flags are hidden from --help but still accepted.
"#
    .to_string()
}

fn create_plugin_registry() -> PluginRegistry<'static> {
    let mut registry = PluginRegistry::new();
    register_plugins!(
        registry,
        BrewPlugin,
        CargoPlugin,
        DenoPlugin,
        DockerPlugin,
        FlatpakPlugin,
        GemPlugin,
        GoPlugin,
        NpmPlugin,
        NvimPlugin,
        OsPlugin,
        PipPlugin,
        RunPlugin,
        RustupPlugin,
        SnapPlugin,
        UvPlugin,
        VscodePlugin,
        YarnPlugin,
    );
    registry
}

fn generate_custom_bash_completion(config: &Config) -> String {
    format!(
        r#"#!/usr/bin/env bash
# Bash completion for {app_name}

_{app_name}() {{
    local cur prev words cword
    local plugins="brew cargo deno docker flatpak gem go npm nvim os pip run rustup snap uv vscode yarn"
    local plugin_actions_brew="update save restore list outdated upgrade-pinned"
    local plugin_actions_cargo="update save restore list outdated"
    local plugin_actions_npm="update save restore"
    local plugin_actions_pip="update save restore"
    local plugin_actions_uv="update save restore list uvx"
    local plugin_actions_nvim="update save restore list clean health"
    local plugin_actions_gem="update save restore"
    local plugin_actions_go="update save restore"
    local plugin_actions_yarn="update save restore"
    local plugin_actions_default="update"
    local global_commands="schedule config install update remove install-completions trim-logfile"
    local schedule_actions="enable disable check"
    local config_actions="init compare merge"
    local shell_types="bash zsh fish powershell elvish"
    local global_flags="--debug --no-debug --datetime --no-datetime --header --no-header --color --no-color --logfile-only --dry-run --no-sudo --confirm-run --notify --logfile --max-log-lines --installdir --completionsdir --config-file --list-plugins --only --enable-plugin --disable-plugin --help --version"
    local brew_flags="--save-file --sudo --info --search"
    local cargo_flags="--save-file"
    local npm_flags="--save-file"
    local pip_flags="--save-file"
    local uv_flags="--save-file"
    local run_flags="--cmd"

    cur="${{COMP_WORDS[COMP_CWORD]}}"
    prev="${{COMP_WORDS[COMP_CWORD-1]}}"
    words=("${{COMP_WORDS[@]}}")
    cword=$COMP_CWORD

    if [[ $cur == -* ]]; then
        if [[ $prev == "brew" ]]; then
            COMPREPLY=($(compgen -W "$global_flags $brew_flags" -- "$cur"))
        elif [[ $prev == "cargo" ]]; then
            COMPREPLY=($(compgen -W "$global_flags $cargo_flags" -- "$cur"))
        elif [[ $prev == "npm" ]]; then
            COMPREPLY=($(compgen -W "$global_flags $npm_flags" -- "$cur"))
        elif [[ $prev == "pip" ]]; then
            COMPREPLY=($(compgen -W "$global_flags $pip_flags" -- "$cur"))
        elif [[ $prev == "uv" ]]; then
            COMPREPLY=($(compgen -W "$global_flags $uv_flags" -- "$cur"))
        elif [[ $prev == "run" ]]; then
            COMPREPLY=($(compgen -W "$global_flags $run_flags" -- "$cur"))
        elif [[ $prev == "schedule" ]]; then
            COMPREPLY=($(compgen -W "--hour --minute --day-of-month --month --day-of-week" -- "$cur"))
        else
            COMPREPLY=($(compgen -W "$global_flags" -- "$cur"))
        fi
        return 0
    fi

    case "$cword" in
        1)
            COMPREPLY=($(compgen -W "$plugins $global_commands" -- "$cur"))
            ;;
        2)
            case $prev in
                brew) COMPREPLY=($(compgen -W "$plugin_actions_brew" -- "$cur")) ;;
                cargo) COMPREPLY=($(compgen -W "$plugin_actions_cargo" -- "$cur")) ;;
                npm) COMPREPLY=($(compgen -W "$plugin_actions_npm" -- "$cur")) ;;
                pip) COMPREPLY=($(compgen -W "$plugin_actions_pip" -- "$cur")) ;;
                uv) COMPREPLY=($(compgen -W "$plugin_actions_uv" -- "$cur")) ;;
                nvim) COMPREPLY=($(compgen -W "$plugin_actions_nvim" -- "$cur")) ;;
                gem) COMPREPLY=($(compgen -W "$plugin_actions_gem" -- "$cur")) ;;
                go) COMPREPLY=($(compgen -W "$plugin_actions_go" -- "$cur")) ;;
                yarn) COMPREPLY=($(compgen -W "$plugin_actions_yarn" -- "$cur")) ;;
                deno|docker|flatpak|os|rustup|snap|vscode)
                    COMPREPLY=($(compgen -W "$plugin_actions_default" -- "$cur")) ;;
                schedule) COMPREPLY=($(compgen -W "$schedule_actions" -- "$cur")) ;;
                config) COMPREPLY=($(compgen -W "$config_actions" -- "$cur")) ;;
                install-completions) COMPREPLY=($(compgen -W "$shell_types" -- "$cur")) ;;
            esac
            ;;
    esac
}}

complete -F _{app_name} {app_name}
"#,
        app_name = config.app_name
    )
}

fn generate_custom_zsh_completion(config: &Config) -> String {
    format!(
        r#"#compdef {app_name}

_{app_name}() {{
    local -a plugins=(
        'brew:Update, upgrade, and clean brew formulas and casks'
        'cargo:Upgrade cargo installed packages'
        'deno:Upgrade the Deno runtime'
        'docker:Clean up unused Docker data'
        'flatpak:Update Flatpak applications'
        'gem:Update Ruby gems'
        'go:Update Go modules and tools'
        'npm:Update globally installed npm packages'
        'nvim:Update Neovim plugins'
        'os:Update OS and app-based packages'
        'pip:Update pip packages'
        'run:Run an arbitrary command via --cmd'
        'rustup:Update Rust toolchains'
        'snap:Update Snap packages'
        'uv:Update uv tools'
        'vscode:Update VSCode/Cursor extensions'
        'yarn:Update globally installed Yarn/PNPM packages'
    )

    local -a global_commands=(
        'schedule:Manage scheduled updates'
        'config:Manage configuration files'
        'install:Install this script to system'
        'update:Update this script on the system'
        'remove:Remove this script from system'
        'install-completions:Install shell completions'
        'trim-logfile:Trim logfile to max lines'
    )

    local -a brew_actions=(
        'update:Update and upgrade brew formulas and casks'
        'save:Save brew bundle to Brewfile'
        'restore:Restore from brew bundle'
        'list:List all installed brew formulas'
        'outdated:Show outdated brew formulas and casks'
        'upgrade-pinned:Upgrade only pinned brew formulas'
    )

    local -a cargo_actions=(
        'update:Upgrade cargo installed packages'
        'save:Save cargo packages to backup JSON'
        'restore:Restore cargo packages from backup JSON'
        'list:List all installed cargo packages'
        'outdated:Show outdated cargo packages'
    )

    local -a npm_actions=(
        'update:Update globally installed npm packages'
        'save:Save globally installed npm packages to JSON'
        'restore:Restore globally installed npm packages from JSON'
    )

    local -a pip_actions=(
        'update:Update pip packages'
        'save:Save pip packages to requirements file'
        'restore:Restore pip packages from requirements file'
    )

    local -a uv_actions=(
        'update:Update uv tools'
        'save:Save uv tools to JSON'
        'restore:Restore uv tools from JSON'
        'list:List installed uv tools'
        'uvx:Run a tool with uvx'
    )

    local -a nvim_actions=(
        'update:Update Neovim plugins'
        'save:Save nvim plugin configuration'
        'restore:Restore nvim plugins'
        'list:List installed nvim plugins'
        'clean:Clean unused nvim plugins'
        'health:Check nvim plugin health'
    )

    local -a gem_actions=(
        'update:Update Ruby gems'
        'save:Save installed Ruby gems list'
        'restore:Restore Ruby gems from saved list'
    )

    local -a go_actions=(
        'update:Update Go modules and tools'
        'save:Save Go modules list'
        'restore:Restore Go modules from saved list'
    )

    local -a yarn_actions=(
        'update:Update Yarn packages'
        'save:Save Yarn packages'
        'restore:Restore Yarn packages'
    )

    local -a simple_actions=(
        'update:Update packages'
    )

    local -a schedule_actions=(
        'enable:Enable scheduled updates (cron on Linux, launchd on macOS)'
        'disable:Disable scheduled updates'
        'check:Check current scheduling status'
    )

    local -a config_actions=(
        'init:Generate default config file'
        'compare:Compare default config with local config'
        'merge:Interactive merge from defaults into local config'
    )

    local -a shell_types=(
        'bash:Generate bash completions'
        'zsh:Generate zsh completions'
        'fish:Generate fish completions'
        'powershell:Generate PowerShell completions'
        'elvish:Generate elvish completions'
    )

    _arguments \
        '--debug[Enable debug output]' \
        '--no-debug[Disable debug output (default)]' \
        '--datetime[Enable ISO8601 with microseconds (default)]' \
        '--no-datetime[Disable ISO8601 with microseconds]' \
        '--header[Enable header output (default)]' \
        '--no-header[Disable header output]' \
        '--color[Enable color output (default)]' \
        '--no-color[Disable color output]' \
        '--logfile-only[Enable output to only logfile]' \
        '--dry-run[Dry-run mode - show what would be done without making changes]' \
        '--no-sudo[Skip sudo elevation - run commands as current user]' \
        '--confirm-run[Prompt for confirmation before running arbitrary commands]' \
        '--notify[Send desktop notification when updates complete]' \
        '--logfile+[Logfile to use]:FILE:_files' \
        '--max-log-lines+[Max lines for logfile]:N:_numbers' \
        '--installdir+[Location to install this script]:DIR:_directories' \
        '--completionsdir+[Completion install directory]:DIR:_directories' \
        '--config-file+[YAML configuration file path]:FILE:_files' \
        '--list-plugins[List available plugins and their status]' \
        '--only+[Run only the specified plugin]:PLUGIN:(brew cargo deno docker flatpak gem npm nvim os pip rustup snap uv vscode yarn)' \
        '*--enable-plugin+[Enable a specific plugin]:PLUGIN:(brew cargo deno docker flatpak gem npm nvim os pip rustup snap uv vscode yarn)' \
        '*--disable-plugin+[Disable a specific plugin]:PLUGIN:(brew cargo deno docker flatpak gem npm nvim os pip rustup snap uv vscode yarn)' \
        '--save[Run save action for all active plugins]' \
        '--update[Run update action for all active plugins]' \
        '--restore[Run restore action for all active plugins]' \
        '--list[Run list action for all active plugins]' \
        '--outdated[Run outdated action for all active plugins]' \
        '--brew-update[Enable update for brew]' \
        '--brew-save[Enable save for brew]' \
        '--brew-restore[Enable restore for brew]' \
        '--brew-list[Enable list for brew]' \
        '--brew-outdated[Enable outdated for brew]' \
        '--brew-save-file+[Brew save file location]:FILE:_files' \
        '--brew-sudo[Use sudo for brew upgrade commands]' \
        '--brew-info+[Show information about a brew formula or cask]:FORMULA:' \
        '--brew-search+[Search for brew formulas and casks]:QUERY:' \
        '--cargo-update[Enable update for cargo]' \
        '--cargo-save[Enable save for cargo]' \
        '--cargo-restore[Enable restore for cargo]' \
        '--cargo-list[Enable list for cargo]' \
        '--cargo-outdated[Enable outdated for cargo]' \
        '--cargo-save-file+[Cargo save file location]:FILE:_files' \
        '--npm-update[Enable update for npm]' \
        '--npm-save[Enable save for npm]' \
        '--npm-restore[Enable restore for npm]' \
        '--npm-save-file+[NPM save file location]:FILE:_files' \
        '--pip-update[Enable update for pip]' \
        '--pip-save[Enable save for pip]' \
        '--pip-restore[Enable restore for pip]' \
        '--pip-save-file+[Pip save file location]:FILE:_files' \
        '--uv-update[Enable update for uv]' \
        '--uv-save[Enable save for uv]' \
        '--uv-restore[Enable restore for uv]' \
        '--uv-list[Enable list for uv]' \
        '--uv-save-file+[UV save file location]:FILE:_files' \
        '--nvim-update[Enable update for nvim]' \
        '--nvim-save[Enable save for nvim]' \
        '--nvim-restore[Enable restore for nvim]' \
        '--nvim-list[Enable list for nvim]' \
        '--nvim-clean[Enable clean for nvim]' \
        '--nvim-health[Enable health for nvim]' \
        '--sched-hour+[Schedule hour (0-23)]:HOUR:_numbers' \
        '--sched-minute+[Schedule minute (0-59)]:MIN:_numbers' \
        '--sched-day-of-month+[Schedule day of month]:DAY:_numbers' \
        '--sched-month+[Schedule month]:MONTH:_numbers' \
        '--sched-day-of-week+[Schedule day of week]:DAY:_numbers' \
        '*--cmd+[Command to run with the run action]:CMD:_cmdstring' \
        '(-h --help)'{{-h,--help}}'[Print help]' \
        '(-V --version)'{{-V,--version}}'[Print version]' \
        '*:: :->args'

    if (( CURRENT == 1 )); then
        local -a all_commands=("${{plugins[@]}}" "${{global_commands[@]}}")
        _describe -t commands 'command' all_commands
        return
    fi

    if (( CURRENT > 1 )); then
        # All flags are global; let _arguments handle them.
        # Positional selectors (plugins/commands) are handled by :->args below.
        :
    fi
}}

_{app_name} "$@"
"#,
        app_name = config.app_name
    )
}

fn install_completions(config: &Config, shells: &[&str]) -> Result<()> {
    let mut cmd = Args::command();

    for shell in shells {
        let shell_enum = match *shell {
            "bash" => Shell::Bash,
            "zsh" => Shell::Zsh,
            "fish" => Shell::Fish,
            "powershell" => Shell::PowerShell,
            "elvish" => Shell::Elvish,
            _ => anyhow::bail!("Unsupported shell: {}", shell),
        };

        let mut completion_dir = config.completions_dir.clone();
        match *shell {
            "bash" => {
                completion_dir.push("bash-completion");
                completion_dir.push("completions");
            }
            "zsh" => {
                completion_dir.push("zsh");
                completion_dir.push("completions");
            }
            _ => {
                completion_dir.push("completions");
                completion_dir.push(shell);
            }
        }

        if !completion_dir.exists() {
            fs::create_dir_all(&completion_dir).context("Failed to create completion directory")?;
        }

        let filename = if shell == &"zsh" {
            format!("_{}", config.app_name)
        } else {
            format!("{}.bash", config.app_name)
        };

        let completion_path = completion_dir.join(filename);

        if shell == &"zsh" {
            let completion_content = generate_custom_zsh_completion(config);
            fs::write(&completion_path, completion_content)
                .context("Failed to write zsh completion")?;
        } else if shell == &"bash" {
            let completion_content = generate_custom_bash_completion(config);
            fs::write(&completion_path, completion_content)
                .context("Failed to write bash completion")?;
        } else {
            let mut buf = Vec::new();
            generate(shell_enum, &mut cmd, &config.app_name, &mut buf);
            fs::write(&completion_path, buf).context("Failed to write completion")?;
        }
        println!("Installed {} completions to {:?}", shell, completion_path);

        match *shell {
            "bash" => {
                println!("Add to ~/.bashrc: source {:?}", completion_path);
            }
            "zsh" => {
                println!(
                    "Add to ~/.zshrc: fpath=({:?} $fpath)",
                    completion_path.parent()
                );
            }
            _ => {}
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// CLI Definition
// ---------------------------------------------------------------------------

#[derive(Parser, Debug)]
#[command(
    name = "updatehauler",
    version = env!("CARGO_PKG_VERSION"),
    about = "System package update manager for macOS and Linux",
    long_about = "UpdateHauler is a command-line caretaker for your entire development stack that rounds up, updates, and tidies everything in one go: operating system packages (macOS, Linux), Homebrew formulae and casks, Cargo crates, npm/pip/uv packages, Neovim plugins, and any other updatable tools you wire in.

Key capabilities:
  • Plugin-based architecture — modular, extensible system for 17+ package managers
  • Automated updates — update OS, Homebrew, Cargo, npm, pip, Neovim plugins, and more in a single command
  • YAML configuration — optional config file for fine-grained control
  • Backup & restore — save and restore package configurations for brew, cargo, npm, pip, uv
  • Scheduling — automated updates via cron (Linux) or launchd (macOS)
  • Dry-run mode — preview changes without executing (perfect for CI/CD and testing)
  • Comprehensive logging — with optional logfile rotation
  • Color output — readable color-coded terminal output
  • Self-installation — easy installation and updates of the application itself",
    after_help = get_help_text()
)]
struct Args {
    // -- Global flags --
    #[arg(long, help = "Enable debug output")]
    debug: bool,

    #[arg(long, action = clap::ArgAction::SetFalse, help = "Disable debug output (default)")]
    no_debug: bool,

    #[arg(
        long,
        default_value = "true",
        help = "Enable ISO8601 with microseconds (default)"
    )]
    datetime: bool,

    #[arg(long, help = "Disable ISO8601 with microseconds")]
    no_datetime: bool,

    #[arg(long, default_value = "true", help = "Enable header output (default)")]
    header: bool,

    #[arg(long, help = "Disable header output")]
    no_header: bool,

    #[arg(long, default_value = "true", help = "Enable color output (default)")]
    color: bool,

    #[arg(long, help = "Disable color output")]
    no_color: bool,

    #[arg(long, help = "Enable output to only logfile")]
    logfile_only: bool,

    #[arg(
        long,
        help = "Dry-run mode - show what would be done without making changes"
    )]
    dry_run: bool,

    #[arg(long, help = "Skip sudo elevation - run commands as current user")]
    no_sudo: bool,

    #[arg(
        long,
        help = "Prompt for confirmation before running arbitrary commands"
    )]
    confirm_run: bool,

    #[arg(
        long,
        value_name = "FILE",
        help = "Logfile to use (default: ~/.local/updates.log)"
    )]
    logfile: Option<String>,

    #[arg(
        long,
        value_name = "N",
        help = "Max lines for logfile (default: 10000)"
    )]
    max_log_lines: Option<usize>,

    #[arg(
        long,
        value_name = "PATH",
        help = "Location to install this script (default: ~/.local/bin)"
    )]
    installdir: Option<String>,

    #[arg(long, value_name = "DIR", help = "Completion install directory")]
    completionsdir: Option<String>,

    #[arg(long, value_name = "FILE", help = "YAML configuration file path")]
    config_file: Option<String>,

    #[arg(long, help = "List available plugins and their enabled status")]
    list_plugins: bool,

    #[arg(long, value_name = "PLUGIN", help = "Run only the specified plugin")]
    only: Option<String>,

    #[arg(
        long,
        value_name = "PLUGIN",
        help = "Enable a specific plugin (overrides config)"
    )]
    enable_plugin: Vec<String>,

    #[arg(
        long,
        value_name = "PLUGIN",
        help = "Disable a specific plugin (overrides config)"
    )]
    disable_plugin: Vec<String>,

    #[arg(long, help = "Send desktop notification when updates complete")]
    notify: bool,

    // -- Global action flags (apply to every active plugin) --
    #[arg(long, help = "Run save action for all active plugins")]
    save: bool,

    #[arg(long, help = "Run update action for all active plugins")]
    update: bool,

    #[arg(long, help = "Run restore action for all active plugins")]
    restore: bool,

    #[arg(long, help = "Run list action for all active plugins")]
    list: bool,

    #[arg(long, help = "Run outdated action for all active plugins")]
    outdated: bool,

    // -- Per-plugin scoped action flags --
    // Each plugin gets --<plugin>-<action> to enable an action, and
    // --<plugin>-no-<action> to disable it (hidden from --help, see examples below).
    // brew
    #[arg(long, help = "Enable update for brew")]
    brew_update: bool,
    #[arg(long, hide = true)]
    brew_no_update: bool,
    #[arg(long, help = "Enable save for brew")]
    brew_save: bool,
    #[arg(long, hide = true)]
    brew_no_save: bool,
    #[arg(long, help = "Enable restore for brew")]
    brew_restore: bool,
    #[arg(long, hide = true)]
    brew_no_restore: bool,
    #[arg(long, help = "Enable list for brew")]
    brew_list: bool,
    #[arg(long, hide = true)]
    brew_no_list: bool,
    #[arg(long, help = "Enable outdated for brew")]
    brew_outdated: bool,
    #[arg(long, hide = true)]
    brew_no_outdated: bool,
    #[arg(long, help = "Enable upgrade-pinned for brew")]
    brew_upgrade_pinned: bool,
    #[arg(long, hide = true)]
    brew_no_upgrade_pinned: bool,
    #[arg(
        long,
        value_name = "FORMULA",
        help = "Show information about a brew formula or cask"
    )]
    brew_info: Option<String>,
    #[arg(
        long,
        value_name = "QUERY",
        help = "Search for brew formulas and casks"
    )]
    brew_search: Option<String>,

    // cargo
    #[arg(long, help = "Enable update for cargo")]
    cargo_update: bool,
    #[arg(long, hide = true)]
    cargo_no_update: bool,
    #[arg(long, help = "Enable save for cargo")]
    cargo_save: bool,
    #[arg(long, hide = true)]
    cargo_no_save: bool,
    #[arg(long, help = "Enable restore for cargo")]
    cargo_restore: bool,
    #[arg(long, hide = true)]
    cargo_no_restore: bool,
    #[arg(long, help = "Enable list for cargo")]
    cargo_list: bool,
    #[arg(long, hide = true)]
    cargo_no_list: bool,
    #[arg(long, help = "Enable outdated for cargo")]
    cargo_outdated: bool,
    #[arg(long, hide = true)]
    cargo_no_outdated: bool,

    // deno
    #[arg(long, help = "Enable update for deno")]
    deno_update: bool,
    #[arg(long, hide = true)]
    deno_no_update: bool,

    // docker
    #[arg(long, help = "Enable update for docker")]
    docker_update: bool,
    #[arg(long, hide = true)]
    docker_no_update: bool,

    // flatpak
    #[arg(long, help = "Enable update for flatpak")]
    flatpak_update: bool,
    #[arg(long, hide = true)]
    flatpak_no_update: bool,

    // gem
    #[arg(long, help = "Enable update for gem")]
    gem_update: bool,
    #[arg(long, hide = true)]
    gem_no_update: bool,
    #[arg(long, help = "Enable save for gem")]
    gem_save: bool,
    #[arg(long, hide = true)]
    gem_no_save: bool,
    #[arg(long, help = "Enable restore for gem")]
    gem_restore: bool,
    #[arg(long, hide = true)]
    gem_no_restore: bool,

    // go
    #[arg(long, help = "Enable update for go")]
    go_update: bool,
    #[arg(long, hide = true)]
    go_no_update: bool,
    #[arg(long, help = "Enable save for go")]
    go_save: bool,
    #[arg(long, hide = true)]
    go_no_save: bool,
    #[arg(long, help = "Enable restore for go")]
    go_restore: bool,
    #[arg(long, hide = true)]
    go_no_restore: bool,

    // npm
    #[arg(long, help = "Enable update for npm")]
    npm_update: bool,
    #[arg(long, hide = true)]
    npm_no_update: bool,
    #[arg(long, help = "Enable save for npm")]
    npm_save: bool,
    #[arg(long, hide = true)]
    npm_no_save: bool,
    #[arg(long, help = "Enable restore for npm")]
    npm_restore: bool,
    #[arg(long, hide = true)]
    npm_no_restore: bool,

    // nvim
    #[arg(long, help = "Enable update for nvim")]
    nvim_update: bool,
    #[arg(long, hide = true)]
    nvim_no_update: bool,
    #[arg(long, help = "Enable save for nvim")]
    nvim_save: bool,
    #[arg(long, hide = true)]
    nvim_no_save: bool,
    #[arg(long, help = "Enable restore for nvim")]
    nvim_restore: bool,
    #[arg(long, hide = true)]
    nvim_no_restore: bool,
    #[arg(long, help = "Enable list for nvim")]
    nvim_list: bool,
    #[arg(long, hide = true)]
    nvim_no_list: bool,
    #[arg(long, help = "Enable clean for nvim")]
    nvim_clean: bool,
    #[arg(long, hide = true)]
    nvim_no_clean: bool,
    #[arg(long, help = "Enable health for nvim")]
    nvim_health: bool,
    #[arg(long, hide = true)]
    nvim_no_health: bool,

    // os
    #[arg(long, help = "Enable update for os")]
    os_update: bool,
    #[arg(long, hide = true)]
    os_no_update: bool,

    // pip
    #[arg(long, help = "Enable update for pip")]
    pip_update: bool,
    #[arg(long, hide = true)]
    pip_no_update: bool,
    #[arg(long, help = "Enable save for pip")]
    pip_save: bool,
    #[arg(long, hide = true)]
    pip_no_save: bool,
    #[arg(long, help = "Enable restore for pip")]
    pip_restore: bool,
    #[arg(long, hide = true)]
    pip_no_restore: bool,

    // rustup
    #[arg(long, help = "Enable update for rustup")]
    rustup_update: bool,
    #[arg(long, hide = true)]
    rustup_no_update: bool,

    // snap
    #[arg(long, help = "Enable update for snap")]
    snap_update: bool,
    #[arg(long, hide = true)]
    snap_no_update: bool,

    // uv
    #[arg(long, help = "Enable update for uv")]
    uv_update: bool,
    #[arg(long, hide = true)]
    uv_no_update: bool,
    #[arg(long, help = "Enable save for uv")]
    uv_save: bool,
    #[arg(long, hide = true)]
    uv_no_save: bool,
    #[arg(long, help = "Enable restore for uv")]
    uv_restore: bool,
    #[arg(long, hide = true)]
    uv_no_restore: bool,
    #[arg(long, help = "Enable list for uv")]
    uv_list: bool,
    #[arg(long, hide = true)]
    uv_no_list: bool,
    #[arg(long, help = "Enable uvx for uv")]
    uvx: bool,
    #[arg(long, hide = true)]
    uv_no_uvx: bool,

    // vscode
    #[arg(long, help = "Enable update for vscode")]
    vscode_update: bool,
    #[arg(long, hide = true)]
    vscode_no_update: bool,

    // yarn
    #[arg(long, help = "Enable update for yarn")]
    yarn_update: bool,
    #[arg(long, hide = true)]
    yarn_no_update: bool,
    #[arg(long, help = "Enable save for yarn")]
    yarn_save: bool,
    #[arg(long, hide = true)]
    yarn_no_save: bool,
    #[arg(long, help = "Enable restore for yarn")]
    yarn_restore: bool,
    #[arg(long, hide = true)]
    yarn_no_restore: bool,

    // ruby
    #[arg(long, help = "Enable update for ruby")]
    ruby_update: bool,
    #[arg(long, hide = true)]
    ruby_no_update: bool,
    #[arg(long, help = "Enable save for ruby")]
    ruby_save: bool,
    #[arg(long, hide = true)]
    ruby_no_save: bool,
    #[arg(long, help = "Enable restore for ruby")]
    ruby_restore: bool,
    #[arg(long, hide = true)]
    ruby_no_restore: bool,

    // -- Per-plugin option flags --
    #[arg(
        long,
        value_name = "FILE",
        help = "Brew save file location (default: ~/.config/brew/{os}-Brewfile)"
    )]
    brew_save_file: Option<String>,

    #[arg(long, help = "Use sudo for brew upgrade commands")]
    brew_sudo: bool,

    #[arg(
        long,
        value_name = "FILE",
        help = "Cargo save file location (default: ~/.config/cargo/{os}-{arch}-cargo-backup.json)"
    )]
    cargo_save_file: Option<String>,

    #[arg(
        long,
        value_name = "FILE",
        help = "NPM save file location (default: ~/.config/npm/{os}-npm-packages.json)"
    )]
    npm_save_file: Option<String>,

    #[arg(
        long,
        value_name = "FILE",
        help = "Pip save file location (default: ~/.config/pip/{os}-pip-requirements.txt)"
    )]
    pip_save_file: Option<String>,

    #[arg(
        long,
        value_name = "FILE",
        help = "UV save file location (default: ~/.config/uv/{os}-uv-tools.json)"
    )]
    uv_save_file: Option<String>,

    #[arg(long, value_name = "MIN", help = "Schedule minute (default: 0)")]
    sched_minute: Option<String>,

    #[arg(long, value_name = "HOUR", help = "Schedule hour (default: 2)")]
    sched_hour: Option<String>,

    #[arg(long, value_name = "DAY", help = "Schedule day of month (default: *)")]
    sched_day_of_month: Option<String>,

    #[arg(long, value_name = "MONTH", help = "Schedule month (default: *)")]
    sched_month: Option<String>,

    #[arg(
        long,
        value_name = "DAY_OF_WEEK",
        help = "Schedule day of week (default: *)"
    )]
    sched_day_of_week: Option<String>,

    #[arg(
        long,
        value_name = "CMD",
        num_args = 1..,
        allow_hyphen_values = true,
        help = "Command to run with the run action"
    )]
    cmd: Option<Vec<String>>,

    // -- Positional selectors --
    #[arg(
        value_name = "PLUGIN|COMMAND",
        help = "Plugin or command to activate (os, brew, cargo, npm, pip, uv, nvim, ...)"
    )]
    actions: Vec<String>,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn plugin_supports_action(plugin: &str, action: &str) -> bool {
    match plugin {
        "os" => action == "update",
        "brew" => matches!(
            action,
            "update" | "save" | "restore" | "list" | "outdated" | "upgrade-pinned"
        ),
        "cargo" => matches!(action, "update" | "save" | "restore" | "list" | "outdated"),
        "deno" => action == "update",
        "docker" => action == "update",
        "flatpak" => action == "update",
        "gem" => matches!(action, "update" | "save" | "restore"),
        "go" => matches!(action, "update" | "save" | "restore"),
        "nvim" => matches!(
            action,
            "update" | "save" | "restore" | "list" | "clean" | "health"
        ),
        "npm" => matches!(action, "update" | "save" | "restore"),
        "pip" => matches!(action, "update" | "save" | "restore"),
        "run" => action == "update",
        "rustup" => action == "update",
        "snap" => action == "update",
        "uv" => matches!(action, "update" | "save" | "restore" | "list"),
        "vscode" => action == "update",
        "yarn" => matches!(action, "update" | "save" | "restore"),
        "ruby" => matches!(action, "update" | "save" | "restore"),
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Main
// ---------------------------------------------------------------------------

fn main() -> Result<ExitCode> {
    let args = Args::parse();

    let home = env::var("HOME").context("HOME environment variable not set")?;

    let config_path: Option<PathBuf> = args.config_file.as_deref().map(PathBuf::from);
    let mut config = Config::load_from_yaml(&home, config_path.as_ref())?;

    // Apply global flags to config
    if args.debug {
        config.debug = true;
    }
    config.datetime = args.datetime && !args.no_datetime;
    config.show_header = args.header && !args.no_header;
    config.color = args.color && !args.no_color;
    if args.logfile_only {
        config.use_log = true;
    }
    config.dry_run = args.dry_run;
    config.no_sudo = args.no_sudo;
    config.confirm_run = args.confirm_run;
    config.notify = args.notify;
    if let Some(ref logfile) = args.logfile {
        let p = PathBuf::from(&logfile);
        if has_path_traversal(&p) {
            anyhow::bail!("--logfile path contains '..' traversal: {}", logfile);
        }
        config.log = p;
    }
    if let Some(max_lines) = args.max_log_lines {
        config.max_log_lines = max_lines;
    }
    if let Some(ref install_dir) = args.installdir {
        let p = PathBuf::from(&install_dir);
        if has_path_traversal(&p) {
            anyhow::bail!("--installdir path contains '..' traversal: {}", install_dir);
        }
        config.app_install_dir = p;
    }
    if let Some(ref completions_dir) = args.completionsdir {
        let p = PathBuf::from(&completions_dir);
        if has_path_traversal(&p) {
            anyhow::bail!(
                "--completionsdir path contains '..' traversal: {}",
                completions_dir
            );
        }
        config.completions_dir = p;
    }

    let insights = Insights::new().context("Failed to detect system information")?;

    if insights.is_cargo_install && args.installdir.is_some() {
        eprintln!(
            "Warning: --installdir is ignored for cargo-installed binaries. Use `cargo install updatehauler` to manage installation."
        );
    }

    // Set default save file paths
    config.brew_file = config
        .brew_save_dir
        .join(format!("{}-Brewfile", insights.os));
    config.cargo_file = config.cargo_save_dir.join(format!(
        "{}-{}-cargo-backup.json",
        insights.os, insights.arch
    ));
    config.npm_file = PathBuf::from(&home)
        .join(".config/npm")
        .join(format!("{}-npm-packages.json", insights.os));
    config.pip_file = PathBuf::from(&home)
        .join(".config/pip")
        .join(format!("{}-pip-requirements.txt", insights.os));
    config.uv_file = PathBuf::from(&home)
        .join(".config/uv")
        .join(format!("{}-uv-tools.json", insights.os));

    let rt = tokio::runtime::Runtime::new()?;
    let mut logger = Logger::new(&config);

    let plugin_registry = create_plugin_registry();

    // -- Handle positionals and scoped flags --
    let mut actions: Vec<String> = Vec::new();

    // Apply per-plugin option flags to config
    if let Some(f) = &args.brew_save_file {
        let p = PathBuf::from(f);
        if p.components().any(|c| c == std::path::Component::ParentDir) {
            anyhow::bail!("--brew-save-file path contains '..' traversal: {}", f);
        }
        config.brew_file = p;
    }
    config.brew_sudo = args.brew_sudo;

    if let Some(f) = &args.cargo_save_file {
        let p = PathBuf::from(f);
        if p.components().any(|c| c == std::path::Component::ParentDir) {
            anyhow::bail!("--cargo-save-file path contains '..' traversal: {}", f);
        }
        config.cargo_file = p;
    }

    if let Some(f) = &args.npm_save_file {
        let p = PathBuf::from(f);
        if p.components().any(|c| c == std::path::Component::ParentDir) {
            anyhow::bail!("--npm-save-file path contains '..' traversal: {}", f);
        }
        config.npm_file = p;
    }

    if let Some(f) = &args.pip_save_file {
        let p = PathBuf::from(f);
        if p.components().any(|c| c == std::path::Component::ParentDir) {
            anyhow::bail!("--pip-save-file path contains '..' traversal: {}", f);
        }
        config.pip_file = p;
    }

    if let Some(f) = &args.uv_save_file {
        let p = PathBuf::from(f);
        if p.components().any(|c| c == std::path::Component::ParentDir) {
            anyhow::bail!("--uv-save-file path contains '..' traversal: {}", f);
        }
        config.uv_file = p;
    }

    // Schedule config from global flags
    if let Some(v) = &args.sched_hour {
        validate_schedule_value(v, "--sched-hour")?;
        config.sched_hour = v.clone();
    }
    if let Some(v) = &args.sched_minute {
        validate_schedule_value(v, "--sched-minute")?;
        config.sched_minute = v.clone();
    }
    if let Some(v) = &args.sched_day_of_month {
        validate_schedule_value(v, "--sched-day-of-month")?;
        config.sched_day_of_month = v.clone();
    }
    if let Some(v) = &args.sched_month {
        validate_schedule_value(v, "--sched-month")?;
        config.sched_month = v.clone();
    }
    if let Some(v) = &args.sched_day_of_week {
        validate_schedule_value(v, "--sched-day-of-week")?;
        config.sched_day_of_week = v.clone();
    }

    // Handle --cmd (run action)
    if let Some(cmd) = &args.cmd {
        if cmd.is_empty() {
            anyhow::bail!("run requires --cmd argument");
        }
        let joined = cmd.join(" ");
        if joined.len() > 4096 {
            anyhow::bail!("--cmd argument too long (max 4096 bytes)");
        }
        if cmd.iter().any(|c| c.contains('\0')) {
            anyhow::bail!("--cmd argument contains null bytes");
        }
        config.cmd_args = cmd.clone();
        actions.push("run".to_string());
    }

    // Parse positionals into active plugins and special commands
    let known_plugins: HashSet<&str> = HashSet::from([
        "os", "brew", "cargo", "deno", "docker", "flatpak", "gem", "go", "nvim", "npm", "pip",
        "run", "rustup", "snap", "uv", "vscode", "yarn", "ruby",
    ]);
    let mut active_plugins: HashSet<String> = HashSet::new();
    let mut special_commands: Vec<String> = Vec::new();

    for pos in &args.actions {
        match pos.as_str() {
            "schedule"
            | "config"
            | "install"
            | "update"
            | "remove"
            | "install-completions"
            | "trim-logfile" => {
                special_commands.push(pos.clone());
            }
            "enable" | "disable" | "check" | "init" | "compare" | "merge" => {
                special_commands.push(pos.clone());
            }
            _ if known_plugins.contains(pos.as_str()) => {
                active_plugins.insert(pos.to_string());
            }
            _ => {
                anyhow::bail!("Unknown plugin or command: {}", pos);
            }
        }
    }

    // -- Handle special commands (early return) --
    for cmd in &special_commands {
        match cmd.as_str() {
            "install" => {
                let installer = SelfInstaller::new(&config, &insights);
                installer.install()?;
                return Ok(ExitCode::SUCCESS);
            }
            "update" => {
                let installer = SelfInstaller::new(&config, &insights);
                installer.update()?;
                return Ok(ExitCode::SUCCESS);
            }
            "remove" => {
                let installer = SelfInstaller::new(&config, &insights);
                installer.remove()?;
                return Ok(ExitCode::SUCCESS);
            }
            "install-completions" => {
                let shells: Vec<&str> = args
                    .actions
                    .iter()
                    .skip_while(|a| a.as_str() != "install-completions")
                    .skip(1)
                    .map(|s| s.as_str())
                    .collect();
                if shells.is_empty() {
                    install_completions(&config, &["bash", "zsh"])?;
                } else {
                    install_completions(&config, &shells)?;
                }
                return Ok(ExitCode::SUCCESS);
            }
            "trim-logfile" => {
                trim_logfile(&config, &mut logger)?;
                return Ok(ExitCode::SUCCESS);
            }
            "init" => {
                Config::config_init(config_path.as_ref())?;
                return Ok(ExitCode::SUCCESS);
            }
            "compare" => {
                Config::config_compare(config_path.as_ref())?;
                return Ok(ExitCode::SUCCESS);
            }
            "merge" => {
                Config::config_merge(config_path.as_ref())?;
                return Ok(ExitCode::SUCCESS);
            }
            "schedule" => {
                let qualifier = special_commands
                    .iter()
                    .find(|s| matches!(s.as_str(), "enable" | "disable" | "check"));
                let mut scheduler = Scheduler::new(&config, &insights, &mut logger);
                match qualifier.map(|s| s.as_str()) {
                    Some("enable") => scheduler.enable()?,
                    Some("disable") => scheduler.disable()?,
                    Some("check") => scheduler.check()?,
                    None => {
                        anyhow::bail!("schedule requires qualifier: enable, disable, or check");
                    }
                    _ => unreachable!(),
                }
                return Ok(ExitCode::SUCCESS);
            }
            _ => {}
        }
    }

    // Handle --list-plugins
    if args.list_plugins {
        print_plugin_list(&config, &insights, &rt, &plugin_registry);
        return Ok(ExitCode::SUCCESS);
    }

    // Handle --enable-plugin / --disable-plugin
    apply_plugin_overrides(&args, &plugin_registry, &mut config)?;

    // Handle --only
    if let Some(ref only_plugin) = args.only {
        if plugin_registry.get_plugin(only_plugin).is_some() {
            config.only_plugin = Some(only_plugin.clone());
        } else {
            anyhow::bail!(
                "Unknown plugin: {} (valid: {})",
                only_plugin,
                plugin_registry
                    .get_all_metadata()
                    .iter()
                    .map(|m| m.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }

    // Build actions
    if active_plugins.is_empty()
        && !args.save
        && !args.update
        && !args.restore
        && !args.list
        && !args.outdated
        && !args.brew_update
        && !args.brew_no_update
        && !args.brew_save
        && !args.brew_no_save
        && !args.cargo_update
        && !args.cargo_save
        && !args.npm_update
        && !args.npm_save
        && !args.pip_update
        && !args.pip_save
        && !args.uv_update
        && !args.uv_save
        && !args.nvim_update
        && !args.nvim_save
        && !args.os_update
        && !args.gem_update
        && !args.go_update
        && !args.yarn_update
        && !args.deno_update
        && !args.docker_update
        && !args.flatpak_update
        && !args.snap_update
        && !args.rustup_update
        && !args.vscode_update
        && !args.ruby_update
    {
        // No plugins named and no action flags: populate defaults from config
        if let Some(ref only_plugin) = config.only_plugin {
            actions.push(only_plugin.clone());
        } else {
            populate_default_actions(&config, &insights, &mut actions);
        }
    } else {
        // If no plugins named but global action flags are set,
        // activate all known plugins so the global flags apply.
        if active_plugins.is_empty() {
            for plugin in &known_plugins {
                active_plugins.insert(plugin.to_string());
            }
        }

        // Build actions for each active plugin from scoped/global flags
        for plugin in &active_plugins {
            let mut plugin_actions: Vec<String> = Vec::new();

            // Global action flags apply to all active plugins (only if supported)
            if args.save && plugin_supports_action(plugin, "save") {
                plugin_actions.push(format!("{}-save", plugin));
            }
            if args.update && plugin_supports_action(plugin, "update") {
                plugin_actions.push(format!("{}-update", plugin));
            }
            if args.restore && plugin_supports_action(plugin, "restore") {
                plugin_actions.push(format!("{}-restore", plugin));
            }
            if args.list && plugin_supports_action(plugin, "list") {
                plugin_actions.push(format!("{}-list", plugin));
            }
            if args.outdated && plugin_supports_action(plugin, "outdated") {
                plugin_actions.push(format!("{}-outdated", plugin));
            }

            // Per-plugin scoped flags
            match plugin.as_str() {
                "brew" => {
                    if args.brew_update {
                        plugin_actions.push("brew".to_string()); // brew update = "brew"
                    }
                    if args.brew_no_update {
                        plugin_actions.retain(|a| a != "brew");
                    }
                    if args.brew_save {
                        plugin_actions.push("brew-save".to_string());
                    }
                    if args.brew_no_save {
                        plugin_actions.retain(|a| a != "brew-save");
                    }
                    if args.brew_restore {
                        plugin_actions.push("brew-restore".to_string());
                    }
                    if args.brew_no_restore {
                        plugin_actions.retain(|a| a != "brew-restore");
                    }
                    if args.brew_list {
                        plugin_actions.push("brew-list".to_string());
                    }
                    if args.brew_no_list {
                        plugin_actions.retain(|a| a != "brew-list");
                    }
                    if args.brew_outdated {
                        plugin_actions.push("brew-outdated".to_string());
                    }
                    if args.brew_no_outdated {
                        plugin_actions.retain(|a| a != "brew-outdated");
                    }
                    if args.brew_upgrade_pinned {
                        plugin_actions.push("brew-upgrade-pinned".to_string());
                    }
                    if args.brew_no_upgrade_pinned {
                        plugin_actions.retain(|a| a != "brew-upgrade-pinned");
                    }
                    if let Some(formula) = &args.brew_info {
                        plugin_actions.push(format!("brew-info:{}", formula));
                    }
                    if let Some(query) = &args.brew_search {
                        plugin_actions.push(format!("brew-search:{}", query));
                    }
                }
                "cargo" => {
                    if args.cargo_update {
                        plugin_actions.push("cargo".to_string());
                    }
                    if args.cargo_no_update {
                        plugin_actions.retain(|a| a != "cargo");
                    }
                    if args.cargo_save {
                        plugin_actions.push("cargo-save".to_string());
                    }
                    if args.cargo_no_save {
                        plugin_actions.retain(|a| a != "cargo-save");
                    }
                    if args.cargo_restore {
                        plugin_actions.push("cargo-restore".to_string());
                    }
                    if args.cargo_no_restore {
                        plugin_actions.retain(|a| a != "cargo-restore");
                    }
                    if args.cargo_list {
                        plugin_actions.push("cargo-list".to_string());
                    }
                    if args.cargo_no_list {
                        plugin_actions.retain(|a| a != "cargo-list");
                    }
                    if args.cargo_outdated {
                        plugin_actions.push("cargo-outdated".to_string());
                    }
                    if args.cargo_no_outdated {
                        plugin_actions.retain(|a| a != "cargo-outdated");
                    }
                }
                "deno" => {
                    if args.deno_update {
                        plugin_actions.push("deno".to_string());
                    }
                    if args.deno_no_update {
                        plugin_actions.retain(|a| a != "deno");
                    }
                }
                "docker" => {
                    if args.docker_update {
                        plugin_actions.push("docker".to_string());
                    }
                    if args.docker_no_update {
                        plugin_actions.retain(|a| a != "docker");
                    }
                }
                "flatpak" => {
                    if args.flatpak_update {
                        plugin_actions.push("flatpak".to_string());
                    }
                    if args.flatpak_no_update {
                        plugin_actions.retain(|a| a != "flatpak");
                    }
                }
                "gem" => {
                    if args.gem_update {
                        plugin_actions.push("gem".to_string());
                    }
                    if args.gem_no_update {
                        plugin_actions.retain(|a| a != "gem");
                    }
                    if args.gem_save {
                        plugin_actions.push("gem-save".to_string());
                    }
                    if args.gem_no_save {
                        plugin_actions.retain(|a| a != "gem-save");
                    }
                    if args.gem_restore {
                        plugin_actions.push("gem-restore".to_string());
                    }
                    if args.gem_no_restore {
                        plugin_actions.retain(|a| a != "gem-restore");
                    }
                }
                "go" => {
                    if args.go_update {
                        plugin_actions.push("go".to_string());
                    }
                    if args.go_no_update {
                        plugin_actions.retain(|a| a != "go");
                    }
                    if args.go_save {
                        plugin_actions.push("go-save".to_string());
                    }
                    if args.go_no_save {
                        plugin_actions.retain(|a| a != "go-save");
                    }
                    if args.go_restore {
                        plugin_actions.push("go-restore".to_string());
                    }
                    if args.go_no_restore {
                        plugin_actions.retain(|a| a != "go-restore");
                    }
                }
                "npm" => {
                    if args.npm_update {
                        plugin_actions.push("npm".to_string());
                    }
                    if args.npm_no_update {
                        plugin_actions.retain(|a| a != "npm");
                    }
                    if args.npm_save {
                        plugin_actions.push("npm-save".to_string());
                    }
                    if args.npm_no_save {
                        plugin_actions.retain(|a| a != "npm-save");
                    }
                    if args.npm_restore {
                        plugin_actions.push("npm-restore".to_string());
                    }
                    if args.npm_no_restore {
                        plugin_actions.retain(|a| a != "npm-restore");
                    }
                }
                "nvim" => {
                    if args.nvim_update {
                        plugin_actions.push("nvim".to_string());
                    }
                    if args.nvim_no_update {
                        plugin_actions.retain(|a| a != "nvim");
                    }
                    if args.nvim_save {
                        plugin_actions.push("nvim-save".to_string());
                    }
                    if args.nvim_no_save {
                        plugin_actions.retain(|a| a != "nvim-save");
                    }
                    if args.nvim_restore {
                        plugin_actions.push("nvim-restore".to_string());
                    }
                    if args.nvim_no_restore {
                        plugin_actions.retain(|a| a != "nvim-restore");
                    }
                    if args.nvim_list {
                        plugin_actions.push("nvim-list".to_string());
                    }
                    if args.nvim_no_list {
                        plugin_actions.retain(|a| a != "nvim-list");
                    }
                    if args.nvim_clean {
                        plugin_actions.push("nvim-clean".to_string());
                    }
                    if args.nvim_no_clean {
                        plugin_actions.retain(|a| a != "nvim-clean");
                    }
                    if args.nvim_health {
                        plugin_actions.push("nvim-health".to_string());
                    }
                    if args.nvim_no_health {
                        plugin_actions.retain(|a| a != "nvim-health");
                    }
                }
                "os" => {
                    if args.os_update {
                        plugin_actions.push("os".to_string());
                    }
                    if args.os_no_update {
                        plugin_actions.retain(|a| a != "os");
                    }
                }
                "pip" => {
                    if args.pip_update {
                        plugin_actions.push("pip".to_string());
                    }
                    if args.pip_no_update {
                        plugin_actions.retain(|a| a != "pip");
                    }
                    if args.pip_save {
                        plugin_actions.push("pip-save".to_string());
                    }
                    if args.pip_no_save {
                        plugin_actions.retain(|a| a != "pip-save");
                    }
                    if args.pip_restore {
                        plugin_actions.push("pip-restore".to_string());
                    }
                    if args.pip_no_restore {
                        plugin_actions.retain(|a| a != "pip-restore");
                    }
                }
                "rustup" => {
                    if args.rustup_update {
                        plugin_actions.push("rustup".to_string());
                    }
                    if args.rustup_no_update {
                        plugin_actions.retain(|a| a != "rustup");
                    }
                }
                "snap" => {
                    if args.snap_update {
                        plugin_actions.push("snap".to_string());
                    }
                    if args.snap_no_update {
                        plugin_actions.retain(|a| a != "snap");
                    }
                }
                "uv" => {
                    if args.uv_update {
                        plugin_actions.push("uv".to_string());
                    }
                    if args.uv_no_update {
                        plugin_actions.retain(|a| a != "uv");
                    }
                    if args.uv_save {
                        plugin_actions.push("uv-save".to_string());
                    }
                    if args.uv_no_save {
                        plugin_actions.retain(|a| a != "uv-save");
                    }
                    if args.uv_restore {
                        plugin_actions.push("uv-restore".to_string());
                    }
                    if args.uv_no_restore {
                        plugin_actions.retain(|a| a != "uv-restore");
                    }
                    if args.uv_list {
                        plugin_actions.push("uv-list".to_string());
                    }
                    if args.uv_no_list {
                        plugin_actions.retain(|a| a != "uv-list");
                    }
                    if args.uvx {
                        plugin_actions.push("uvx".to_string());
                    }
                    if args.uv_no_uvx {
                        plugin_actions.retain(|a| a != "uvx");
                    }
                }
                "vscode" => {
                    if args.vscode_update {
                        plugin_actions.push("vscode".to_string());
                    }
                    if args.vscode_no_update {
                        plugin_actions.retain(|a| a != "vscode");
                    }
                }
                "yarn" => {
                    if args.yarn_update {
                        plugin_actions.push("yarn".to_string());
                    }
                    if args.yarn_no_update {
                        plugin_actions.retain(|a| a != "yarn");
                    }
                    if args.yarn_save {
                        plugin_actions.push("yarn-save".to_string());
                    }
                    if args.yarn_no_save {
                        plugin_actions.retain(|a| a != "yarn-save");
                    }
                    if args.yarn_restore {
                        plugin_actions.push("yarn-restore".to_string());
                    }
                    if args.yarn_no_restore {
                        plugin_actions.retain(|a| a != "yarn-restore");
                    }
                }
                "ruby" => {
                    if args.ruby_update {
                        plugin_actions.push("ruby".to_string());
                    }
                    if args.ruby_no_update {
                        plugin_actions.retain(|a| a != "ruby");
                    }
                    if args.ruby_save {
                        plugin_actions.push("ruby-save".to_string());
                    }
                    if args.ruby_no_save {
                        plugin_actions.retain(|a| a != "ruby-save");
                    }
                    if args.ruby_restore {
                        plugin_actions.push("ruby-restore".to_string());
                    }
                    if args.ruby_no_restore {
                        plugin_actions.retain(|a| a != "ruby-restore");
                    }
                }
                _ => {}
            }

            // If no actions specified for this plugin, use default (update)
            if plugin_actions.is_empty() {
                plugin_actions.push(plugin.clone());
            }

            // Dedupe within this plugin
            plugin_actions.sort();
            plugin_actions.dedup();
            actions.extend(plugin_actions);
        }

        // Dedupe globally
        actions.sort();
        actions.dedup();
    }

    // -- Execute plugin actions --
    logger.log(&format!(
        "{} v{} Main → Start",
        config.app_name,
        env!("CARGO_PKG_VERSION")
    ));

    let mut results: Vec<(&str, bool)> = Vec::new();

    for action in &actions {
        match action.as_str() {
            "trim-logfile" => {
                let r = trim_logfile(&config, &mut logger);
                results.push((action, r.is_ok()));
            }
            _ => {
                let r = rt.block_on(plugin_registry.execute_action(
                    action,
                    &config,
                    &insights,
                    &mut logger,
                ));
                results.push((action, r.is_ok()));
                if let Err(e) = r {
                    logger.error(&e.to_string());
                }
            }
        }
    }

    logger.log(&format!(
        "{} v{} Main → End",
        config.app_name,
        env!("CARGO_PKG_VERSION")
    ));

    if config.show_header {
        let success_count = results.iter().filter(|(_, s)| *s).count();
        let fail_count = results.iter().filter(|(_, s)| !*s).count();
        logger.log(&format!(
            "{}   {} succeeded, {} failed",
            config.app_name, success_count, fail_count
        ));
        if !results.is_empty() {
            logger.log(&format!("{}   Summary:", config.app_name));
            for (action, ok) in &results {
                let status = if *ok { "OK" } else { "FAIL" };
                logger.log(&format!(
                    "{}     {:<25} {}",
                    config.app_name, action, status
                ));
            }
        }
    }

    let fail_count = results.iter().filter(|(_, s)| !*s).count();

    if fail_count > 0 {
        notify_result(&config, &insights, fail_count as u32);
        Ok(ExitCode::FAILURE)
    } else {
        notify_result(&config, &insights, 0);
        Ok(ExitCode::SUCCESS)
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn apply_plugin_overrides(
    args: &Args,
    registry: &PluginRegistry,
    config: &mut Config,
) -> Result<()> {
    for plugin in &args.enable_plugin {
        if registry.get_plugin(plugin).is_some() {
            config.apply_plugin_enabled(plugin, true);
        } else {
            anyhow::bail!(
                "Unknown plugin: {} (valid: {})",
                plugin,
                registry
                    .get_all_metadata()
                    .iter()
                    .map(|m| m.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }
    for plugin in &args.disable_plugin {
        if registry.get_plugin(plugin).is_some() {
            config.apply_plugin_enabled(plugin, false);
        } else {
            anyhow::bail!(
                "Unknown plugin: {} (valid: {})",
                plugin,
                registry
                    .get_all_metadata()
                    .iter()
                    .map(|m| m.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }
    Ok(())
}

fn populate_default_actions(config: &Config, insights: &Insights, actions: &mut Vec<String>) {
    if config.plugins_enabled.os.unwrap_or(true) {
        actions.push("os".to_string());
    }
    if config.plugins_enabled.brew.unwrap_or(false) && insights.has_brew {
        actions.extend_from_slice(&["brew".to_string(), "brew-save".to_string()]);
    }
    if config.plugins_enabled.cargo.unwrap_or(false) && insights.has_cargo {
        actions.extend_from_slice(&["cargo".to_string(), "cargo-save".to_string()]);
    }
    if config.plugins_enabled.nvim.unwrap_or(false) {
        actions.push("nvim".to_string());
    }
    if config.plugins_enabled.npm.unwrap_or(false) && insights.has_npm {
        actions.extend_from_slice(&["npm".to_string(), "npm-save".to_string()]);
    }
    if config.plugins_enabled.pip.unwrap_or(false) && insights.has_pip {
        actions.push("pip".to_string());
    }
    if config.plugins_enabled.rustup.unwrap_or(true) && insights.has_rustup {
        actions.push("rustup".to_string());
    }
    if config.plugins_enabled.flatpak.unwrap_or(false) && insights.has_flatpak {
        actions.push("flatpak".to_string());
    }
    if config.plugins_enabled.snap.unwrap_or(false) && insights.has_snap {
        actions.push("snap".to_string());
    }
    if config.plugins_enabled.vscode.unwrap_or(true) && insights.has_vscode {
        actions.push("vscode".to_string());
    }
    if config.plugins_enabled.docker.unwrap_or(false) && insights.has_docker {
        actions.push("docker".to_string());
    }
    if config.plugins_enabled.gem.unwrap_or(true) && insights.has_gem {
        actions.push("gem".to_string());
    }
    if config.plugins_enabled.deno.unwrap_or(true) && insights.has_deno {
        actions.push("deno".to_string());
    }
    if config.plugins_enabled.uv.unwrap_or(false) && insights.has_uv {
        actions.extend_from_slice(&["uv".to_string(), "uv-save".to_string()]);
    }
    if config.plugins_enabled.yarn.unwrap_or(false) && insights.has_yarn {
        actions.push("yarn".to_string());
    }
    if config.plugins_enabled.go.unwrap_or(false) && insights.has_go {
        actions.push("go".to_string());
    }
    if config.plugins_enabled.gem.unwrap_or(false) && insights.has_gem {
        actions.extend_from_slice(&["gem".to_string(), "gem-save".to_string()]);
    }
    actions.push("trim-logfile".to_string());
}

fn print_plugin_list(
    config: &Config,
    insights: &Insights,
    rt: &tokio::runtime::Runtime,
    registry: &PluginRegistry,
) {
    println!(
        "{:<20} {:<10} {:<10}  Description",
        "Plugin", "Enabled", "Available"
    );
    println!("{:-<20} {:-<10} {:-<10}  {:-<40}", "", "", "", "");
    for metadata in registry.get_all_metadata() {
        let enabled = match metadata.name.as_str() {
            "brew" => config.plugins_enabled.brew.unwrap_or(false),
            "cargo" => config.plugins_enabled.cargo.unwrap_or(false),
            "deno" => config.plugins_enabled.deno.unwrap_or(false),
            "docker" => config.plugins_enabled.docker.unwrap_or(false),
            "flatpak" => config.plugins_enabled.flatpak.unwrap_or(false),
            "gem" => config.plugins_enabled.gem.unwrap_or(false),
            "nvim" => config.plugins_enabled.nvim.unwrap_or(false),
            "npm" => config.plugins_enabled.npm.unwrap_or(false),
            "os" => config.plugins_enabled.os.unwrap_or(false),
            "pip" => config.plugins_enabled.pip.unwrap_or(false),
            "rustup" => config.plugins_enabled.rustup.unwrap_or(false),
            "snap" => config.plugins_enabled.snap.unwrap_or(false),
            "uv" => config.plugins_enabled.uv.unwrap_or(false),
            "vscode" => config.plugins_enabled.vscode.unwrap_or(false),
            "yarn" => config.plugins_enabled.yarn.unwrap_or(false),
            "go" => config.plugins_enabled.go.unwrap_or(false),
            _ => true,
        };
        let plugin = registry.get_plugin(&metadata.name).unwrap();
        let available = rt.block_on(plugin.check_available(config, insights));
        println!(
            "{:<20} {:<10} {:<10}  {}",
            metadata.name,
            if enabled { "yes" } else { "no" },
            if available { "yes" } else { "no" },
            metadata.description
        );
    }
}

fn notify_result(config: &Config, insights: &Insights, fail_count: u32) {
    if !config.notify {
        return;
    }
    let msg = if fail_count > 0 {
        format!("{}: {} action(s) failed", config.app_name, fail_count)
    } else {
        format!("{}: all actions completed successfully", config.app_name)
    };
    if insights.is_darwin {
        let escaped_msg = msg.replace('\\', "\\\\").replace('"', "\\\"");
        let escaped_title = config.app_name.replace('\\', "\\\\").replace('"', "\\\"");
        let _ = std::process::Command::new("/usr/bin/osascript")
            .args([
                "-e",
                &format!(
                    "display notification \"{}\" with title \"{}\"",
                    escaped_msg, escaped_title
                ),
            ])
            .output();
    } else if insights.is_linux {
        let _ = std::process::Command::new("notify-send")
            .args([&config.app_name, &msg])
            .output();
    }
}

fn trim_logfile(config: &Config, logger: &mut Logger) -> Result<()> {
    let log_path = &config.log;

    if !log_path.exists() {
        return Ok(());
    }

    let max_lines = config.max_log_lines;

    let file = File::open(log_path)?;
    let reader = BufReader::new(file);
    let lines: Vec<String> = reader.lines().map_while(Result::ok).collect();
    let line_count = lines.len();

    if line_count <= max_lines {
        return Ok(());
    }

    let start = line_count.saturating_sub(max_lines);
    let trimmed: Vec<&String> = lines.iter().skip(start).collect();

    let mut file = OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(log_path)?;

    for line in &trimmed {
        writeln!(file, "{}", line)?;
    }

    logger.log(&format!(
        "Successfully trimmed log {:?} to {}",
        log_path, max_lines
    ));

    Ok(())
}
