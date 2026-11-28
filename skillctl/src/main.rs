use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Component, Path, PathBuf};

const MAX_DESCRIPTION_TOKENS: usize = 150;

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
    /// Cria o arquivo .skillctl.yaml no projeto de destino
    Init {
        /// Diretorio raiz do projeto onde o .skillctl.yaml sera criado
        #[arg(long, default_value = ".")]
        dest: PathBuf,
        /// Sobrescreve .skillctl.yaml caso ja exista
        #[arg(long)]
        force: bool,
    },
    /// Lista todas as skills registradas no manifest.yaml
    List,
    /// Valida o manifest.yaml e aplica o linter estrutural em cada SKILL.md
    Validate,
    /// Sincroniza as skills resolvidas pelas 3 camadas para os diretorios de cada agente
    Sync {
        /// Diretorio raiz do projeto onde as pastas dos agentes serao criadas
        #[arg(long, default_value = ".")]
        dest: PathBuf,
        /// Apenas exibe o que seria copiado, sem gravar arquivos
        #[arg(long)]
        dry_run: bool,
        /// Ignora as camadas e sincroniza todas as skills do manifest.yaml
        #[arg(long)]
        all: bool,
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

#[derive(Deserialize, Default)]
struct LayerConfig {
    #[serde(default)]
    skills: Vec<String>,
}

fn load_manifest(path: &Path) -> Result<Manifest> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("nao foi possivel ler o manifesto em {}", path.display()))?;
    let manifest: Manifest = serde_yaml::from_str(&raw)
        .with_context(|| format!("YAML invalido em {}", path.display()))?;
    Ok(manifest)
}

fn load_layer_if_exists(path: &Path) -> Result<Option<LayerConfig>> {
    if !path.is_file() {
        return Ok(None);
    }
    let raw = fs::read_to_string(path)
        .with_context(|| format!("nao foi possivel ler camada em {}", path.display()))?;
    if raw.trim().is_empty() {
        return Ok(Some(LayerConfig::default()));
    }
    let cfg: LayerConfig = serde_yaml::from_str(&raw)
        .with_context(|| format!("YAML invalido na camada {}", path.display()))?;
    Ok(Some(cfg))
}

fn extract_frontmatter_and_body(content: &str) -> Result<(&str, &str)> {
    let rest = content
        .strip_prefix("---\n")
        .or_else(|| content.strip_prefix("---\r\n"))
        .context("SKILL.md precisa comecar com frontmatter YAML ('---')")?;

    if let Some(idx) = rest.find("\n---") {
        let fm = &rest[..idx];
        let after = &rest[idx + 4..];
        let body = after
            .strip_prefix("\r\n")
            .or_else(|| after.strip_prefix('\n'))
            .unwrap_or(after);
        Ok((fm, body))
    } else {
        bail!("SKILL.md nao possui fechamento '---' no frontmatter YAML");
    }
}

fn estimate_tokens(text: &str) -> usize {
    text.trim().chars().count().div_ceil(4)
}

