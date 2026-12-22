use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::Parser;
use ignore::WalkBuilder;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// Zipper CLI: Fast, memory-safe repository zipping respecting .gitignore
#[derive(Parser, Debug)]
#[command(
    name = "zipper",
    version,
    about = "Zip files and directories like a pro while respecting .gitignore"
)]
struct Cli {
    /// Target input directory or file ("." = current directory)
    #[arg(default_value = ".")]
    input: PathBuf,

    /// Output zip path or destination directory (default: ~/Downloads)
    #[arg(short, num_args = 0..=1)]
    output: Option<Option<PathBuf>>,

    /// Enable zip64 for 4GB+ files
    #[arg(short, long)]
    large: bool,

    /// Allow .env* files and folders subject to Git rules (.env.example files allowed by default)
    #[arg(long, default_value_t = false)]
    include_secrets: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let (input_path, output_path) = resolve_paths(
        &cli.input,
        cli.output.as_ref().and_then(|path| path.as_deref()),
    )?;

    println!(
        "📦 Compressing: {} -> {}",
        input_path.display(),
        output_path.display()
    );

    create_zip(&input_path, &output_path, cli.large, cli.include_secrets)?;

    println!("✅ Done: {}", output_path.display());
    Ok(())
}

/// Expands leading `~` in path to the user's home directory.
fn expand_tilde(path: &Path) -> PathBuf {
    let path_str = path.to_string_lossy();
    if path_str == "~" || path_str.starts_with("~/") || path_str.starts_with("~\\") {
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            if path_str == "~" {
                return home;
            } else {
                return home.join(&path_str[2..]);
            }
        }
    }
    path.to_path_buf()
}

/// Resolves input and output paths according to Zipper CLI rules.
fn resolve_paths(input_raw: &Path, output_raw: Option<&Path>) -> Result<(PathBuf, PathBuf)> {
    let input_expanded = expand_tilde(input_raw);
    let input_canonical = input_expanded
        .canonicalize()
        .with_context(|| format!("Input path does not exist: {}", input_raw.display()))?;

    // Infer base zip filename from target directory/file
    let inferred_name = match input_canonical.file_name() {
        Some(name) => {
            let name_str = name.to_string_lossy();
            if name_str.is_empty() || name_str == "/" {
                "archive.zip".to_string()
            } else {
                format!("{}.zip", name_str)
            }
        }
        None => "archive.zip".to_string(),
    };

    let output_path = match output_raw {
        None => {
            let downloads = std::env::home_dir()
                .context("Could not find the home directory for the default output. Specify -o.")?
                .join("Downloads");
            std::fs::create_dir_all(&downloads).with_context(|| {
                format!(
                    "Failed to create destination directory: {}",
                    downloads.display()
                )
            })?;
            downloads.join(inferred_name)
        }
        Some(out) => {
            let expanded_out = expand_tilde(out);
            if expanded_out.is_dir() {
                expanded_out.join(inferred_name)
            } else if expanded_out.to_string_lossy().ends_with('/')
                || expanded_out.to_string_lossy().ends_with('\\')
            {
                std::fs::create_dir_all(&expanded_out).with_context(|| {
                    format!(
                        "Failed to create destination directory: {}",
                        expanded_out.display()
                    )
                })?;
                expanded_out.join(inferred_name)
            } else {
                if let Some(parent) = expanded_out.parent() {
                    if !parent.as_os_str().is_empty() && !parent.exists() {
                        std::fs::create_dir_all(parent).with_context(|| {
                            format!(
                                "Failed to create parent directory for output: {}",
                                parent.display()
                            )
                        })?;
                    }
                }
                expanded_out
            }
        }
    };

    Ok((input_canonical, output_path))
}

fn is_secret_file(filename: &str) -> bool {
    filename.starts_with(".env") && filename != ".env.example"
}

fn excluded(path: &Path, directory: bool, include_secrets: bool) -> bool {
    let Some(name) = path.file_name() else {
        return false;
    };
    let name = name.to_string_lossy();
    name == ".git"
        || (!include_secrets && (is_secret_file(&name) || (directory && name == ".env.example")))
}

fn archive_name(path: &Path) -> Result<String> {
    let name = path
        .to_str()
        .context("Cannot store a non-UTF-8 path losslessly")?;
    #[cfg(windows)]
    let name = &name.replace('\\', "/");
    // Some extractors interpret a literal Unix backslash as a separator.
    if name.starts_with('\\') || name.split(['/', '\\']).any(|part| part == "..") {
        bail!("Unsafe archive path: {name}");
    }
    Ok(name.to_owned())
}

fn file_options(options: SimpleFileOptions, file: &File) -> Result<SimpleFileOptions> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = file.metadata()?.permissions().mode();
        Ok(options.unix_permissions(mode & 0o777))
    }
    #[cfg(not(unix))]
    Ok(options)
}

