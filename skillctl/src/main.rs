use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(name = "skillctl", about = "Gerencia e sincroniza agent skills")]
struct Cli {
    #[arg(long, default_value = "manifest.yaml")]
    manifest: PathBuf,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Lista todas as skills registradas no manifest.yaml
    List,
    /// Valida o manifest.yaml e o frontmatter YAML de cada SKILL.md
    Validate,
}

#[derive(Deserialize)]
struct Manifest {
    version: u32,
    targets: BTreeMap<String, String>,
    skills: Vec<SkillEntry>,
}

#[derive(Deserialize)]
struct SkillEntry {
    name: String,
    tier: String,
    path: PathBuf,
    owner: String,
}

#[derive(Deserialize)]
struct SkillFrontmatter {
    name: String,
    description: String,
}

fn load_manifest(path: &Path) -> Result<Manifest> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("nao foi possivel ler o manifesto em {}", path.display()))?;
    let manifest: Manifest = serde_yaml::from_str(&raw)
        .with_context(|| format!("YAML invalido em {}", path.display()))?;
    Ok(manifest)
}

fn extract_frontmatter(content: &str) -> Result<&str> {
    let rest = content
        .strip_prefix("---\n")
        .or_else(|| content.strip_prefix("---\r\n"))
        .context("SKILL.md precisa comecar com frontmatter YAML ('---')")?;

    if let Some(idx) = rest.find("\n---") {
        Ok(&rest[..idx])
    } else {
        bail!("SKILL.md nao possui fechamento '---' no frontmatter YAML");
    }
}

fn cmd_list(manifest: &Manifest) {
    println!("{:<25} {:<12} {:<18} {}", "NAME", "TIER", "OWNER", "PATH");
    for skill in &manifest.skills {
        println!(
            "{:<25} {:<12} {:<18} {}",
            skill.name,
            skill.tier,
            skill.owner,
            skill.path.display()
        );
    }
}

fn cmd_validate(manifest: &Manifest) -> Result<()> {
    if manifest.version != 1 {
        bail!("versao de manifesto nao suportada: {}", manifest.version);
    }
    if manifest.targets.is_empty() {
        bail!("manifest.yaml precisa definir ao menos um target");
    }

    let valid_tiers = ["always-on", "core", "domain"];

    for skill in &manifest.skills {
        if !valid_tiers.contains(&skill.tier.as_str()) {
            bail!(
                "skill '{}' usa tier invalido '{}' (esperado: always-on, core ou domain)",
                skill.name,
                skill.tier
            );
        }

        let skill_md = skill.path.join("SKILL.md");
        if !skill_md.is_file() {
            bail!(
                "arquivo obrigatorio ausente para '{}': {}",
                skill.name,
                skill_md.display()
            );
        }

        let content = fs::read_to_string(&skill_md)
            .with_context(|| format!("erro ao ler {}", skill_md.display()))?;
        let fm_raw = extract_frontmatter(&content)
            .with_context(|| format!("frontmatter invalido em {}", skill_md.display()))?;
        let fm: SkillFrontmatter = serde_yaml::from_str(fm_raw)
            .with_context(|| format!("YAML invalido no frontmatter de {}", skill_md.display()))?;

        if fm.name != skill.name {
            bail!(
                "divergencia de nome em {}: manifest tem '{}', SKILL.md tem '{}'",
                skill_md.display(),
                skill.name,
                fm.name
            );
        }
        if fm.description.trim().is_empty() {
            bail!("description vazia em {}", skill_md.display());
        }
    }

    println!(
        "OK: {} skill(s) e {} target(s) validados com sucesso.",
        manifest.skills.len(),
        manifest.targets.len()
    );
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let manifest = load_manifest(&cli.manifest)?;

    match cli.command {
        Commands::List => cmd_list(&manifest),
        Commands::Validate => cmd_validate(&manifest)?,
    }

    Ok(())
}