fn lint_skill_content(expected_name: &str, content: &str, location: &str) -> Result<()> {
    let (fm_raw, body) = extract_frontmatter_and_body(content)
        .with_context(|| format!("frontmatter invalido em {}", location))?;
    let fm: SkillFrontmatter = serde_yaml::from_str(fm_raw)
        .with_context(|| format!("YAML invalido no frontmatter de {}", location))?;

    if fm.name != expected_name {
        bail!(
            "divergencia de nome em {}: manifest tem '{}', SKILL.md tem '{}'",
            location,
            expected_name,
            fm.name
        );
    }

    let desc = fm.description.trim();
    if desc.is_empty() {
        bail!("description vazia em {}", location);
    }

    let approx_tokens = estimate_tokens(desc);
    if approx_tokens > MAX_DESCRIPTION_TOKENS {
        bail!(
            "description muito longa em {}: ~{} tokens (limite: {})",
            location,
            approx_tokens,
            MAX_DESCRIPTION_TOKENS
        );
    }

    let has_numbered_step = body
        .lines()
        .any(|line| line.trim_start().starts_with("1. "));
    if !has_numbered_step {
        bail!(
            "ausencia de passos numerados (ex: '1. ...') em {}",
            location
        );
    }

    let has_error_section = body.lines().any(|line| {
        let trimmed = line.trim_start();
        if !trimmed.starts_with("## ") {
            return false;
        }
        let lower = trimmed.to_lowercase();
        lower.contains("erro") || lower.contains("error")
    });
    if !has_error_section {
        bail!(
            "ausencia de secao de tratamento de erro ('## Tratamento de erro' ou '## Error handling') em {}",
            location
        );
    }

    Ok(())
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

fn cmd_init(dest: &Path, force: bool) -> Result<()> {
    fs::create_dir_all(dest)
        .with_context(|| format!("nao foi possivel criar diretorio {}", dest.display()))?;

    let config_path = dest.join(".skillctl.yaml");
    if config_path.exists() && !force {
        bail!(
            "{} ja existe. Use --force para sobrescrever.",
            config_path.display()
        );
    }

    let template = "\
# Configuracao de skills do repositorio (camada 2 - aditiva)
# Skills always-on sao incluidas automaticamente pelo skillctl.
# Adicione abaixo nomes extras de skills (core ou domain) presentes no manifest.yaml:
skills: []
";

    fs::write(&config_path, template)
        .with_context(|| format!("nao foi possivel gravar {}", config_path.display()))?;

    println!("Criado: {}", config_path.display());
    Ok(())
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
    let mut seen_names = BTreeSet::<&str>::new();

    for skill in &manifest.skills {
        ensure_safe_name(&skill.name)?;
        if !seen_names.insert(skill.name.as_str()) {
            bail!("skill duplicada no manifest.yaml: '{}'", skill.name);
        }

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
        let location = skill_md.display().to_string();
        lint_skill_content(&skill.name, &content, &location)?;
    }

    println!(
        "OK: {} skill(s) e {} target(s) validados com sucesso.",
        manifest.skills.len(),
        manifest.targets.len()
    );
    Ok(())
}

fn resolve_skills<'a>(
    manifest: &'a Manifest,
    dest: &Path,
    all: bool,
) -> Result<Vec<&'a SkillEntry>> {
    if all {
        return Ok(manifest.skills.iter().collect());
    }

    let known: BTreeMap<&str, &SkillEntry> = manifest
        .skills
        .iter()
        .map(|s| (s.name.as_str(), s))
        .collect();

    let mut selected = BTreeSet::<String>::new();

    for skill in &manifest.skills {
        if skill.tier == "always-on" {
            selected.insert(skill.name.clone());
        }
    }

    let mut layer_paths: Vec<(&str, PathBuf)> = Vec::new();
    if let Some(home) = env::var_os("HOME") {
        layer_paths.push((
            "global",
            PathBuf::from(home).join(".config/skillctl/config.yaml"),
        ));
    }
    layer_paths.push(("repo", dest.join(".skillctl.yaml")));
    layer_paths.push(("local", dest.join(".skillctl.local.yaml")));

    for (layer_name, path) in layer_paths {
        if let Some(cfg) = load_layer_if_exists(&path)? {
            for skill_name in cfg.skills {
                if !known.contains_key(skill_name.as_str()) {
                    bail!(
                        "skill '{}' configurada na camada {} ({}) nao existe no manifest.yaml",
                        skill_name,
                        layer_name,
                        path.display()
                    );
                }
                selected.insert(skill_name);
            }
        }
    }

    let resolved = manifest
        .skills
        .iter()
        .filter(|s| selected.contains(&s.name))
        .collect();

    Ok(resolved)
}

fn cmd_sync(manifest: &Manifest, dest: &Path, dry_run: bool, all: bool) -> Result<()> {
    cmd_validate(manifest)?;
    let selected_skills = resolve_skills(manifest, dest, all)?;

    let mut total_files = 0usize;

    for (target_name, target_rel) in &manifest.targets {
        let target_base = dest.join(target_rel);
        for skill in &selected_skills {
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
        println!(
            "Dry-run concluido ({} skill(s) selecionadas). Nenhum arquivo foi gravado.",
            selected_skills.len()
        );
    } else {
        println!(
            "Sync concluido: {} skill(s), {} arquivo(s) copiados para {}.",
            selected_skills.len(),
            total_files,
            dest.display()
        );
    }

    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Init { dest, force } => cmd_init(&dest, force)?,
        Commands::List => {
            let manifest = load_manifest(&cli.manifest)?;
            cmd_list(&manifest);
        }
        Commands::Validate => {
            let manifest = load_manifest(&cli.manifest)?;
            cmd_validate(&manifest)?;
        }
        Commands::Sync { dest, dry_run, all } => {
            let manifest = load_manifest(&cli.manifest)?;
            cmd_sync(&manifest, &dest, dry_run, all)?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_skill() {
        let doc = "\
---
name: sample-skill
description: Executa revisao de codigo. Use ao revisar PRs.
---

# Sample Skill

1. Verifique o diff.

## Tratamento de erro

- Informe a falha.
";
        assert!(lint_skill_content("sample-skill", doc, "test").is_ok());
    }

    #[test]
    fn rejects_description_over_token_limit() {
        let long_desc = "a".repeat(601);
        let doc = format!(
            "---\nname: sample-skill\ndescription: {}\n---\n\n1. Passo.\n\n## Tratamento de erro\n- Erro.\n",
            long_desc
        );
        let err = lint_skill_content("sample-skill", &doc, "test").unwrap_err();
        assert!(err.to_string().contains("description muito longa"));
    }

    #[test]
    fn rejects_missing_numbered_steps() {
        let doc = "\
---
name: sample-skill
description: Descricao curta.
---

# Sample Skill

- Item sem numero.

## Tratamento de erro

- Erro.
";
        let err = lint_skill_content("sample-skill", doc, "test").unwrap_err();
        assert!(err.to_string().contains("passos numerados"));
    }

    #[test]
    fn rejects_missing_error_section() {
        let doc = "\
---
name: sample-skill
description: Descricao curta.
---

# Sample Skill

1. Execute a verificacao.
";
        let err = lint_skill_content("sample-skill", doc, "test").unwrap_err();
        assert!(err.to_string().contains("tratamento de erro"));
    }
}
