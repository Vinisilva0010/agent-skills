use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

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
    /// Sincroniza as skills validadas para os diretórios de cada agente no destino
    Sync {
        /// Diretório raiz do projeto onde as pastas dos agentes serão criadas
        #[arg(long, default_value = ".")]
        dest: PathBuf,
        /// Apenas exibe o que seria copiado, sem gravar arquivos
        #[arg(long)]
        dry_run: bool,
    },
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

fn ensure_safe_rel_path(path: &Path, label: &str) -> Result<()> {
    if path.is_absolute() {
        bail!("{} nao pode ser caminho absoluto: {}", label, path.display());
    }
    for comp in path.components() {
        match comp {
            Component::Normal(_) | Component::CurDir => {}
            _ => bail!("{} contem componente proibido: {}", label, path.display()),
        }
    }
    Ok(())
}

fn ensure_safe_name(name: &str) -> Result<()> {
    if name.is_empty() || name.contains('/') || name.contains('\\') || name.contains("..") {
        bail!("nome de skill invalido: '{}'", name);
    }
    Ok(())
}

fn copy_dir_safe(src: &Path, dst: &Path) -> Result<usize> {
    fs::create_dir_all(dst)
        .with_context(|| format!("nao foi possivel criar diretorio {}", dst.display()))?;

    let mut copied = 0;
    for entry in fs::read_dir(src)
        .with_context(|| format!("nao foi possivel ler diretorio {}", src.display()))?
    {
        let entry = entry?;
        let src_path = entry.path();
        let meta = fs::symlink_metadata(&src_path)
            .with_context(|| format!("erro ao inspecionar {}", src_path.display()))?;

        if meta.file_type().is_symlink() {
            bail!(
                "symlink bloqueado por seguranca em {}",
                src_path.display()
            );
        }

        let dst_path = dst.join(entry.file_name());
        if meta.is_dir() {
            copied += copy_dir_safe(&src_path, &dst_path)?;
        } else if meta.is_file() {
            fs::copy(&src_path, &dst_path).with_context(|| {
                format!(
                    "erro ao copiar {} para {}",
                    src_path.display(),
                    dst_path.display()
                )
            })?;
            copied += 1;
        }
    }

    Ok(copied)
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

    for (target_name, target_dir) in &manifest.targets {
        ensure_safe_rel_path(Path::new(target_dir), &format!("target '{}'", target_name))?;
    }

    let valid_tiers = ["always-on", "core", "domain"];

    for skill in &manifest.skills {
        ensure_safe_name(&skill.name)?;
        ensure_safe_rel_path(&skill.path, &format!("path da skill '{}'", skill.name))?;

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

fn cmd_sync(manifest: &Manifest, dest: &Path, dry_run: bool) -> Result<()> {
    cmd_validate(manifest)?;

    let mut total_files = 0usize;

    for (target_name, target_rel) in &manifest.targets {
        let target_base = dest.join(target_rel);
        for skill in &manifest.skills {
            let skill_dst = target_base.join(&skill.name);
            if dry_run {
                println!(
                    "[dry-run] [{}] {} -> {}",
                    target_name,
                    skill.path.display(),
                    skill_dst.display()
                );
            } else {
                let count = copy_dir_safe(&skill.path, &skill_dst)?;
                total_files += count;
                println!(
                    "[sync] [{}] {} -> {} ({} arquivo(s))",
                    target_name,
                    skill.path.display(),
                    skill_dst.display(),
                    count
                );
            }
        }
    }

    if dry_run {
        println!("Dry-run concluido. Nenhum arquivo foi gravado.");
    } else {
        println!(
            "Sync concluido: {} arquivo(s) copiados para {}.",
            total_files,
            dest.display()
        );
    }

    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let manifest = load_manifest(&cli.manifest)?;

    match cli.command {
        Commands::List => cmd_list(&manifest),
        Commands::Validate => cmd_validate(&manifest)?,
        Commands::Sync { dest, dry_run } => cmd_sync(&manifest, &dest, dry_run)?,
    }

    Ok(())
}
