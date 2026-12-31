---
title: "Theme gallery"
description: "The same Rust snippet in each of the 65 bundled themes, grouped by family."
sidebar:
  order: 2
# The gallery is for comparing colours, so its blocks show no toolbar buttons.
# The minimum height keeps the title bar from shrinking without them.
head:
  - tag: style
    content: ".sarde-markdown-content .kazari-block .kz-toolbar-right { display: none; } .sarde-markdown-content .kazari-block .kz-toolbar-left { min-height: 1.75rem; }"
---

Irosashi bundles 65 VS Code themes. Each block below shows the same Rust snippet in one theme, with the theme name as its title. Use that name wherever a theme name is accepted: `.themes()`, `themes.light` and `themes.dark` in `kazari.config.yaml`, or the [`theme=` token of a block](/docs/styling/themes-and-dark-mode#per-block-theme-override).

The blocks on this page are rendered by the documentation site's own highlighter, which uses the same theme files as Irosashi. Low-contrast colours are adjusted to a ratio of 5.5, the default of Kazari's [`minContrast`](/docs/reference/configuration#key-reference). A corrected shade can differ slightly from the one Kazari picks. The `irosashi` crate on its own leaves theme colours unchanged unless you set `HighlighterBuilder::min_contrast`.

## GitHub

:::columns
:::column
**github-dark**

```rust wrap title="github-dark" theme="github-dark,github-dark"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**github-light**

```rust wrap title="github-light" theme="github-light,github-light"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

:::columns
:::column
**github-dark-default**

```rust wrap title="github-dark-default" theme="github-dark-default,github-dark-default"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**github-light-default**

```rust wrap title="github-light-default" theme="github-light-default,github-light-default"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

:::columns
:::column
**github-dark-dimmed**

```rust wrap title="github-dark-dimmed" theme="github-dark-dimmed,github-dark-dimmed"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**github-dark-high-contrast**

```rust wrap title="github-dark-high-contrast" theme="github-dark-high-contrast,github-dark-high-contrast"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

:::columns(cols="1")
:::column
**github-light-high-contrast**

```rust wrap title="github-light-high-contrast" theme="github-light-high-contrast,github-light-high-contrast"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

## Catppuccin

:::columns
:::column
**catppuccin-mocha**

```rust wrap title="catppuccin-mocha" theme="catppuccin-mocha,catppuccin-mocha"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**catppuccin-latte**

```rust wrap title="catppuccin-latte" theme="catppuccin-latte,catppuccin-latte"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

:::columns
:::column
**catppuccin-macchiato**

```rust wrap title="catppuccin-macchiato" theme="catppuccin-macchiato,catppuccin-macchiato"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**catppuccin-frappe**

```rust wrap title="catppuccin-frappe" theme="catppuccin-frappe,catppuccin-frappe"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

## Gruvbox

:::columns
:::column
**gruvbox-dark-hard**

```rust wrap title="gruvbox-dark-hard" theme="gruvbox-dark-hard,gruvbox-dark-hard"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**gruvbox-light-hard**

```rust wrap title="gruvbox-light-hard" theme="gruvbox-light-hard,gruvbox-light-hard"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

:::columns
:::column
**gruvbox-dark-medium**

```rust wrap title="gruvbox-dark-medium" theme="gruvbox-dark-medium,gruvbox-dark-medium"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**gruvbox-light-medium**

```rust wrap title="gruvbox-light-medium" theme="gruvbox-light-medium,gruvbox-light-medium"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

:::columns
:::column
**gruvbox-dark-soft**

```rust wrap title="gruvbox-dark-soft" theme="gruvbox-dark-soft,gruvbox-dark-soft"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**gruvbox-light-soft**

```rust wrap title="gruvbox-light-soft" theme="gruvbox-light-soft,gruvbox-light-soft"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

## Rose Pine

:::columns
:::column
**rose-pine**

```rust wrap title="rose-pine" theme="rose-pine,rose-pine"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**rose-pine-dawn**

```rust wrap title="rose-pine-dawn" theme="rose-pine-dawn,rose-pine-dawn"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

:::columns(cols="1")
:::column
**rose-pine-moon**

```rust wrap title="rose-pine-moon" theme="rose-pine-moon,rose-pine-moon"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

## Ayu

:::columns
:::column
**ayu-dark**

```rust wrap title="ayu-dark" theme="ayu-dark,ayu-dark"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**ayu-light**

```rust wrap title="ayu-light" theme="ayu-light,ayu-light"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

:::columns(cols="1")
:::column
**ayu-mirage**

```rust wrap title="ayu-mirage" theme="ayu-mirage,ayu-mirage"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

## Vitesse

:::columns
:::column
**vitesse-dark**

```rust wrap title="vitesse-dark" theme="vitesse-dark,vitesse-dark"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**vitesse-light**

```rust wrap title="vitesse-light" theme="vitesse-light,vitesse-light"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

:::columns(cols="1")
:::column
**vitesse-black**

```rust wrap title="vitesse-black" theme="vitesse-black,vitesse-black"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

## Material

:::columns
:::column
**material-theme**

```rust wrap title="material-theme" theme="material-theme,material-theme"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**material-theme-lighter**

```rust wrap title="material-theme-lighter" theme="material-theme-lighter,material-theme-lighter"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

:::columns
:::column
**material-theme-darker**

```rust wrap title="material-theme-darker" theme="material-theme-darker,material-theme-darker"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**material-theme-ocean**

```rust wrap title="material-theme-ocean" theme="material-theme-ocean,material-theme-ocean"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

:::columns(cols="1")
:::column
**material-theme-palenight**

```rust wrap title="material-theme-palenight" theme="material-theme-palenight,material-theme-palenight"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

## Solarized

:::columns
:::column
**solarized-dark**

```rust wrap title="solarized-dark" theme="solarized-dark,solarized-dark"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**solarized-light**

```rust wrap title="solarized-light" theme="solarized-light,solarized-light"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

## Everforest

:::columns
:::column
**everforest-dark**

```rust wrap title="everforest-dark" theme="everforest-dark,everforest-dark"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**everforest-light**

```rust wrap title="everforest-light" theme="everforest-light,everforest-light"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

## Kanagawa

:::columns
:::column
**kanagawa-wave**

```rust wrap title="kanagawa-wave" theme="kanagawa-wave,kanagawa-wave"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**kanagawa-lotus**

```rust wrap title="kanagawa-lotus" theme="kanagawa-lotus,kanagawa-lotus"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

:::columns(cols="1")
:::column
**kanagawa-dragon**

```rust wrap title="kanagawa-dragon" theme="kanagawa-dragon,kanagawa-dragon"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

## Night Owl

:::columns
:::column
**night-owl**

```rust wrap title="night-owl" theme="night-owl,night-owl"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**night-owl-light**

```rust wrap title="night-owl-light" theme="night-owl-light,night-owl-light"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

## Min

:::columns
:::column
**min-dark**

```rust wrap title="min-dark" theme="min-dark,min-dark"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**min-light**

```rust wrap title="min-light" theme="min-light,min-light"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

## One

:::columns
:::column
**one-dark-pro**

```rust wrap title="one-dark-pro" theme="one-dark-pro,one-dark-pro"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**one-light**

```rust wrap title="one-light" theme="one-light,one-light"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

## Slack

:::columns
:::column
**slack-dark**

```rust wrap title="slack-dark" theme="slack-dark,slack-dark"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**slack-ochin**

```rust wrap title="slack-ochin" theme="slack-ochin,slack-ochin"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

## Horizon

:::columns
:::column
**horizon**

```rust wrap title="horizon" theme="horizon,horizon"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**horizon-bright**

```rust wrap title="horizon-bright" theme="horizon-bright,horizon-bright"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

## Dracula

:::columns
:::column
**dracula**

```rust wrap title="dracula" theme="dracula,dracula"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**dracula-soft**

```rust wrap title="dracula-soft" theme="dracula-soft,dracula-soft"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

## VS Code

:::columns
:::column
**dark-plus**

```rust wrap title="dark-plus" theme="dark-plus,dark-plus"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**light-plus**

```rust wrap title="light-plus" theme="light-plus,light-plus"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

## Standalone

:::columns
:::column
**nord**

```rust wrap title="nord" theme="nord,nord"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**monokai**

```rust wrap title="monokai" theme="monokai,monokai"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

:::columns
:::column
**tokyo-night**

```rust wrap title="tokyo-night" theme="tokyo-night,tokyo-night"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**andromeeda**

```rust wrap title="andromeeda" theme="andromeeda,andromeeda"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

:::columns
:::column
**aurora-x**

```rust wrap title="aurora-x" theme="aurora-x,aurora-x"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**houston**

```rust wrap title="houston" theme="houston,houston"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

:::columns
:::column
**laserwave**

```rust wrap title="laserwave" theme="laserwave,laserwave"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**plastic**

```rust wrap title="plastic" theme="plastic,plastic"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

:::columns
:::column
**poimandres**

```rust wrap title="poimandres" theme="poimandres,poimandres"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**red**

```rust wrap title="red" theme="red,red"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

:::columns
:::column
**snazzy-light**

```rust wrap title="snazzy-light" theme="snazzy-light,snazzy-light"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::column
**synthwave-84**

```rust wrap title="synthwave-84" theme="synthwave-84,synthwave-84"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::

:::columns(cols="1")
:::column
**vesper**

```rust wrap title="vesper" theme="vesper,vesper"
/// Greets someone by name.
fn greet(name: &str, times: u32) -> String {
    if times == 0 {
        return String::from("Hello, stranger!");
    }
    format!("Hello, {name}! ({times})")
}

fn main() {
    println!("{}", greet("Ferris", 3));
}
```
:::
:::
