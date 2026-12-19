//! Renders a snippet as Typst markup with the github-dark theme.
//! `cargo run -p irosashi --example typst > example-output.typ`, then
//! `typst compile example-output.typ`.

use irosashi::{CodeToTypstOptions, Highlighter};

const CODE: &str = r#"use irosashi::{CodeToHtmlOptions, Highlighter};

fn main() -> Result<(), irosashi::Error> {
    let hl = Highlighter::new()?;
    let opts = CodeToHtmlOptions::new("rust", "github-dark");
    let html = hl.code_to_html("fn main() {}", &opts)?;
    println!("{html}");
    Ok(())
}
"#;

fn main() -> Result<(), irosashi::Error> {
    let hl = Highlighter::new()?;
    let mut options = CodeToTypstOptions::new("rust", "github-dark");
    options.typst.size = Some("9pt".to_owned());
    let typst = hl.code_to_typst(CODE, &options)?;
    println!("{typst}");
    Ok(())
}
