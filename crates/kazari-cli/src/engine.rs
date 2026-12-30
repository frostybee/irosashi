use std::path::{Path, PathBuf};

use clap::Args;
use kazari_rs::{Config, FileConfig, Kazari, ProcessFile};

use crate::Fail;
use crate::backend::{Backend, EngineKind};

pub const DEFAULT_LIGHT_THEME: &str = "github-light";
pub const DEFAULT_DARK_THEME: &str = "github-dark";

const CONFIG_NAMES: [&str; 3] = [
    "kazari.config.yaml",
    "kazari.config.yml",
    "kazari.config.json",
];

#[derive(Args, Debug, Default, Clone)]
pub struct EngineArgs {
    /// Config file path (default: auto-discover kazari.config.yaml|.yml|.json in the target
    /// directory, then the working directory)
    #[arg(long, value_name = "PATH")]
    pub config: Option<PathBuf>,

    /// Highlighting backend (overrides the config file's `engine` key; default irosashi)
    #[arg(long, value_enum)]
    pub engine: Option<EngineKind>,

    /// Light syntax theme: a bundled name, or a path to a VS Code .json theme (overrides config)
    #[arg(long, value_name = "NAME|PATH")]
    pub theme_light: Option<String>,

    /// Dark syntax theme: a bundled name, or a path to a VS Code .json theme (overrides config)
    #[arg(long, value_name = "NAME|PATH")]
    pub theme_dark: Option<String>,

    /// Minimum WCAG contrast ratio of token colours, 0 to 21 (default 5.5; overrides config; 0 turns it off)
    #[arg(long, value_name = "RATIO")]
    pub min_contrast: Option<f64>,
}

/// A config file resolved from the flags, the target directory or the working directory.
pub struct LoadedConfig {
    pub path: PathBuf,
    pub file: FileConfig,
}

/// An explicit path must exist and parse; auto discovery probes the target dir then the
/// working directory and finding nothing is fine. Parse errors are always hard errors.
pub fn load_file_config(explicit: Option<&Path>, dir: &Path) -> Result<Option<LoadedConfig>, Fail> {
    if let Some(path) = explicit {
        return parse_config_file(path).map(Some);
    }
    for d in [dir, Path::new(".")] {
        for name in CONFIG_NAMES {
            let path = d.join(name);
            if path.is_file() {
                return parse_config_file(&path).map(Some);
            }
        }
    }
    Ok(None)
}

fn parse_config_file(path: &Path) -> Result<LoadedConfig, Fail> {
    let data = std::fs::read_to_string(path)
        .map_err(|e| Fail::new(format!("reading config {}: {e}", path.display())))?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    let parsed = match ext.as_str() {
        "yaml" | "yml" => FileConfig::from_yaml(&data),
        "json" => FileConfig::from_json(&data),
        _ => {
            return Err(Fail::new(format!(
                "config {}: unsupported extension, use .yaml, .yml, or .json",
                path.display()
            )));
        }
    };
    let file = parsed.map_err(|e| Fail::new(format!("config {}: {e}", path.display())))?;
    Ok(LoadedConfig {
        path: path.to_path_buf(),
        file,
    })
}

/// Everything a subcommand needs after the engine is built.
pub struct Engine {
    pub kazari: Kazari,
    pub process: Option<ProcessFile>,
    pub config_path: Option<PathBuf>,
}

impl EngineArgs {
    /// Constructs the backend to build on: the flag, else the config file's `engine`
    /// key, else Irosashi. `dir` is where config discovery starts. The config file's
    /// `syntaxes` folders are added to the syntect backend, relative ones resolved
    /// against the config file's folder; with the Irosashi backend the key is an error.
    /// Its `customThemes` files are registered under their names, resolved the same way.
    pub fn backend(&self, dir: &Path) -> Result<Backend, Fail> {
        let loaded = load_file_config(self.config.as_deref(), dir)?;
        let kind = match self.engine {
            Some(kind) => kind,
            None => loaded
                .as_ref()
                .and_then(|l| l.file.engine)
                .map(EngineKind::from)
                .unwrap_or_default(),
        };
        let mut backend = kind.create()?;
        if let Some(l) = &loaded {
            let config_dir = l.path.parent().unwrap_or(Path::new(""));
            for folder in l.file.syntaxes.iter().flatten() {
                backend
                    .add_syntax_dir(&config_dir.join(folder))
                    .map_err(|e| {
                        Fail::new(format!("config {}: {}", l.path.display(), e.message))
                    })?;
            }
            for (name, file) in l.file.custom_themes.iter().flatten() {
                crate::themes::load_custom_theme(&mut backend, name, &config_dir.join(file))
                    .map_err(|e| Fail::new(format!("config {}: {e}", l.path.display())))?;
            }
        }
        Ok(backend)
    }

