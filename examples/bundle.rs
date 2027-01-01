// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Builds the plugin and makes the file that music programs load.
//!
//! ```bash
//! cargo run --example bundle                 # builds, writes target/bundled/Rhythm Sequencer.clap
//! cargo run --example bundle -- --install    # and copies it to your CLAP folder
//! ```
//!
//! On Windows and Linux a `.clap` is the built library under another name. On macOS it is a folder
//! with the library and a description inside.
//!
//! `--lib FILE` takes a library that is built already (CI joins two for macOS), `--out FOLDER`
//! writes somewhere else, and `--pack` adds what a download has to hold: how to install it, the presets,
//! and the licences of the plugin and of every package inside it.

use serde_json::Value;
use std::collections::BTreeSet;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The name of the plugin's file.
pub const NAME: &str = "Rhythm Sequencer";

/// Runs cargo in this repository and returns what it prints.
fn cargo(args: &[&str]) -> Result<String, Box<dyn Error>> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let out = Command::new(cargo)
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stderr(std::process::Stdio::inherit())
        .output()?;
    if !out.status.success() {
        return Err(format!("cargo {} failed", args.join(" ")).into());
    }
    Ok(String::from_utf8(out.stdout)?)
}

/// Builds the library in release mode and returns where cargo put it.
fn build() -> Result<PathBuf, Box<dyn Error>> {
    let format = "--message-format=json-render-diagnostics";
    cargo(&["build", "--release", "--lib", format])?
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|m| {
            m["reason"] == "compiler-artifact" && m["target"]["name"] == "rhythm_sequencer_clap"
        })
        .flat_map(|m| m["filenames"].as_array().cloned().unwrap_or_default())
        .filter_map(|f| f.as_str().map(PathBuf::from))
        .find(|f| f.to_string_lossy().ends_with(std::env::consts::DLL_SUFFIX))
        .ok_or_else(|| "cargo built no library".into())
}

/// Copies a file or a folder over whatever is there.
fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

/// Makes `Rhythm Sequencer.clap` in `folder` from a built library: a folder for macOS, else a file.
pub fn bundle(library: &Path, folder: &Path, for_macos: bool) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    let clap = folder.join(format!("{NAME}.clap"));
    if !for_macos {
        std::fs::copy(library, &clap)?;
        return Ok(clap);
    }
    let contents = clap.join("Contents");
    std::fs::create_dir_all(contents.join("MacOS"))?;
    std::fs::copy(library, contents.join("MacOS").join(NAME))?;
    std::fs::write(contents.join("PkgInfo"), "BNDL????")?;
    let id = rhythm_sequencer_clap::plugin::PLUGIN_ID;
    let version = env!("CARGO_PKG_VERSION");
    let entries = [
        ("CFBundleDevelopmentRegion", "en"),
        ("CFBundleExecutable", NAME),
        ("CFBundleIdentifier", id),
        ("CFBundleInfoDictionaryVersion", "6.0"),
        ("CFBundleName", NAME),
        ("CFBundlePackageType", "BNDL"),
        ("CFBundleShortVersionString", version),
        ("CFBundleSignature", "????"),
        ("CFBundleVersion", version),
    ];
    let entries: String = entries
        .iter()
        .map(|(key, value)| format!("  <key>{key}</key>\n  <string>{value}</string>\n"))
        .collect();
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n{entries}</dict>\n</plist>\n"
    );
    std::fs::write(contents.join("Info.plist"), plist)?;
    Ok(clap)
}

/// The packages inside the plugin on this system, without the ones that only work while it is built.
fn packages() -> Result<Vec<Value>, Box<dyn Error>> {
    let edges = "normal,no-proc-macro";
    let tree = cargo(&[
        "tree", "--edges", edges, "--prefix", "none", "--format", "{p}",
    ])?;
    // A line is "name v1.2.3", with a path or a mark behind it for some.
    let inside: BTreeSet<(&str, &str)> = tree
        .lines()
        .filter_map(|line| {
            let mut words = line.split(' ');
            Some((words.next()?, words.next()?.strip_prefix('v')?))
        })
        .collect();
    let all: Value = serde_json::from_str(&cargo(&["metadata", "--format-version", "1"])?)?;
    let all = all["packages"]
        .as_array()
        .ok_or("cargo metadata lists no packages")?;
    let word = |p: &Value, key: &str| p[key].as_str().unwrap_or_default().to_owned();
    let is_inside = |p: &&Value| inside.contains(&(&word(p, "name"), &word(p, "version")));
    let mut found: Vec<Value> = all.iter().filter(is_inside).cloned().collect();
    if found.len() != inside.len() {
        return Err(format!("{} packages, but {} are listed", inside.len(), found.len()).into());
    }
    found.sort_by_key(|p| word(p, "name"));
    Ok(found)
}