fn create_zip(input: &Path, output: &Path, large: bool, include_secrets: bool) -> Result<()> {
    if excluded(input, input.is_dir(), include_secrets) {
        bail!("Excluded input: {}", input.display());
    }
    if output.is_symlink() {
        bail!("Refusing to replace a symbolic link: {}", output.display());
    }
    if output.try_exists()? && (!output.is_file() || same_file::is_same_file(input, output)?) {
        bail!("Destination must be a regular file distinct from the input");
    }

    // Resolve the destination before walking, including symlinks in its parent.
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()?;
    let destination = parent.join(output.file_name().context("Missing output filename")?);
    let mut temporary = tempfile::NamedTempFile::new_in(&parent)?;
    let temporary_path = temporary.path().to_owned();
    let writer = BufWriter::with_capacity(1024 * 1024, temporary.as_file_mut());
    let mut zip = ZipWriter::new(writer);
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(1))
        .large_file(large);
    let mut buffer = vec![0u8; 64 * 1024];

    if input.is_file() {
        let mut file = File::open(input)?;
        let name = archive_name(Path::new(input.file_name().context("Invalid filename")?))?;
        zip.start_file(name, file_options(options, &file)?)?;
        copy_with_buffer(&mut file, &mut zip, &mut buffer)?;
    } else if input.is_dir() {
        // Standalone exports should use their own rules without inheriting unrelated parents.
        let in_repo = input.ancestors().any(|dir| dir.join(".git").exists());
        let walker = WalkBuilder::new(input)
            .follow_links(false)
            .hidden(false)
            .ignore(false)
            .parents(in_repo)
            .require_git(in_repo)
            .git_ignore(true)
            .git_exclude(true)
            .git_global(false)
            .filter_entry(move |entry| {
                let directory = entry.file_type().is_some_and(|kind| kind.is_dir());
                !excluded(entry.path(), directory, include_secrets)
            })
            .build();

        for entry in walker {
            let entry = entry?;
            let path = entry.path();
            if path == input || path == destination || path == temporary_path {
                continue;
            }
            let Some(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                zip.add_directory(archive_name(path.strip_prefix(input)?)?, options)?;
            } else if kind.is_file() {
                let mut file = File::open(path)?;
                let name = archive_name(path.strip_prefix(input)?)?;
                zip.start_file(name, file_options(options, &file)?)?;
                copy_with_buffer(&mut file, &mut zip, &mut buffer)?;
            }
        }
    } else {
        bail!("Input must be a regular file or directory");
    }

    zip.finish()?.flush()?;
    temporary.as_file().sync_all()?;
    temporary.persist(destination)?;
    Ok(())
}

fn copy_with_buffer<R: Read, W: Write>(
    reader: &mut R,
    writer: &mut W,
    buffer: &mut [u8],
) -> Result<()> {
    loop {
        let bytes_read = reader.read(buffer)?;
        if bytes_read == 0 {
            break;
        }
        writer.write_all(&buffer[..bytes_read])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_secret_file_detection() {
        assert!(is_secret_file(".env"));
        assert!(is_secret_file(".env.local"));
        assert!(is_secret_file(".env.test"));
        assert!(!is_secret_file("environment.rs"));
    }

    #[test]
    fn output_uses_only_short_flag() {
        let cli = Cli::try_parse_from(["zipper", "-o", "custom.zip"]).unwrap();
        assert_eq!(cli.output, Some(Some(PathBuf::from("custom.zip"))));
        assert_eq!(
            Cli::try_parse_from(["zipper", ".", "-o"]).unwrap().output,
            Some(None)
        );
        assert_eq!(Cli::try_parse_from(["zipper", "."]).unwrap().output, None);
        assert!(Cli::try_parse_from(["zipper", "--output", "custom.zip"]).is_err());
    }

    #[test]
    fn test_resolve_paths_auto_naming() {
        let temp_dir = TempDir::new().unwrap();
        let sample_dir = temp_dir.path().join("myproject");
        fs::create_dir_all(&sample_dir).unwrap();

        let (input, output) = resolve_paths(&sample_dir, None).unwrap();
        assert_eq!(input, sample_dir.canonicalize().unwrap());
        assert_eq!(
            output,
            std::env::home_dir()
                .unwrap()
                .join("Downloads/myproject.zip")
        );
    }

    #[test]
    fn test_resolve_paths_custom_destination_dir() {
        let temp_dir = TempDir::new().unwrap();
        let sample_dir = temp_dir.path().join("myproject");
        let dest_dir = temp_dir.path().join("downloads");
        fs::create_dir_all(&sample_dir).unwrap();
        fs::create_dir_all(&dest_dir).unwrap();

        let (input, output) = resolve_paths(&sample_dir, Some(&dest_dir)).unwrap();
        assert_eq!(input, sample_dir.canonicalize().unwrap());
        assert_eq!(output, dest_dir.join("myproject.zip"));
    }
}
