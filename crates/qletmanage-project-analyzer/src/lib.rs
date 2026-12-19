use qletmanage_core::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;
use walkdir::WalkDir;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ProjectEcosystem {
    Rust,
    Python,
    NodeJs,
    JavaScriptTypeScript,
    JavaKotlin,
    Go,
    Cpp,
    DotNet,
    Php,
    Ruby,
    Swift,
    DartFlutter,
    UnityUnreal,
}

impl ProjectEcosystem {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::Python => "Python",
            Self::NodeJs => "Node.js",
            Self::JavaScriptTypeScript => "JavaScript / TypeScript",
            Self::JavaKotlin => "Java / Kotlin",
            Self::Go => "Go",
            Self::Cpp => "C / C++",
            Self::DotNet => "C# / .NET",
            Self::Php => "PHP",
            Self::Ruby => "Ruby",
            Self::Swift => "Swift",
            Self::DartFlutter => "Dart / Flutter",
            Self::UnityUnreal => "Unity / Unreal",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectAnalysis {
    pub project_name: String,
    pub ecosystems: Vec<ProjectEcosystem>,
    pub manifests: Vec<String>,
    pub generated_folders: Vec<String>,
    pub has_git: bool,
    pub has_readme: bool,
    pub has_license: bool,
    pub has_gitignore: bool,
    pub total_files: usize,
    pub total_bytes: u64,
    pub suggested_gitignore: String,
    pub suggested_readme: String,
}

pub fn analyze_project(root: &Path) -> Result<ProjectAnalysis> {
    let project_name = root
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("project")
        .to_string();

    let mut ecosystems = BTreeSet::new();
    let mut manifests = Vec::new();
    let mut generated_folders = BTreeSet::new();
    let mut total_files = 0usize;
    let mut total_bytes = 0u64;

    let has_git = root.join(".git").exists();
    let has_readme = root.join("README.md").exists() || root.join("readme.md").exists();
    let has_license = root.join("LICENSE").exists() || root.join("LICENSE.md").exists();
    let has_gitignore = root.join(".gitignore").exists();

    for entry in WalkDir::new(root)
        .max_depth(4)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let rel = entry
            .path()
            .strip_prefix(root)
            .unwrap_or(entry.path())
            .to_string_lossy()
            .replace('\\', "/");

        if rel.is_empty() || rel.starts_with(".git") {
            continue;
        }

        let name = entry.file_name().to_string_lossy().to_string();

        if entry.file_type().is_dir() {
            if matches!(
                name.as_str(),
                "target"
                    | "node_modules"
                    | ".venv"
                    | "venv"
                    | "__pycache__"
                    | "dist"
                    | "build"
                    | "out"
                    | ".next"
                    | ".nuxt"
                    | "bin"
                    | "obj"
                    | ".dart_tool"
                    | "Library"
                    | "Intermediate"
                    | "Binaries"
            ) {
                generated_folders.insert(rel);
            }
            continue;
        }

        total_files += 1;
        if let Ok(m) = entry.metadata() {
            total_bytes = total_bytes.saturating_add(m.len());
        }

        match name.as_str() {
            "Cargo.toml" => {
                ecosystems.insert(ProjectEcosystem::Rust);
                manifests.push(rel);
            }
            "pyproject.toml" | "requirements.txt" | "setup.py" | "Pipfile" => {
                ecosystems.insert(ProjectEcosystem::Python);
                manifests.push(rel);
            }
            "package.json" => {
                ecosystems.insert(ProjectEcosystem::NodeJs);
                ecosystems.insert(ProjectEcosystem::JavaScriptTypeScript);
                manifests.push(rel);
            }
            "tsconfig.json" => {
                ecosystems.insert(ProjectEcosystem::JavaScriptTypeScript);
                manifests.push(rel);
            }
            "pom.xml" | "build.gradle" | "build.gradle.kts" => {
                ecosystems.insert(ProjectEcosystem::JavaKotlin);
                manifests.push(rel);
            }
            "go.mod" => {
                ecosystems.insert(ProjectEcosystem::Go);
                manifests.push(rel);
            }
            "CMakeLists.txt" | "Makefile" | "meson.build" => {
                ecosystems.insert(ProjectEcosystem::Cpp);
                manifests.push(rel);
            }
            "composer.json" => {
                ecosystems.insert(ProjectEcosystem::Php);
                manifests.push(rel);
            }
            "Gemfile" => {
                ecosystems.insert(ProjectEcosystem::Ruby);
                manifests.push(rel);
            }
            "Package.swift" => {
                ecosystems.insert(ProjectEcosystem::Swift);
                manifests.push(rel);
            }
            "pubspec.yaml" => {
                ecosystems.insert(ProjectEcosystem::DartFlutter);
                manifests.push(rel);
            }
            _ => {
                if name.ends_with(".csproj") || name.ends_with(".sln") {
                    ecosystems.insert(ProjectEcosystem::DotNet);
                    manifests.push(rel);
                } else if name.ends_with(".uproject") || name == "ProjectVersion.txt" {
                    ecosystems.insert(ProjectEcosystem::UnityUnreal);
                    manifests.push(rel);
                }
            }
        }
    }