/// The text beside the plugin in a download, for somebody who has not seen the repository.
pub fn install_text() -> String {
    let presets = rhythm_sequencer_clap::plugin::PRESET_FOLDER;
    let [windows, macos, linux] = HOMES.map(|(_, start, inside)| format!("{start}/{inside}"));
    let (windows, version) = (windows.replace('/', "\\"), env!("CARGO_PKG_VERSION"));
    let repository = env!("CARGO_PKG_REPOSITORY");
    format!(
        "\
{NAME} {version}
Plays measured rhythms of early life as notes, in a music program that loads CLAP plugins.
{repository}

1. INSTALL

Copy \"{NAME}.clap\" into the folder for your system. Make the folder if it is not there.

  Windows   {windows}
  macOS     {macos}
  Linux     {linux}

Then let your music program scan for plugins, and put \"{NAME}\" on a track.
The Windows and Linux files are for 64-bit Intel and AMD processors, the macOS file is for both
kinds of Mac.

2. IF YOUR SYSTEM WARNS YOU

The plugin is not signed, because the certificates cost money every year.

  macOS     refuses it at first. Open System Settings, Privacy & Security, scroll down and click
            \"Open Anyway\", then scan again.
  Windows   may warn about the zip file. With Smart App Control on, Windows 11 can block the plugin.
            Please do not switch it off for this plugin.
  Linux     says nothing. The file needs glibc 2.35 or later.

3. FIRST SOUND

Set \"Built-in sound\" to \"Pluck\" and press play. For your own instruments set it to \"Off\" and put
an instrument behind the plugin.

4. PRESETS

They are built in, and your program may show them in its browser. \"Example presets\" has them as
files. For your own, make a folder \"{presets}\" beside \"{NAME}.clap\" and put
files like these into it. All parameters:
{repository}/blob/main/docs/parameters.md

LICENSE and NOTICE are the plugin's licence. PACKAGES.txt and \"licences\" are for the packages in it.
"
    )
}

/// Puts what a download holds beside the plugin into `folder`: how to install it, the presets and the
/// licences of the plugin and of every package inside it.
fn pack(folder: &Path) -> Result<(), Box<dyn Error>> {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    // Notepad has opened files with this kind of line ends only since 2018, so Windows gets its own.
    let line = if cfg!(windows) { "\r\n" } else { "\n" };
    std::fs::write(
        folder.join("INSTALL.txt"),
        install_text().replace('\n', line),
    )?;
    for file in ["LICENSE", "NOTICE"] {
        std::fs::copy(here.join(file), folder.join(file))?;
    }
    copy(&here.join("presets"), &folder.join("Example presets"))?;
    let mut listed = "Packages inside the plugin:\n\n".to_owned();
    for package in packages()? {
        let word = |key: &str| package[key].as_str().unwrap_or_default().to_owned();
        let name = format!("{}-{}", word("name"), word("version"));
        listed += &format!("{name}, {}, {}\n", word("license"), word("repository"));
        let source = PathBuf::from(word("manifest_path"));
        let mut texts = 0;
        for file in std::fs::read_dir(source.parent().ok_or("a package without a folder")?)? {
            let file = file?;
            let title = file.file_name().to_string_lossy().to_uppercase();
            if ["LICENSE", "LICENCE", "COPYING", "UNLICENSE", "NOTICE"]
                .iter()
                .any(|t| title.starts_with(t))
            {
                let to = folder.join("licences").join(&name);
                std::fs::create_dir_all(&to)?;
                copy(&file.path(), &to.join(file.file_name()))?;
                texts += 1;
            }
        }
        if texts == 0 {
            return Err(format!("{name} has no licence text").into());
        }
    }
    Ok(std::fs::write(folder.join("PACKAGES.txt"), listed)?)
}

/// The folder of the user's own CLAP plugins on Windows, macOS and Linux, as the CLAP headers name it:
/// the variable it starts from, how people write that, and the rest of the path.
const HOMES: [(&str, &str, &str); 3] = [
    ("LOCALAPPDATA", "%LOCALAPPDATA%", "Programs/Common/CLAP"),
    ("HOME", "~", "Library/Audio/Plug-Ins/CLAP"),
    ("HOME", "~", ".clap"),
];

/// That folder on this system.
fn home() -> Result<PathBuf, Box<dyn Error>> {
    let system = if cfg!(target_os = "windows") {
        0
    } else if cfg!(target_os = "macos") {
        1
    } else {
        2
    };
    let (variable, _, inside) = HOMES[system];
    let start = std::env::var_os(variable).ok_or(format!("{variable} is not set"))?;
    Ok(PathBuf::from(start).join(inside))
}

/// The path with one kind of slash.
fn shown(path: &Path) -> String {
    let path = path.display().to_string();
    path.replace(std::path::MAIN_SEPARATOR, "/")
}

fn run() -> Result<(), Box<dyn Error>> {
    let (mut install, mut packed) = (false, false);
    let (mut library, mut out) = (None, PathBuf::from("target/bundled"));
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--install" => install = true,
            "--pack" => packed = true,
            "--lib" => library = Some(PathBuf::from(args.next().ok_or("--lib needs a file")?)),
            "--out" => out = args.next().ok_or("--out needs a folder")?.into(),
            _ => {
                return Err(format!(
                    "unknown option {arg}; there are --install, --pack, --lib FILE and --out FOLDER"
                )
                .into());
            }
        }
    }
    let library = library.map_or_else(build, Ok)?;
    let clap = bundle(&library, &out, cfg!(target_os = "macos"))?;
    println!("{}", shown(&clap));
    if packed {
        pack(&out)?;
    }
    if install {
        let folder = home()?;
        std::fs::create_dir_all(&folder)?;
        let to = folder.join(clap.file_name().unwrap_or_default());
        copy(&clap, &to).map_err(|e| {
            format!(
                "{}: {e}. If a music program has the plugin open, close it first.",
                shown(&to)
            )
        })?;
        println!("installed: {}", shown(&to));
    }
    Ok(())
}

#[allow(dead_code)] // the test that includes this file calls only `bundle`
fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}