    /// Resolves the config file and themes, validates the theme names against the
    /// backend's set and builds the engine. `dir` is where config discovery starts.
    pub fn build(&self, dir: &Path, backend: Backend) -> Result<Engine, Fail> {
        self.build_with(dir, backend, |_| {})
    }

    /// Like `build`, with a hook that adjusts the config after the file config is applied
    /// and before the engine is built.
    pub fn build_with(
        &self,
        dir: &Path,
        backend: Backend,
        configure: impl FnOnce(&mut Config),
    ) -> Result<Engine, Fail> {
        self.build_with_defaults(dir, backend, |_| {}, configure)
    }

    /// Like `build_with`, with a second hook that sets command defaults before the file
    /// config is applied, so an explicit key in the file still wins over them.
    pub fn build_with_defaults(
        &self,
        dir: &Path,
        backend: Backend,
        defaults: impl FnOnce(&mut Config),
        configure: impl FnOnce(&mut Config),
    ) -> Result<Engine, Fail> {
        if let Some(ratio) = self.min_contrast
            && !(0.0..=21.0).contains(&ratio)
        {
            return Err(Fail::new(format!(
                "min-contrast must be between 0 and 21, got {ratio}"
            )));
        }
        let loaded = load_file_config(self.config.as_deref(), dir)?;
        let (config_path, file) = match loaded {
            Some(l) => (Some(l.path), Some(l.file)),
            None => (None, None),
        };

        let config_dir = config_path.as_deref().and_then(Path::parent);
        let mut light = DEFAULT_LIGHT_THEME.to_owned();
        let mut dark = Some(DEFAULT_DARK_THEME.to_owned());
        if let Some(themes) = file.as_ref().and_then(|f| f.themes.as_ref()) {
            if let Some(l) = &themes.light {
                light = crate::themes::resolve_theme_value(l, config_dir);
            }
            match themes.dark.as_deref() {
                Some("") => dark = None,
                Some(d) => dark = Some(crate::themes::resolve_theme_value(d, config_dir)),
                None => {}
            }
        }
        if let Some(t) = &self.theme_light {
            light = t.clone();
        }
        if let Some(t) = &self.theme_dark {
            dark = Some(t.clone());
        }
        let dark_or_light = dark.as_deref().unwrap_or(&light);
        crate::themes::load_theme_files(&backend, &light, dark_or_light).map_err(Fail::new)?;
        // syntect maps any name to one of its bundled themes, so only Irosashi's exact
        // name set is validated. Theme files loaded above are in that set.
        if backend.kind() == EngineKind::Irosashi {
            crate::themes::validate_theme_names(&backend.themes(), &light, dark_or_light)
                .map_err(Fail::new)?;
        }

        let mut config = Config::default();
        defaults(&mut config);
        let process = match file {
            Some(f) => {
                let process = f.process.clone();
                f.apply(&mut config).map_err(|e| Fail::new(e.to_string()))?;
                process
            }
            None => None,
        };
        if let Some(ratio) = self.min_contrast {
            config.min_contrast = ratio;
        }
        configure(&mut config);
        let kazari = Kazari::builder(backend.into_highlighter())
            .config(config)
            .themes(&light, dark.as_deref())
            .warning_handler(|msg| eprintln!("{msg}"))
            .build()
            .map_err(|e| Fail::new(e.to_string()))?;
        Ok(Engine {
            kazari,
            process,
            config_path,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn irosashi() -> Backend {
        Backend::Irosashi(Box::new(irosashi::Highlighter::new().unwrap()))
    }

    #[test]
    fn engine_resolution_order() {
        let tmp = tempfile::tempdir().unwrap();
        let args = EngineArgs::default();
        assert_eq!(
            args.backend(tmp.path()).ok().unwrap().kind(),
            EngineKind::Irosashi
        );
        std::fs::write(tmp.path().join("kazari.config.yaml"), "engine: syntect\n").unwrap();
        assert_eq!(
            args.backend(tmp.path()).ok().unwrap().kind(),
            EngineKind::Syntect
        );
        let args = EngineArgs {
            engine: Some(EngineKind::Irosashi),
            ..Default::default()
        };
        assert_eq!(
            args.backend(tmp.path()).ok().unwrap().kind(),
            EngineKind::Irosashi
        );
    }

    const KZDEMO_SYNTAX: &str = "%YAML 1.2\n---\nname: Kazari Demo\nfile_extensions: [kzdemo]\nscope: source.kzdemo\ncontexts:\n  main:\n    - match: '\\b(fn|say)\\b'\n      scope: keyword.control.kzdemo\n";

    #[test]
    fn config_syntaxes_are_loaded_relative_to_the_config_file() {
        let tmp = tempfile::tempdir().unwrap();
        let site = tmp.path().join("site");
        std::fs::create_dir_all(site.join("syn")).unwrap();
        std::fs::write(site.join("syn/kzdemo.sublime-syntax"), KZDEMO_SYNTAX).unwrap();
        let config = site.join("kazari.config.yaml");
        std::fs::write(&config, "engine: syntect\nsyntaxes:\n  - syn\n").unwrap();

        // Discovered from the target directory, and named explicitly from elsewhere:
        // either way `syn` is looked up beside the config file.
        let discovered = EngineArgs::default().backend(&site).ok().unwrap();
        assert!(discovered.languages().contains(&"Kazari Demo".to_owned()));
        let explicit = EngineArgs {
            config: Some(config.clone()),
            ..Default::default()
        };
        let backend = explicit.backend(tmp.path()).ok().unwrap();
        assert_eq!(
            backend.detect_language("a.kzdemo").as_deref(),
            Some("kzdemo")
        );

        let plain = EngineKind::Syntect.create().unwrap();
        assert!(!plain.languages().contains(&"Kazari Demo".to_owned()));
    }

    #[test]
    fn config_syntaxes_errors_name_the_config_and_the_cause() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join("kazari.config.yaml");

        std::fs::write(&config, "engine: syntect\nsyntaxes: [missing]\n").unwrap();
        let err = EngineArgs::default().backend(tmp.path()).err().unwrap();
        assert!(
            err.message.contains("kazari.config.yaml"),
            "{}",
            err.message
        );
        assert!(err.message.contains("missing"), "{}", err.message);

        std::fs::create_dir_all(tmp.path().join("syn")).unwrap();
        std::fs::write(&config, "syntaxes: [syn]\n").unwrap();
        let err = EngineArgs::default().backend(tmp.path()).err().unwrap();
        assert!(err.message.contains("syntect"), "{}", err.message);

        let forced = EngineArgs {
            engine: Some(EngineKind::Syntect),
            ..Default::default()
        };
        assert!(forced.backend(tmp.path()).is_ok());
        let overridden = EngineArgs {
            engine: Some(EngineKind::Irosashi),
            ..Default::default()
        };
        std::fs::write(&config, "engine: syntect\nsyntaxes: [syn]\n").unwrap();
        assert!(overridden.backend(tmp.path()).is_err());
    }

    #[test]
    fn syntect_backend_accepts_any_theme_name() {
        let tmp = tempfile::tempdir().unwrap();
        let args = EngineArgs {
            theme_light: Some("no-such-light".into()),
            ..Default::default()
        };
        let e = args
            .build(tmp.path(), EngineKind::Syntect.create().unwrap())
            .ok()
            .unwrap();
        assert_eq!(e.kazari.config().light_theme, "no-such-light");
        assert!(args.build(tmp.path(), irosashi()).is_err());
    }

    #[test]
    fn discovery_probes_dir_then_cwd_and_tolerates_absence() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(load_file_config(None, tmp.path()).unwrap().is_none());
        std::fs::write(
            tmp.path().join("kazari.config.yml"),
            "themes:\n  light: nord\n",
        )
        .unwrap();
        let l = load_file_config(None, tmp.path()).ok().flatten().unwrap();
        assert_eq!(l.path, tmp.path().join("kazari.config.yml"));
        assert_eq!(l.file.themes.unwrap().light.as_deref(), Some("nord"));
    }

    #[test]
    fn explicit_path_errors_are_hard() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("nope.yaml");
        let err = load_file_config(Some(&missing), tmp.path()).err().unwrap();
        assert!(err.message.starts_with("reading config"), "{}", err.message);
        let bad = tmp.path().join("kazari.config.toml");
        std::fs::write(&bad, "x").unwrap();
        let err = load_file_config(Some(&bad), tmp.path()).err().unwrap();
        assert!(
            err.message.contains("unsupported extension"),
            "{}",
            err.message
        );
        let json = tmp.path().join("c.json");
        std::fs::write(
            &json,
            "{\"themes\":{\"light\":\"nord\"},\"process\":{\"concurrency\":0}}",
        )
        .unwrap();
        let err = load_file_config(Some(&json), tmp.path()).err().unwrap();
        assert!(
            err.message.contains("process.concurrency"),
            "{}",
            err.message
        );
    }