    let eco_vec: Vec<ProjectEcosystem> = ecosystems.into_iter().collect();
    let suggested_gitignore = build_gitignore(&eco_vec);
    let suggested_readme = build_readme(&project_name, &eco_vec, &manifests);

    Ok(ProjectAnalysis {
        project_name,
        ecosystems: eco_vec,
        manifests,
        generated_folders: generated_folders.into_iter().collect(),
        has_git,
        has_readme,
        has_license,
        has_gitignore,
        total_files,
        total_bytes,
        suggested_gitignore,
        suggested_readme,
    })
}

fn build_gitignore(ecosystems: &[ProjectEcosystem]) -> String {
    let mut lines = vec![
        "# Generated by QletManage Project Analyzer".to_string(),
        ".DS_Store".to_string(),
        "Thumbs.db".to_string(),
        ".env".to_string(),
        "*.log".to_string(),
    ];

    for eco in ecosystems {
        lines.push(String::new());
        lines.push(format!("# {}", eco.label()));
        match eco {
            ProjectEcosystem::Rust => {
                lines.push("target/".into());
                lines.push("**/*.rs.bk".into());
            }
            ProjectEcosystem::Python => {
                lines.push("__pycache__/".into());
                lines.push("*.py[cod]".into());
                lines.push(".venv/".into());
                lines.push("venv/".into());
                lines.push("dist/".into());
            }
            ProjectEcosystem::NodeJs | ProjectEcosystem::JavaScriptTypeScript => {
                lines.push("node_modules/".into());
                lines.push("dist/".into());
                lines.push(".next/".into());
                lines.push("coverage/".into());
            }
            ProjectEcosystem::JavaKotlin => {
                lines.push("target/".into());
                lines.push("build/".into());
                lines.push(".gradle/".into());
            }
            ProjectEcosystem::Go => {
                lines.push("bin/".into());
                lines.push("coverage.out".into());
            }
            ProjectEcosystem::Cpp => {
                lines.push("build/".into());
                lines.push("*.o".into());
                lines.push("*.obj".into());
            }
            ProjectEcosystem::DotNet => {
                lines.push("bin/".into());
                lines.push("obj/".into());
            }
            ProjectEcosystem::Php => lines.push("vendor/".into()),
            ProjectEcosystem::Ruby => lines.push("vendor/bundle/".into()),
            ProjectEcosystem::Swift => lines.push(".build/".into()),
            ProjectEcosystem::DartFlutter => {
                lines.push(".dart_tool/".into());
                lines.push("build/".into());
            }
            ProjectEcosystem::UnityUnreal => {
                lines.push("Library/".into());
                lines.push("Temp/".into());
                lines.push("Intermediate/".into());
                lines.push("Binaries/".into());
            }
        }
    }

    lines.join("\n") + "\n"
}

fn build_readme(name: &str, ecosystems: &[ProjectEcosystem], manifests: &[String]) -> String {
    let stack = if ecosystems.is_empty() {
        "General".to_string()
    } else {
        ecosystems
            .iter()
            .map(|e| e.label())
            .collect::<Vec<_>>()
            .join(", ")
    };

    let manifest_list = if manifests.is_empty() {
        "- No package manifests detected".to_string()
    } else {
        manifests
            .iter()
            .map(|m| format!("- `{m}`"))
            .collect::<Vec<_>>()
            .join("\n")
    };

    format!(
        "# {name}\n\n## Overview\n\nProject prepared with QletManage.\n\n- **Detected Stack:** {stack}\n\n## Manifests\n\n{manifest_list}\n\n## Getting Started\n\nDocument build, test, and usage instructions here.\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn detects_rust_and_node_project() {
        let dir = TempDir::new().expect("tempdir");
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[package]\nname = \"demo\"\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("package.json"), "{}").unwrap();
        std::fs::create_dir_all(dir.path().join("target")).unwrap();
        std::fs::create_dir_all(dir.path().join("node_modules")).unwrap();

        let analysis = analyze_project(dir.path()).expect("analyze");
        assert!(analysis.ecosystems.contains(&ProjectEcosystem::Rust));
        assert!(analysis.ecosystems.contains(&ProjectEcosystem::NodeJs));
        assert!(analysis.generated_folders.contains(&"target".to_string()));
        assert!(analysis
            .generated_folders
            .contains(&"node_modules".to_string()));
        assert!(analysis.suggested_gitignore.contains("target/"));
        assert!(analysis.suggested_gitignore.contains("node_modules/"));
    }
}
