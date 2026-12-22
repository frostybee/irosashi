//! Renders a markdown document through the comrak adapter.
//! `cargo run -p kazari-rs --features comrak --example demo_comrak > demo_comrak.html`

use comrak::Options;
use kazari_rs::Kazari;
use kazari_rs::comrak::render_markdown;

const MARKDOWN: &str = r#"# Kazari comrak demo

Every fenced block below is rendered by Kazari; the prose and the table are rendered by comrak.

| Parser | Feature |
|--------|---------|
| pulldown-cmark | `markdown` |
| comrak | `comrak` |

```rust title="hello.rs" showLineNumbers {2}
fn main() {
    println!("Hello, world!");
}
```

A terminal frame is detected from the language:

```bash
cargo build --workspace
```

## Code group

:::code-group sync="lang"

```go title="Go"
fmt.Println("hi")
```

```python
# hello.py
print("hi")
```

```js
console.log("hi")
```

:::

## Mermaid pass-through

```mermaid
graph TD;
  A-->B;
```

    indented code stays a plain <pre>
"#;

fn main() -> Result<(), kazari_rs::Error> {
    let hl =
        irosashi::Highlighter::new().map_err(|e| kazari_rs::Error::Highlight(e.to_string()))?;
    let kz = Kazari::builder(hl)
        .themes("github-light", Some("github-dark"))
        .code_groups(true)
        .build()?;

    let mut options = Options::default();
    options.extension.table = true;
    let body = render_markdown(&kz, MARKDOWN, &options)?;

    print!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Kazari comrak demo</title>
<style>
{css}
</style>
<style>
body {{ font-family: system-ui, sans-serif; max-width: 48rem; margin: 2rem auto; padding: 0 1rem; }}
</style>
</head>
<body>
{body}
<script>
{js}
</script>
</body>
</html>"#,
        css = kz.css(),
        js = kz.js(),
        body = body,
    );

    Ok(())
}