    #[test]
    fn command_defaults_lose_to_the_file_and_the_file_loses_to_configure() {
        let build = |yaml: &str, off: bool| {
            let tmp = tempfile::tempdir().unwrap();
            std::fs::write(tmp.path().join("kazari.config.yaml"), yaml).unwrap();
            let e = EngineArgs::default()
                .build_with_defaults(
                    tmp.path(),
                    irosashi(),
                    |c| c.code_groups = true,
                    |c| {
                        if off {
                            c.code_groups = false;
                        }
                    },
                )
                .ok()
                .unwrap();
            e.kazari.config().code_groups
        };
        assert!(build("copyButton: true\n", false));
        assert!(!build("codeGroups: false\n", false));
        assert!(!build("codeGroups: true\n", true));
    }

    #[test]
    fn min_contrast_flag_overrides_the_config_file() {
        let build = |flag: Option<f64>| {
            let tmp = tempfile::tempdir().unwrap();
            std::fs::write(tmp.path().join("kazari.config.yaml"), "minContrast: 3\n").unwrap();
            let args = EngineArgs {
                min_contrast: flag,
                ..Default::default()
            };
            args.build(tmp.path(), irosashi())
                .map(|e| e.kazari.config().min_contrast)
        };
        assert_eq!(build(None).ok(), Some(3.0));
        assert_eq!(build(Some(7.0)).ok(), Some(7.0));
        assert_eq!(build(Some(0.0)).ok(), Some(0.0));
        for bad in [22.0, -1.0, f64::NAN] {
            let err = build(Some(bad)).err().unwrap();
            assert!(
                err.message
                    .starts_with("min-contrast must be between 0 and 21"),
                "{}",
                err.message
            );
        }
    }

    #[test]
    fn theme_resolution_order() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("kazari.config.yaml"),
            "themes:\n  light: nord\n  dark: dracula\nprocess:\n  hashedAssets: true\n",
        )
        .unwrap();
        let args = EngineArgs {
            theme_dark: Some("github-dark".into()),
            ..Default::default()
        };
        let e = args.build(tmp.path(), irosashi()).ok().unwrap();
        assert_eq!(e.kazari.config().light_theme, "nord");
        assert_eq!(e.kazari.config().dark_theme.as_deref(), Some("github-dark"));
        assert_eq!(e.process.unwrap().hashed_assets, Some(true));
        assert!(e.config_path.is_some());

        let args = EngineArgs {
            theme_light: Some("github-ligth".into()),
            ..Default::default()
        };
        let err = args.build(tmp.path(), irosashi()).err().unwrap();
        assert!(
            err.message.contains("did you mean \"github-light\"?"),
            "{}",
            err.message
        );
    }
}
