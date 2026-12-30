use std::collections::{BTreeMap, HashMap};
use std::sync::RwLock;

use crate::collapsible;
use crate::color;
use crate::config::{
    CollapseSpec, CollapsibleConfig, Config, LangIconMode, ResolvedBlock, StyleValue,
};
use crate::diff;
use crate::error::Error;
use crate::frame;
use crate::highlighter::Highlighter;
use crate::lines;
use crate::link;
use crate::locale::{self, UIStrings};
use crate::meta;
use crate::notation;
use crate::render;
use crate::render_typst::{self, TypstBlock};
use crate::theme_css;
use crate::tokenize::{self, Tokens, expand_tabs};
use crate::types::{
    AdjustTargets, AssetFile, Assets, BlockInfo, Frame, InlineMarker, LineMarker, LineRange,
    ThemeAdjustments, ThemeInfo, Themes, TitleBarMode, ToolbarButtonsMode, TypstUnknownLanguages,
};

/// Gets the final say on the colours extracted from a theme, after any
/// [`ThemeAdjustments`]; called with the theme name.
pub type ThemeCustomizer = Box<dyn Fn(&str, ThemeInfo) -> ThemeInfo + Send + Sync>;

/// Rewrites the rendered HTML of a block; callbacks run in registration order.
pub type PostRender = Box<dyn Fn(String, &BlockInfo) -> String + Send + Sync>;

#[derive(Clone)]
struct OverrideEntry {
    /// The override with the page's themes in place of the unknown ones.
    themes: Themes,
    style: String,
    light: Option<ThemeInfo>,
    dark: Option<ThemeInfo>,
}

#[derive(Default)]
pub struct Options {
    pub lang: String,
    pub title: String,
    pub theme: String,
    pub frame: Option<Frame>,
    /// `None` uses the engine setting.
    pub title_bar: Option<TitleBarMode>,
    /// Leaves out the language badge and every toolbar button except copy.
    pub copy_only: bool,
    pub line_numbers: Option<bool>,
    pub start_line_number: Option<usize>,
    pub wrap: Option<bool>,
    pub preserve_indent: Option<bool>,
    pub hanging_indent: Option<usize>,
    pub line_markers: Vec<LineMarker>,
    pub inline_markers: Vec<InlineMarker>,
    pub focus_lines: Vec<LineRange>,
    pub with_output: Option<bool>,
    pub output_collapsed: Option<bool>,
    pub output_label: String,
    pub collapse: Option<CollapseSpec>,
}

pub struct Kazari {
    highlighter: Box<dyn Highlighter>,
    config: Config,
    strings: UIStrings,
    light_info: ThemeInfo,
    dark_info: Option<ThemeInfo>,
    theme_adjustments: Option<ThemeAdjustments>,
    theme_customizer: Option<ThemeCustomizer>,
    post_render: Vec<PostRender>,
    overrides: RwLock<HashMap<String, OverrideEntry>>,
}

impl Kazari {
    /// Starts an engine on a highlighting backend, such as `irosashi::Highlighter`
    /// or [`backends::syntect::SyntectHighlighter`](crate::backends).
    pub fn builder(highlighter: impl Highlighter + 'static) -> KazariBuilder {
        KazariBuilder {
            highlighter: Box::new(highlighter),
            config: Config::default(),
            theme_adjustments: None,
            theme_customizer: None,
            post_render: Vec::new(),
        }
    }

    pub fn render_with_meta(&self, code: &str, meta_str: &str) -> Result<String, Error> {
        let mut resolved = self.resolve_meta(meta_str);
        if self.is_mermaid(&resolved) {
            return Ok(render_mermaid_block(code));
        }
        let tokens = self.prepare_and_tokenize(code, &mut resolved, false)?;
        let html = render::render_block(&tokens, &resolved, &self.config, &self.strings);
        Ok(self.run_post_render(html, &resolved, tokens.line_count(), meta_str))
    }

    pub fn render(&self, code: &str, options: &Options) -> Result<String, Error> {
        let mut resolved = self.resolve_options(options);
        if self.is_mermaid(&resolved) {
            return Ok(render_mermaid_block(code));
        }
        let tokens = self.prepare_and_tokenize(code, &mut resolved, false)?;
        let html = render::render_block(&tokens, &resolved, &self.config, &self.strings);
        Ok(self.run_post_render(html, &resolved, tokens.line_count(), ""))
    }

    fn run_post_render(
        &self,
        mut html: String,
        resolved: &ResolvedBlock,
        line_count: usize,
        meta: &str,
    ) -> String {
        if self.post_render.is_empty() {
            return html;
        }
        let info = BlockInfo {
            lang: resolved.lang.clone(),
            title: resolved.title.clone(),
            frame: resolved.frame,
            raw_code: resolved.raw_code.clone(),
            line_count,
            theme: resolved.theme.clone(),
            meta: meta.to_owned(),
        };
        for callback in &self.post_render {
            html = callback(html, &info);
        }
        html
    }

    /// Renders the block as a `#code-block(...)` call for the functions defined by
    /// [`typst_preamble`](crate::typst_preamble). Only the light theme is used.
    pub fn render_with_meta_typst(&self, code: &str, meta_str: &str) -> Result<String, Error> {
        Ok(self.render_with_meta_typst_block(code, meta_str)?.typst)
    }

    /// Same as [`Kazari::render_with_meta_typst`] with programmatic options.
    pub fn render_typst(&self, code: &str, options: &Options) -> Result<String, Error> {
        Ok(self.render_typst_block(code, options)?.typst)
    }

    /// Same as [`Kazari::render_with_meta_typst`], plus the highlighted code and a
    /// table of where each token's text sits in the output, for mapping positions
    /// in a compiled document back to the code.
    pub fn render_with_meta_typst_block(
        &self,
        code: &str,
        meta_str: &str,
    ) -> Result<TypstBlock, Error> {
        let mut resolved = self.resolve_meta(meta_str);
        let tokens = self.prepare_and_tokenize(code, &mut resolved, true)?;
        Ok(render_typst::render_block(
            &tokens,
            &resolved,
            &self.config.typst,
            self.typst_raw_lang(&resolved),
        ))
    }

    /// Same as [`Kazari::render_with_meta_typst_block`] with programmatic options.
    pub fn render_typst_block(&self, code: &str, options: &Options) -> Result<TypstBlock, Error> {
        let mut resolved = self.resolve_options(options);
        let tokens = self.prepare_and_tokenize(code, &mut resolved, true)?;
        Ok(render_typst::render_block(
            &tokens,
            &resolved,
            &self.config.typst,
            self.typst_raw_lang(&resolved),
        ))
    }

    /// The language to hand to Typst's highlighter, when the block's language is one
    /// the backend does not know and the config asks for that.
    fn typst_raw_lang<'a>(&self, resolved: &'a ResolvedBlock) -> Option<&'a str> {
        (self.config.typst.unknown_languages() == TypstUnknownLanguages::Raw
            && !resolved.lang.is_empty()
            && !self.highlighter.has_language(&resolved.lang))
        .then_some(resolved.lang.as_str())
    }

    fn is_mermaid(&self, resolved: &ResolvedBlock) -> bool {
        self.config.mermaid_pass_through && resolved.lang == "mermaid"
    }

    /// The page themes, or the block's `theme=` override: `a,b` sets both slots,
    /// `a,` keeps only the light one, and a single name applies to both slots on a
    /// dual-theme engine so single-theme pages stay single.
    fn resolve_themes(&self, override_str: &str) -> Themes {
        let mut themes = Themes {
            light: self.config.light_theme.clone(),
            dark: self.config.dark_theme.clone(),
        };
        if override_str.is_empty() {
            return themes;
        }
        if let Some((light, dark)) = override_str.split_once(',') {
            themes.light = light.trim().to_owned();
            let dark = dark.trim();
            themes.dark = (!dark.is_empty()).then(|| dark.to_owned());
        } else {
            themes.light = override_str.to_owned();
            if themes.dark.is_some() {
                themes.dark = Some(override_str.to_owned());
            }
        }
        themes
    }

    fn page_themes(&self) -> Themes {
        Themes {
            light: self.config.light_theme.clone(),
            dark: self.config.dark_theme.clone(),
        }
    }

    /// Sets the block's override colours and returns the themes to highlight it with.
    fn apply_theme_override(&self, resolved: &mut ResolvedBlock) -> Themes {
        let themes = self.resolve_themes(&resolved.theme);
        if themes == self.page_themes() {
            return themes;
        }
        let cached = self
            .overrides
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&resolved.theme)
            .cloned();
        let entry = match cached {
            Some(entry) => entry,
            None => {
                let entry = self.build_override_entry(themes);
                self.overrides
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(resolved.theme.clone(), entry.clone());
                entry
            }
        };
        resolved.theme_override_style = entry.style;
        if self.config.min_contrast > 0.0 {
            if entry.light.is_some() {
                resolved.contrast_light = entry.light;
            }
            if entry.dark.is_some() {
                resolved.contrast_dark = entry.dark;
            }
        }
        entry.themes
    }

    fn build_override_entry(&self, mut themes: Themes) -> OverrideEntry {
        let Ok(light) = self.extract_theme_info(&themes.light) else {
            self.config.warn(&format!(
                "kazari: unknown theme {:?} in per-block override, keeping page colors",
                themes.light
            ));
            return OverrideEntry {
                themes: self.page_themes(),
                style: String::new(),
                light: None,
                dark: None,
            };
        };
        let dark = match (&self.config.dark_theme, &themes.dark) {
            (Some(page_dark), Some(name)) => match self.extract_theme_info(name) {
                Ok(info) => Some(info),
                Err(_) => {
                    self.config.warn(&format!(
                        "kazari: unknown theme {name:?} in per-block override, keeping page colors for dark mode"
                    ));
                    themes.dark = Some(page_dark.clone());
                    None
                }
            },
            (None, Some(name)) if self.highlighter.theme_info(name).is_err() => {
                self.config.warn(&format!(
                    "kazari: unknown theme {name:?} in per-block override, ignoring it"
                ));
                themes.dark = None;
                None
            }
            _ => None,
        };
        let style = theme_css::block_override_style(&self.config, &light, dark.as_ref());
        let usable = !style.is_empty();
        OverrideEntry {
            themes,
            style,
            light: usable.then_some(light),
            dark: dark.filter(|_| usable),
        }
    }

    fn extract_theme_info(&self, name: &str) -> Result<ThemeInfo, Error> {
        extract_theme_info(
            self.highlighter.as_ref(),
            name,
            self.theme_adjustments.as_ref(),
            self.theme_customizer.as_ref(),
        )
    }

    fn resolve_meta(&self, meta_str: &str) -> ResolvedBlock {
        let parsed = meta::parse(meta_str);

        let lang = if !parsed.block_options.lang.is_empty() {
            self.config.resolve_language(&parsed.block_options.lang)
        } else {
            String::new()
        };

        let mut resolved = self.config.resolve(&lang, Some(&parsed.block_options));
        resolved.line_markers = parsed.line_markers;
        resolved.inline_markers = parsed.inline_markers;
        resolved.focus_lines = parsed.focus_lines;
        resolved.diff_lang = parsed.diff_lang;
        resolved.collapse_spec = parsed.collapse;
        resolved
    }

    fn resolve_options(&self, options: &Options) -> ResolvedBlock {
        let lang = if !options.lang.is_empty() {
            self.config.resolve_language(&options.lang)
        } else {
            String::new()
        };

        let block_opts = meta::BlockOptions {
            lang: lang.clone(),
            title: options.title.clone(),
            theme: options.theme.clone(),
            frame: options.frame,
            title_bar: options.title_bar,
            copy_only: options.copy_only.then_some(true),
            line_numbers: options.line_numbers,
            start_line_number: options.start_line_number,
            wrap: options.wrap,
            preserve_indent: options.preserve_indent,
            hanging_indent: options.hanging_indent,
            with_output: options.with_output,
            output_collapsed: options.output_collapsed,
            output_label: options.output_label.clone(),
        };

        let mut resolved = self.config.resolve(&lang, Some(&block_opts));
        resolved.line_markers = options.line_markers.clone();
        resolved.inline_markers = options.inline_markers.clone();
        resolved.focus_lines = options.focus_lines.clone();
        resolved.collapse_spec = options.collapse.clone();
        resolved
    }

    pub fn css(&self) -> String {
        crate::css::generate(&self.config, &self.light_info, self.dark_info.as_ref())
    }

    /// Theme variables and token switching rules only, for a secondary engine on a
    /// page where another engine's [`Kazari::css`] provides the structural rules.
    pub fn theme_css(&self) -> String {
        crate::css::generate_theme_only(&self.config, &self.light_info, self.dark_info.as_ref())
    }

    pub fn js(&self) -> String {
        crate::js::generate(&self.config)
    }

    /// The stylesheet and script with content hashes and `kazari-<hash>.<ext>` names.
    pub fn assets(&self) -> Assets {
        Assets {
            css: AssetFile::new(self.css(), "css"),
            js: AssetFile::new(self.js(), "js"),
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// The UI strings resolved from the configured locale and overrides.
    pub fn ui_strings(&self) -> &UIStrings {
        &self.strings
    }

    pub fn light_theme_info(&self) -> &ThemeInfo {
        &self.light_info
    }

    pub fn dark_theme_info(&self) -> Option<&ThemeInfo> {
        self.dark_info.as_ref()
    }

    /// Runs every source-level step (tab expansion, filename extraction, terminal
    /// comment stripping, diff, notation, frame detection) and tokenizes. With
    /// `single_theme` only the light theme is resolved.
    fn prepare_and_tokenize(
        &self,
        code: &str,
        resolved: &mut ResolvedBlock,
        single_theme: bool,
    ) -> Result<Tokens, Error> {
        let mut code = expand_tabs(&code.replace("\r\n", "\n"), self.config.tab_width);
        resolved.start_line_number = resolved
            .start_line_number
            .min(usize::MAX.saturating_sub(code.len() + 1));

        let code_lang = if resolved.lang == "diff" && !resolved.diff_lang.is_empty() {
            &resolved.diff_lang
        } else {
            &resolved.lang
        };
        let mut titled_by_comment = false;
        if self.config.file_name_extraction
            && resolved.title.is_empty()
            && let Some(file) = frame::extract_file_name(&code, code_lang)
        {
            resolved.title = file.title;
            code = file.code;
            titled_by_comment = true;
            // Line numbers in the options count the lines as written. A block that sets
            // its first line number uses the displayed numbers instead.
            if resolved.start_line_number == 1 {
                lines::skip_removed(resolved, &file.removed);
            }
        }

        if resolved.with_output && self.config.output_panel {
            code = self.split_output_section(&code, resolved);
        }

        // The copy text of a diff is the code after the change: no prefixes, no
        // removed lines.
        let (code, lang, copy_text) = if resolved.lang == "diff" && !resolved.diff_lang.is_empty() {
            let (stripped, markers) = diff::process_diff_block(&code);
            let copy_text = diff::new_code(&code, &stripped);
            resolved.line_markers.extend(lines::displayed_markers(
                markers,
                resolved.start_line_number,
            ));
            resolved.lang = self.config.resolve_language(&resolved.diff_lang);
            (stripped, resolved.lang.clone(), copy_text)
        } else {
            let copy_text = code.clone();
            (code, resolved.lang.clone(), copy_text)
        };

        if resolved.frame == Frame::Auto {
            if titled_by_comment {
                resolved.frame = Frame::Code;
            } else if self.config.frame_detection {
                resolved.frame = frame::detect_frame_type(&code, &lang, resolved.frame);
            }
        }

        resolved.raw_code = copy_text;
        if self.config.terminal_comment_stripping && resolved.frame == Frame::Terminal {
            // A block of nothing but comments is meant to be copied as it is.
            let commands = frame::strip_terminal_comments(&resolved.raw_code);
            if !commands.trim().is_empty() {
                resolved.raw_code = commands;
            }
        }

        let code = if self.config.notation_comments {
            let n = notation::process_notation(&code);
            for warning in &n.warnings {
                self.config.warn(warning);
            }
            let first = resolved.start_line_number;
            resolved
                .line_markers
                .extend(lines::displayed_markers(n.line_markers, first));
            resolved
                .focus_lines
                .extend(lines::displayed(&n.focus_lines, first));
            resolved.inline_markers.extend(n.inline_markers);
            let copy = notation::process_notation(&resolved.raw_code);
            resolved.raw_code = diff::drop_deleted_lines(&copy.code, &copy.line_markers);
            n.code
        } else {
            code
        };

        let code = if self.config.inline_links {
            let (cleaned, links) = link::extract_links(&code);
            resolved.links = links;
            resolved.raw_code = link::strip_links(&resolved.raw_code);
            cleaned
        } else {
            code
        };

        if self.config.min_contrast > 0.0 {
            resolved.contrast_light = Some(self.light_info.clone());
            resolved.contrast_dark = self.dark_info.clone();
        }
        let mut themes = self.apply_theme_override(resolved);
        if single_theme {
            themes.dark = None;
        }

        let tokens = tokenize::tokenize(self.highlighter.as_ref(), &code, &lang, &themes)?;
        if lang == "ansi" {
            resolved.raw_code = (0..tokens.line_count())
                .map(|i| tokens.line_text(i))
                .collect::<Vec<_>>()
                .join("\n");
            let shown = (0..tokens.line_count()).map(|i| tokens.line_text(i));
            for ((links, line), shown) in resolved.links.iter_mut().zip(code.split('\n')).zip(shown)
            {
                link::shift_for_stripped(links, line, shown);
            }
        }

        lines::keep_existing(resolved, tokens.line_count());
        self.resolve_collapse(&code, tokens.line_count(), resolved);

        Ok(tokens)
    }

    /// Markers, focus lines and collapse ranges use the displayed line numbers, and so
    /// does the renderer. `collapsible` counts lines from 1.
    fn resolve_collapse(&self, code: &str, line_count: usize, resolved: &mut ResolvedBlock) {
        let first = resolved.start_line_number;
        let spec = resolved.collapse_spec.as_ref().map(|spec| CollapseSpec {
            ranges: lines::counted_from_one(&spec.ranges, first),
            ..spec.clone()
        });
        let markers: Vec<LineMarker> = resolved
            .line_markers
            .iter()
            .map(|m| LineMarker {
                lines: lines::counted_from_one(&m.lines, first),
                ..m.clone()
            })
            .collect();
        let mut collapse = collapsible::resolve_collapse(
            line_count,
            spec.as_ref(),
            self.config.collapsible.as_ref(),
            code,
            &markers,
            &lines::counted_from_one(&resolved.focus_lines, first),
        );
        for segment in &mut collapse.preview_segments {
            segment.start = lines::displayed_line(segment.start, first);
            segment.end = lines::displayed_line(segment.end, first);
        }
        for range in &mut collapse.ranges {
            range.start = lines::displayed_line(range.start, first);
            range.end = lines::displayed_line(range.end, first);
        }
        resolved.collapse_threshold = collapse.threshold;
        resolved.collapse_segments = collapse.preview_segments;
        resolved.collapse_beyond_cap = collapse.beyond_cap_count;
        resolved.collapse_hidden = collapse.hidden_count;
        resolved.collapse_ranges = collapse.ranges;
    }

    /// Splits `code` at the first line equal to the output separator; the rest
    /// becomes the output panel text.
    fn split_output_section(&self, code: &str, resolved: &mut ResolvedBlock) -> String {
        let sep = if self.config.output_separator.is_empty() {
            "---output---"
        } else {
            self.config.output_separator.as_str()
        };
        let lines: Vec<&str> = code.split('\n').collect();
        for (i, line) in lines.iter().enumerate() {
            if line.trim() == sep {
                resolved.output_text = lines[i + 1..].join("\n");
                return lines[..i].join("\n");
            }
        }
        code.to_owned()
    }
}

fn render_mermaid_block(code: &str) -> String {
    format!(
        "<pre class=\"mermaid\">{}</pre>\n",
        crate::escape::escape_text(code)
    )
}

/// The colours of a theme after the adjustments and then the customizer.
fn extract_theme_info(
    hl: &dyn Highlighter,
    name: &str,
    adjustments: Option<&ThemeAdjustments>,
    customizer: Option<&ThemeCustomizer>,
) -> Result<ThemeInfo, Error> {
    let mut info = apply_adjustments(hl.theme_info(name)?, adjustments);
    if let Some(customizer) = customizer {
        info = customizer(name, info);
    }
    theme_css::set_default_text(&mut info);
    Ok(info)
}

/// Replaces hue and chroma of the targeted colours in OKLCH space, keeping
/// lightness and alpha.
fn apply_adjustments(mut info: ThemeInfo, adjustments: Option<&ThemeAdjustments>) -> ThemeInfo {
    let Some(adj) = adjustments else {
        return info;
    };
    if adj.hue.is_none() && adj.chroma.is_none() {
        return info;
    }
    let tint = |hex: &str| -> String {
        if hex.is_empty() {
            return String::new();
        }
        let Some((l, mut c, mut h)) = color::to_oklch(hex) else {
            return hex.to_owned();
        };
        if let Some(hue) = adj.hue {
            h = hue;
        }
        if let Some(chroma) = adj.chroma {
            c = chroma;
        }
        let out = color::from_oklch(l, c, h);
        match color::parse_hex(hex) {
            Some((_, _, _, a)) if a < 1.0 => color::set_alpha(&out, a),
            _ => out,
        }
    };
    let targets = if adj.targets.is_empty() {
        AdjustTargets::BACKGROUNDS
    } else {
        adj.targets
    };
    if targets.contains(AdjustTargets::BACKGROUNDS) {
        info.bg = tint(&info.bg);
        info.selection_bg = tint(&info.selection_bg);
        info.fold_bg = tint(&info.fold_bg);
    }
    if targets.contains(AdjustTargets::FOREGROUNDS) {
        info.fg = tint(&info.fg);
        info.line_number_fg = tint(&info.line_number_fg);
    }
    info
}

pub struct KazariBuilder {
    highlighter: Box<dyn Highlighter>,
    config: Config,
    theme_adjustments: Option<ThemeAdjustments>,
    theme_customizer: Option<ThemeCustomizer>,
    post_render: Vec<PostRender>,
}

impl KazariBuilder {
    /// Appends a callback run on every rendered HTML block, after the previous ones.
    ///
    /// The block's source appears twice in that HTML: as highlighted spans inside `<pre>`,
    /// and as plain text in the copy button's `data-code` attribute in the toolbar, where
    /// only `"` and `&` are escaped. A callback that searches the whole string can match
    /// inside the attribute, and markup inserted there ends it early. To rewrite the
    /// code, work on the part of the string from `<pre` on.
    pub fn post_render(
        mut self,
        callback: impl Fn(String, &BlockInfo) -> String + Send + Sync + 'static,
    ) -> Self {
        self.post_render.push(Box::new(callback));
        self
    }

    /// Minimum WCAG contrast ratio of token colours against their background; 0
    /// disables the adjustment.
    pub fn min_contrast(mut self, ratio: f64) -> Self {
        self.config.min_contrast = ratio;
        self
    }

    /// Strip comments and whitespace from the generated CSS and JS (on by default).
    pub fn minify(mut self, enabled: bool) -> Self {
        self.config.minify = enabled;
        self
    }

    pub fn terminal_dot_style(mut self, style: crate::types::TerminalDotStyle) -> Self {
        self.config.terminal_dot_style = style;
        self
    }

    /// When framed blocks draw their title bar. A block overrides it with `titleBar=` in
    /// its meta string.
    pub fn title_bar(mut self, mode: TitleBarMode) -> Self {
        self.config.title_bar = mode;
        self
    }

    pub fn toolbar_buttons(mut self, mode: ToolbarButtonsMode) -> Self {
        self.config.toolbar_buttons = mode;
        self
    }

    /// Tints the extracted theme colours (page themes and per-block overrides).
    pub fn theme_adjustments(mut self, adjustments: ThemeAdjustments) -> Self {
        self.theme_adjustments = Some(adjustments);
        self
    }

    /// Runs after the adjustments on every extracted theme, with the theme name.
    pub fn theme_customizer(
        mut self,
        customizer: impl Fn(&str, ThemeInfo) -> ThemeInfo + Send + Sync + 'static,
    ) -> Self {
        self.theme_customizer = Some(Box::new(customizer));
        self
    }

    pub fn warning_handler(mut self, handler: impl Fn(&str) + Send + Sync + 'static) -> Self {
        self.config.warning_handler = Some(Box::new(handler));
        self
    }

    pub fn themes(mut self, light: &str, dark: Option<&str>) -> Self {
        self.config.light_theme = light.to_owned();
        self.config.dark_theme = dark.map(|d| d.to_owned());
        self
    }

    pub fn dark_mode(mut self, mode: crate::types::DarkMode) -> Self {
        self.config.dark_mode = mode;
        self
    }

    pub fn copy_button(mut self, enabled: bool) -> Self {
        self.config.copy_button = enabled;
        self
    }

    pub fn wrap_button(mut self, enabled: bool) -> Self {
        self.config.wrap_button = enabled;
        self
    }

    /// A toolbar button that hides and shows the line numbers of a block. Only framed
    /// blocks with line numbers get it. Off by default.
    pub fn line_numbers_button(mut self, enabled: bool) -> Self {
        self.config.line_numbers_button = enabled;
        self
    }

    pub fn fullscreen_button(mut self, enabled: bool) -> Self {
        self.config.fullscreen_button = enabled;
        self
    }

    pub fn theme_toggle(mut self, enabled: bool) -> Self {
        self.config.theme_toggle = enabled;
        self
    }

    pub fn output_panel(mut self, enabled: bool) -> Self {
        self.config.output_panel = enabled;
        self
    }

    pub fn output_collapsed(mut self, collapsed: bool) -> Self {
        self.config.output_default_collapsed = collapsed;
        self
    }

    pub fn output_separator(mut self, separator: &str) -> Self {
        self.config.output_separator = separator.to_owned();
        self
    }

    pub fn inline_links(mut self, enabled: bool) -> Self {
        self.config.inline_links = enabled;
        self
    }

    /// Ships the tab bar assets for `:::code-group` containers and lets the markdown
    /// adapter parse them.
    pub fn code_groups(mut self, enabled: bool) -> Self {
        self.config.code_groups = enabled;
        self
    }

    pub fn mermaid_pass_through(mut self, enabled: bool) -> Self {
        self.config.mermaid_pass_through = enabled;
        self
    }

    /// Enables threshold collapsing of long blocks.
    pub fn collapsible(mut self, config: CollapsibleConfig) -> Self {
        self.config.collapsible = Some(config);
        self
    }

    /// An empty icon slot before the title of editor frames, for a stylesheet to fill.
    /// Off by default. `false` also turns off the icons of
    /// [`KazariBuilder::file_icon_resolver`].
    pub fn file_icons(mut self, enabled: bool) -> Self {
        self.config.file_icons = Some(enabled);
        self
    }

    /// Custom markup for the file icon of an extension, replacing the placeholder
    /// span. It turns file icons on, unless [`KazariBuilder::file_icons`] or the config
    /// file turns them off.
    pub fn file_icon_resolver(
        mut self,
        resolver: impl Fn(&str) -> String + Send + Sync + 'static,
    ) -> Self {
        self.config.file_icon_resolver = Some(Box::new(resolver));
        self
    }

    pub fn lang_icon_mode(mut self, mode: LangIconMode) -> Self {
        self.config.lang_icon_mode = mode;
        self
    }

    pub fn line_numbers(mut self, enabled: bool) -> Self {
        self.config.defaults.line_numbers = enabled;
        self
    }

    pub fn frame_detection(mut self, enabled: bool) -> Self {
        self.config.frame_detection = enabled;
        self
    }

    pub fn file_name_extraction(mut self, enabled: bool) -> Self {
        self.config.file_name_extraction = enabled;
        self
    }

    pub fn language_badge(mut self, enabled: bool) -> Self {
        self.config.language_badge = enabled;
        self
    }

    pub fn tab_width(mut self, width: usize) -> Self {
        self.config.tab_width = width;
        self
    }

    pub fn notation_comments(mut self, enabled: bool) -> Self {
        self.config.notation_comments = enabled;
        self
    }

    pub fn visible_whitespace(mut self, enabled: bool) -> Self {
        self.config.visible_whitespace = enabled;
        self
    }

    /// The symbols shown for tabs and spaces when whitespace is visible; an empty
    /// string keeps the default.
    pub fn whitespace_symbols(mut self, tab: &str, space: &str) -> Self {
        if !tab.is_empty() {
            self.config.whitespace_tab = tab.to_owned();
        }
        if !space.is_empty() {
            self.config.whitespace_space = space.to_owned();
        }
        self
    }

    pub fn locale(mut self, locale: &str) -> Self {
        self.config.locale = locale.to_owned();
        self
    }

    /// Overrides single UI strings by their dotted key (`copy.label`, ...).
    pub fn ui_strings(mut self, overrides: HashMap<String, String>) -> Self {
        self.config.ui_string_overrides.extend(overrides);
        self
    }

    /// Name of the CSS cascade layer; an empty name disables the wrapper.
    pub fn cascade_layer(mut self, name: &str) -> Self {
        self.config.cascade_layer = name.to_owned();
        self
    }

    pub fn theme_css_root(mut self, selector: &str) -> Self {
        if !selector.is_empty() {
            self.config.theme_css_root = selector.to_owned();
        }
        self
    }

    /// Overrides CSS variables with the same value in both themes.
    pub fn style_overrides(mut self, overrides: BTreeMap<String, String>) -> Self {
        for (name, value) in overrides {
            self.config
                .style_overrides
                .insert(name, StyleValue::plain(&value));
        }
        self
    }

    /// Overrides CSS variables with separate light and dark values.
    pub fn themed_style_overrides(mut self, overrides: BTreeMap<String, (String, String)>) -> Self {
        for (name, (light, dark)) in overrides {
            self.config
                .style_overrides
                .insert(name, StyleValue::themed(&light, &dark));
        }
        self
    }

    pub fn config(mut self, config: Config) -> Self {
        self.config = config;
        self
    }

    /// Font family of Typst code blocks (the template defaults to DejaVu Sans Mono).
    pub fn typst_font(mut self, font: &str) -> Result<Self, Error> {
        self.config.typst.set_font(font)?;
        Ok(self)
    }

    /// Text size of Typst code blocks as a Typst length such as `10pt`.
    pub fn typst_size(mut self, size: &str) -> Result<Self, Error> {
        self.config.typst.set_size(size)?;
        Ok(self)
    }

    /// Fill of one Typst marker kind (`mark`, `ins`, `del`, `error`, `warning`) as a
    /// hex colour.
    pub fn typst_marker_color(mut self, marker: &str, color: &str) -> Result<Self, Error> {
        self.config.typst.set_marker_color(marker, color)?;
        Ok(self)
    }

    /// How Typst tokens are written: `raw` (the default) or `string`.
    pub fn typst_tokens(mut self, tokens: &str) -> Result<Self, Error> {
        self.config.typst.set_tokens(tokens)?;
        Ok(self)
    }

    /// What Typst output does with a language the backend does not know: `plain`
    /// (the default) or `raw`, which hands each line to Typst's own highlighter.
    pub fn typst_unknown_languages(mut self, mode: &str) -> Result<Self, Error> {
        self.config.typst.set_unknown_languages(mode)?;
        Ok(self)
    }

    pub fn config_file(mut self, yaml_str: &str) -> Result<Self, Error> {
        let file_config = crate::config::FileConfig::from_yaml(yaml_str)?;
        file_config.apply(&mut self.config)?;
        Ok(self)
    }

    pub fn build(self) -> Result<Kazari, Error> {
        let adjustments = self.theme_adjustments.as_ref();
        let customizer = self.theme_customizer.as_ref();
        let light_info = extract_theme_info(
            self.highlighter.as_ref(),
            &self.config.light_theme,
            adjustments,
            customizer,
        )?;
        let dark_info = match &self.config.dark_theme {
            Some(dark) => Some(extract_theme_info(
                self.highlighter.as_ref(),
                dark,
                adjustments,
                customizer,
            )?),
            None => None,
        };

        let strings = locale::resolve(&self.config.locale, &self.config.ui_string_overrides);

        Ok(Kazari {
            highlighter: self.highlighter,
            config: self.config,
            strings,
            light_info,
            dark_info,
            theme_adjustments: self.theme_adjustments,
            theme_customizer: self.theme_customizer,
            post_render: self.post_render,
            overrides: RwLock::new(HashMap::new()),
        })
    }
}

#[cfg(test)]
mod sync_tests {
    use super::*;

    fn assert_sync<T: Send + Sync>() {}

    #[test]
    fn engine_is_shareable_across_threads() {
        assert_sync::<Kazari>();
        assert_sync::<KazariBuilder>();
    }
}

#[cfg(all(test, feature = "irosashi"))]
mod tests {
    use super::*;
    use crate::types::MarkerType;
    use std::sync::{Arc, Mutex};

    fn test_engine() -> Kazari {
        let hl = irosashi::Highlighter::new().unwrap();
        Kazari::builder(hl)
            .minify(false)
            .themes("github-light", Some("github-dark"))
            .min_contrast(0.0)
            .build()
            .unwrap()
    }

    fn info(bg: &str, fg: &str) -> ThemeInfo {
        ThemeInfo {
            bg: bg.into(),
            fg: fg.into(),
            ..Default::default()
        }
    }

    #[test]
    fn adjustments_hue_applied_to_bg() {
        let adj = ThemeAdjustments {
            hue: Some(145.0),
            chroma: Some(0.05),
            targets: AdjustTargets::empty(),
        };
        let out = apply_adjustments(info("#3366cc", "#ffffff"), Some(&adj));
        assert_ne!(out.bg, "#3366cc");
        let (_, _, h) = color::to_oklch(&out.bg).unwrap();
        assert!((143.0..=147.0).contains(&h), "hue {h}");
        assert_eq!(out.fg, "#ffffff", "default targets leave foregrounds alone");
    }

    #[test]
    fn adjustments_chroma_only_keeps_lightness() {
        let adj = ThemeAdjustments {
            chroma: Some(0.0),
            ..Default::default()
        };
        let out = apply_adjustments(info("#3366cc", ""), Some(&adj));
        let (before, _, _) = color::to_oklch("#3366cc").unwrap();
        let (after, c, _) = color::to_oklch(&out.bg).unwrap();
        assert!(c <= 0.005, "chroma {c}");
        assert!((after - before).abs() <= 0.01);
    }

    #[test]
    fn adjustments_targets_foregrounds() {
        let adj = ThemeAdjustments {
            hue: Some(30.0),
            chroma: Some(0.08),
            targets: AdjustTargets::FOREGROUNDS,
        };
        let mut input = info("#1e1e2e", "#3366cc");
        input.line_number_fg = "#3366cc".into();
        let out = apply_adjustments(input, Some(&adj));
        assert_eq!(out.bg, "#1e1e2e");
        assert_ne!(out.fg, "#3366cc");
        assert_ne!(out.line_number_fg, "#3366cc");
    }

    #[test]
    fn adjustments_none_is_noop_and_alpha_kept() {
        let mut input = info("#1e1e2e", "#cdd6f4");
        input.selection_bg = "#45475a80".into();
        assert_eq!(
            apply_adjustments(input.clone(), Some(&ThemeAdjustments::default())),
            input
        );
        assert_eq!(apply_adjustments(input.clone(), None), input);
        let adj = ThemeAdjustments {
            hue: Some(200.0),
            ..Default::default()
        };
        let out = apply_adjustments(input, Some(&adj));
        assert_eq!(out.selection_bg.len(), 9);
        assert!(out.selection_bg.ends_with("80"));
    }

    #[test]
    fn adjustments_reach_css_and_customizer_runs_after() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&seen);
        let kz = Kazari::builder(irosashi::Highlighter::new().unwrap())
            .minify(false)
            .themes("github-light", Some("github-dark"))
            .theme_adjustments(ThemeAdjustments {
                hue: Some(145.0),
                chroma: Some(0.05),
                targets: AdjustTargets::empty(),
            })
            .theme_customizer(move |name, mut ti| {
                sink.lock().unwrap().push((name.to_owned(), ti.bg.clone()));
                if name == "github-light" {
                    ti.bg = "#123456".into();
                }
                ti
            })
            .build()
            .unwrap();
        let calls = seen.lock().unwrap().clone();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].0, "github-light");
        assert_eq!(calls[1].0, "github-dark");
        // White has lightness 1, so no chroma fits the gamut and it stays white.
        assert_eq!(calls[0].1, "#ffffff");
        assert_ne!(calls[1].1, "#24292e", "customizer sees the tinted dark bg");
        let css = kz.css();
        assert!(css.contains("--kz-editor-bg: #123456;"));
        assert!(css.contains("--kz-editor-fg: #24292e;"), "fg untouched");
    }

    #[test]
    fn customizer_both_themes() {
        let kz = Kazari::builder(irosashi::Highlighter::new().unwrap())
            .minify(false)
            .themes("github-light", Some("github-dark"))
            .theme_customizer(|name, mut ti| {
                ti.bg = if name == "github-light" {
                    "#f0f0f0".into()
                } else {
                    "#111111".into()
                };
                ti
            })
            .build()
            .unwrap();
        let css = kz.css();
        assert!(css.contains("--kz-editor-bg: #f0f0f0;"));
        assert!(css.contains("--kz-editor-bg: #111111;"));
        assert!(!css.contains("--kz-editor-bg: #ffffff;"));
    }

    #[test]
    fn override_emits_themed_wrapper_and_both_slots() {
        let kz = test_engine();
        let html = kz
            .render_with_meta("let x = 1;", "javascript theme=\"dracula\"")
            .unwrap();
        assert!(html.contains("class=\"kazari-block kz-themed kz-hover-buttons not-content\""));
        assert!(
            html.contains(" style=\"--kz-ovl-editor-bg:#282A36;"),
            "{html}"
        );
        assert!(html.contains("--kz-ovd-editor-bg:#282A36;"));
        assert!(html.contains("--kz-ovl-editor-fg:"));
        assert!(
            html.contains("--sd:"),
            "dark tokens come from the override too"
        );
        assert!(!html.contains("kz-themed[data"));
    }

    #[test]
    fn override_absent_or_same_is_noop() {
        let kz = test_engine();
        let plain = kz.render_with_meta("x", "text").unwrap();
        assert!(!plain.contains("kz-themed"));
        let same = kz
            .render_with_meta("x", "text theme=\"github-light,github-dark\"")
            .unwrap();
        assert!(!same.contains("kz-themed"));
        assert!(!same.contains("--kz-ovl-"));
    }

    #[test]
    fn override_partial_comma_has_no_dark_slot() {
        let kz = test_engine();
        let html = kz
            .render_with_meta("let x = 1;", "javascript theme=\"dracula,\"")
            .unwrap();
        assert!(html.contains("--kz-ovl-editor-bg:"));
        assert!(!html.contains("--kz-ovd-"));
        assert!(!html.contains("--sd:"));
    }

    #[test]
    fn override_single_theme_page_stays_single() {
        let kz = Kazari::builder(irosashi::Highlighter::new().unwrap())
            .minify(false)
            .themes("github-light", None)
            .build()
            .unwrap();
        let html = kz
            .render_with_meta("let x = 1;", "javascript theme=\"dracula\"")
            .unwrap();
        assert!(html.contains("kz-themed"));
        assert!(html.contains("--kz-ovl-editor-bg:#282A36"));
        assert!(!html.contains("--kz-ovd-"));
        assert!(!html.contains("--sd:"));
    }

    #[test]
    fn override_unknown_theme_warns_once_and_keeps_page_colors() {
        let warnings = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&warnings);
        let kz = Kazari::builder(irosashi::Highlighter::new().unwrap())
            .minify(false)
            .themes("github-light", Some("github-dark"))
            .warning_handler(move |m| sink.lock().unwrap().push(m.to_owned()))
            .build()
            .unwrap();
        let html = kz
            .render_with_meta("x", "text theme=\"no-such-theme\"")
            .unwrap();
        assert_eq!(html, kz.render_with_meta("x", "text").unwrap());
        let warnings = warnings.lock().unwrap();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("unknown theme \"no-such-theme\""));

        let kz2 = Kazari::builder(irosashi::Highlighter::new().unwrap())
            .minify(false)
            .themes("github-light", Some("github-dark"))
            .build()
            .unwrap();
        let html = kz2
            .render_with_meta("x", "text theme=\"dracula,no-such-theme\"")
            .unwrap();
        assert!(html.contains("--kz-ovl-editor-bg:#282A36"), "{html}");
    }

    #[test]
    fn override_is_cached_per_meta_string() {
        let calls = Arc::new(Mutex::new(0usize));
        let sink = Arc::clone(&calls);
        let kz = Kazari::builder(irosashi::Highlighter::new().unwrap())
            .minify(false)
            .themes("github-light", Some("github-dark"))
            .theme_customizer(move |_, ti| {
                *sink.lock().unwrap() += 1;
                ti
            })
            .build()
            .unwrap();
        assert_eq!(*calls.lock().unwrap(), 2);
        kz.render_with_meta("x", "text theme=\"dracula\"").unwrap();
        assert_eq!(*calls.lock().unwrap(), 4);
        kz.render_with_meta("y", "text theme=\"dracula\"").unwrap();
        assert_eq!(*calls.lock().unwrap(), 4, "second render hits the cache");
    }

    fn first_style_var(html: &str, var: &str) -> String {
        let start = html.find(var).map(|i| i + var.len()).expect(var);
        let rest = &html[start..];
        let end = rest.find([';', '"']).unwrap();
        rest[..end].to_owned()
    }

    fn contrast_engine(dark: Option<&str>) -> Kazari {
        Kazari::builder(irosashi::Highlighter::new().unwrap())
            .minify(false)
            .themes("github-light", dark)
            .min_contrast(5.5)
            .build()
            .unwrap()
    }

    #[test]
    fn contrast_zero_turns_it_off_and_a_ratio_adjusts() {
        let plain = test_engine()
            .render_with_meta("// note", "javascript")
            .unwrap();
        let original = first_style_var(&plain, "--sl:");
        assert!(
            color::contrast_ratio(&original, "#ffffff") < 5.5,
            "{original}"
        );

        let html = contrast_engine(None)
            .render_with_meta("// note", "javascript")
            .unwrap();
        let adjusted = first_style_var(&html, "--sl:");
        assert_eq!(
            adjusted,
            color::ensure_contrast_on_background(&original, "#ffffff", 5.5)
        );
        assert!(color::contrast_ratio(&adjusted, "#ffffff") >= 5.5);
        assert!(!html.contains("--sd:"));
    }

    #[test]
    fn contrast_marked_lines_use_marker_background() {
        let original = first_style_var(
            &test_engine()
                .render_with_meta("// note", "javascript")
                .unwrap(),
            "--sl:",
        );
        let kz = contrast_engine(Some("github-dark"));
        let html = kz
            .render_with_meta("// note\n// note\n// note", "javascript {1} ins={2}")
            .unwrap();
        let lines: Vec<&str> = html.split("<div class=\"kz-line").skip(1).collect();
        let mark_bg = crate::config::compute_marker_bgs("#ffffff");
        assert_eq!(
            first_style_var(lines[0], "--sl:"),
            color::ensure_contrast_on_background(
                &original,
                mark_bg.bg(MarkerType::Mark, false).unwrap(),
                5.5
            )
        );
        assert_eq!(
            first_style_var(lines[1], "--sl:"),
            color::ensure_contrast_on_background(
                &original,
                mark_bg.bg(MarkerType::Ins, false).unwrap(),
                5.5
            )
        );
        assert_eq!(
            first_style_var(lines[2], "--sl:"),
            color::ensure_contrast_on_background(&original, "#ffffff", 5.5)
        );
        let dark_original = first_style_var(
            &test_engine()
                .render_with_meta("// note", "javascript")
                .unwrap(),
            "--sd:",
        );
        assert_eq!(
            first_style_var(lines[2], "--sd:"),
            color::ensure_contrast_on_background(&dark_original, "#24292e", 5.5)
        );
    }

    #[test]
    fn contrast_uses_override_theme_background() {
        let kz = contrast_engine(Some("github-dark"));
        let html = kz
            .render_with_meta("// note", "javascript theme=\"dracula\"")
            .unwrap();
        let light = first_style_var(&html, "--sl:");
        assert!(
            color::contrast_ratio(&light, "#282A36") >= 5.5,
            "{light} on dracula"
        );
    }

    #[test]
    fn post_render_chain_and_block_info() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&seen);
        let kz = Kazari::builder(irosashi::Highlighter::new().unwrap())
            .minify(false)
            .themes("github-light", Some("github-dark"))
            .post_render(|html, _| html + "<!--a-->")
            .post_render(move |html, info| {
                sink.lock().unwrap().push(info.clone());
                html + "<!--b-->"
            })
            .build()
            .unwrap();
        let html = kz
            .render_with_meta("// main.go\npackage main\n", "go showLineNumbers")
            .unwrap();
        assert!(html.ends_with("</div><!--a--><!--b-->"));
        let info = seen.lock().unwrap()[0].clone();
        assert_eq!(info.lang, "go");
        assert_eq!(info.title, "main.go");
        assert_eq!(info.frame, Frame::Code);
        assert_eq!(info.raw_code, "package main\n");
        assert_eq!(info.line_count, 1);
        assert_eq!(info.meta, "go showLineNumbers");
        assert!(info.theme.is_empty());

        let html = kz
            .render_with_meta("+a\n-b", "diff lang=\"go\" theme=\"dracula\"")
            .unwrap();
        assert!(html.contains("<!--b-->"));
        let info = seen.lock().unwrap()[1].clone();
        assert_eq!(info.lang, "go");
        assert_eq!(info.theme, "dracula");
        assert_eq!(info.line_count, 2);

        kz.render(
            "echo hi",
            &Options {
                lang: "bash".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let info = seen.lock().unwrap()[2].clone();
        assert_eq!(info.frame, Frame::Terminal);
        assert!(info.meta.is_empty());

        let mermaid = kz.render_with_meta("graph TD", "mermaid").unwrap();
        assert!(!mermaid.contains("<!--"));
        assert_eq!(seen.lock().unwrap().len(), 3);
    }

    #[test]
    fn ansi_standard_colors_become_vars() {
        let kz = test_engine();
        let html = kz
            .render_with_meta(
                "\x1b[31mred\x1b[0m \x1b[91mbright\x1b[0m \x1b[42mbg\x1b[0m \x1b[38;5;196mcube\x1b[0m \x1b[97mbw",
                "ansi",
            )
            .unwrap();
        assert!(html.contains("--sl:var(--kz-ansi-red,#cc0000);"), "{html}");
        assert!(html.contains("--sd:var(--kz-ansi-red,#cc0000)"));
        assert!(html.contains("--sl:var(--kz-ansi-bright-red,#ef2929)"));
        assert!(html.contains("--slbg:var(--kz-ansi-green,#4e9a06)"));
        assert!(html.contains("--sdbg:var(--kz-ansi-green,#4e9a06)"));
        assert!(html.contains("--sl:#ff0000"), "256-colour cube stays hex");
        assert!(
            html.contains("--sl:var(--kz-ansi-white,#d3d7cf)"),
            "bright white shares white"
        );
        assert!(!html.contains("--sl:#cd3131"));
        assert!(!kz.css().contains("--kz-ansi-"));
        assert!(!kz.theme_css().contains("--kz-ansi-"));

        let text = kz.render_with_meta("plain", "text").unwrap();
        assert!(!text.contains("--kz-ansi-"));

        let contrast = contrast_engine(Some("github-dark"))
            .render_with_meta("\x1b[31mred", "ansi")
            .unwrap();
        assert!(contrast.contains("--sl:var(--kz-ansi-red,#cc0000)"));
    }

    #[test]
    fn theme_css_has_vars_only() {
        let kz = test_engine();
        let css = kz.theme_css();
        assert!(
            css.starts_with("@layer kazari {\n:root {"),
            "{}",
            &css[..80]
        );
        assert!(css.contains("--kz-editor-bg: #fff;"));
        assert!(css.contains(".dark .kazari-block .kz-line span[style^=\"--\"]"));
        assert!(!css.contains(".kz-toolbar"));
        assert!(!css.contains(".kazari-block {"));
        assert!(css.len() < kz.css().len());
    }

    #[test]
    fn assets_are_hashed_and_stable() {
        let kz = Kazari::builder(irosashi::Highlighter::new().unwrap())
            .themes("github-light", Some("github-dark"))
            .build()
            .unwrap();
        let assets = kz.assets();
        assert_eq!(assets.css.hash.len(), 8);
        assert!(assets.css.hash.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(
            assets.css.filename,
            format!("kazari-{}.css", assets.css.hash)
        );
        assert_eq!(assets.js.filename, format!("kazari-{}.js", assets.js.hash));
        assert_eq!(assets.css.content, kz.css());
        assert!(assets.css.content.starts_with("@layer kazari{:root{"));
        assert_eq!(kz.assets(), assets);

        let other = Kazari::builder(irosashi::Highlighter::new().unwrap())
            .themes("github-light", None)
            .build()
            .unwrap()
            .assets();
        assert_ne!(other.css.hash, assets.css.hash);
        assert_eq!(other.js.hash, assets.js.hash, "same scripts, same hash");
    }

    #[test]
    fn override_css_rules() {
        let kz = test_engine();
        let css = kz.css();
        assert!(css.contains(
            ".kazari-block.kz-themed { --kz-editor-bg: var(--kz-ovl-editor-bg); --kz-editor-fg: var(--kz-ovl-editor-fg); --kz-ln-fg: var(--kz-ovl-ln-fg); "
        ));
        assert!(css.contains(
            ".dark .kazari-block.kz-themed { --kz-editor-bg: var(--kz-ovd-editor-bg, var(--kz-ovl-editor-bg)); "
        ));
        assert!(!css.contains("kz-themed[data-kz-theme"));

        let toggled = Kazari::builder(irosashi::Highlighter::new().unwrap())
            .minify(false)
            .themes("github-light", Some("github-dark"))
            .theme_toggle(true)
            .collapsible(CollapsibleConfig::default())
            .build()
            .unwrap()
            .css();
        assert!(toggled.contains(
            ".kazari-block.kz-themed[data-kz-theme=\"dark\"] { --kz-editor-bg: var(--kz-ovd-editor-bg, var(--kz-ovl-editor-bg)); "
        ));
        assert!(toggled.contains(
            "--kz-collapse-btn-fg: var(--kz-ovl-collapse-btn-fg); --kz-collapse-btn-bg: var(--kz-ovl-collapse-btn-bg); "
        ));
        assert!(toggled.contains(
            ".kazari-block.kz-themed[data-kz-theme=\"light\"] { --kz-editor-bg: var(--kz-ovl-editor-bg); "
        ));
        assert!(toggled.contains("--kz-collapse-gradient-end: var(--kz-editor-bg); }"));
    }

    #[test]
    fn render_with_meta_basic() {
        let kz = test_engine();
        let html = kz.render_with_meta("let x = 1;", "javascript").unwrap();
        assert!(html.contains("kazari-block"));
        assert!(html.contains("kz-line"));
        assert!(html.contains("--sl:"));
    }

    #[test]
    fn render_with_meta_line_numbers() {
        let kz = test_engine();
        let html = kz
            .render_with_meta("let x = 1;\nlet y = 2;", "js showLineNumbers")
            .unwrap();
        assert!(html.contains("kz-gutter"));
        assert!(html.contains("kz-ln"));
    }

    #[test]
    fn render_with_meta_markers() {
        let kz = test_engine();
        let html = kz
            .render_with_meta("line1\nline2\nline3", "text {2}")
            .unwrap();
        assert!(html.contains("highlight"));
        assert!(html.contains("mark"));
    }

    #[test]
    fn render_with_meta_title() {
        let kz = test_engine();
        let html = kz
            .render_with_meta("fn main() {}", "rust title=\"app.rs\"")
            .unwrap();
        assert!(html.contains("kz-title"));
        assert!(html.contains("app.rs"));
    }

    #[test]
    fn render_with_meta_terminal_frame() {
        let kz = test_engine();
        let html = kz.render_with_meta("echo hello", "bash").unwrap();
        assert!(html.contains("is-terminal"));
        assert!(html.contains("kz-terminal-dots"));
    }

    #[test]
    fn render_with_meta_focus() {
        let kz = test_engine();
        let html = kz.render_with_meta("a\nb\nc", "text focus={2}").unwrap();
        assert!(html.contains("has-focus"));
        assert!(html.contains("focused"));
    }

    #[test]
    fn render_with_meta_diff() {
        let kz = test_engine();
        let html = kz
            .render_with_meta("+ added\n- removed\n context", "diff lang=\"go\"")
            .unwrap();
        assert!(html.contains("ins"));
        assert!(html.contains("del"));
    }

    #[test]
    fn render_with_options() {
        let kz = test_engine();
        let html = kz
            .render(
                "let x = 1;",
                &Options {
                    lang: "javascript".into(),
                    line_numbers: Some(true),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(html.contains("kz-gutter"));
    }

    #[test]
    fn css_output_contains_vars_and_rules() {
        let kz = test_engine();
        let css = kz.css();
        assert!(css.contains(":root {"));
        assert!(css.contains("--kz-editor-bg"));
        assert!(css.contains(".kazari-block"));
        assert!(css.contains("kz-line span[style^=\"--\"]"));
    }

    #[test]
    fn js_output_non_empty() {
        let kz = test_engine();
        let js = kz.js();
        assert!(!js.is_empty());
    }

    #[test]
    fn file_name_extraction_works() {
        let kz = test_engine();
        let html = kz
            .render_with_meta("// main.go\npackage main", "go")
            .unwrap();
        assert!(html.contains("main.go"));
        assert!(html.contains("kz-title"));
    }

    #[test]
    fn language_badge_displayed() {
        let kz = test_engine();
        let html = kz.render_with_meta("let x = 1;", "javascript").unwrap();
        assert!(html.contains("kz-lang"));
        assert!(html.contains("JavaScript"));
    }

    #[test]
    fn copy_button_present() {
        let kz = test_engine();
        let html = kz.render_with_meta("hello", "text").unwrap();
        assert!(html.contains("kz-copy-btn"));
        assert!(html.contains("data-code="));
    }

    #[test]
    fn data_line_count_attribute() {
        let kz = test_engine();
        let html = kz.render_with_meta("a\nb\nc", "text").unwrap();
        assert!(html.contains("data-lines=\"3\""));
    }

    #[test]
    fn single_theme_no_dark_vars() {
        let hl = irosashi::Highlighter::new().unwrap();
        let kz = Kazari::builder(hl)
            .minify(false)
            .themes("github-light", None)
            .build()
            .unwrap();
        let html = kz.render_with_meta("let x = 1;", "js").unwrap();
        assert!(html.contains("--sl:"));
        assert!(!html.contains("--sd:"));
    }

    #[test]
    fn render_inline_marker_literal() {
        let kz = test_engine();
        let html = kz
            .render(
                "let x = 1;",
                &Options {
                    lang: "javascript".into(),
                    inline_markers: vec![InlineMarker {
                        marker_type: MarkerType::Mark,
                        text: "x".into(),
                        is_regex: false,
                    }],
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(html.contains("<mark>"));
        assert!(html.contains("</mark>"));
    }

    #[test]
    fn render_inline_marker_ins_del() {
        let kz = test_engine();
        let html = kz
            .render(
                "old_fn new_fn",
                &Options {
                    lang: "text".into(),
                    inline_markers: vec![
                        InlineMarker {
                            marker_type: MarkerType::Del,
                            text: "old_fn".into(),
                            is_regex: false,
                        },
                        InlineMarker {
                            marker_type: MarkerType::Ins,
                            text: "new_fn".into(),
                            is_regex: false,
                        },
                    ],
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(html.contains("<del>"));
        assert!(html.contains("<ins>"));
    }

    #[test]
    fn render_inline_marker_regex() {
        let kz = test_engine();
        let html = kz
            .render(
                "let count = 42;",
                &Options {
                    lang: "javascript".into(),
                    inline_markers: vec![InlineMarker {
                        marker_type: MarkerType::Mark,
                        text: r"\d+".into(),
                        is_regex: true,
                    }],
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(html.contains("<mark>"));
    }

    #[test]
    fn render_inline_marker_via_meta() {
        let kz = test_engine();
        let html = kz
            .render_with_meta("let x = 1;", "javascript \"x\"")
            .unwrap();
        assert!(html.contains("<mark>"));
    }

    fn notation_engine() -> Kazari {
        let hl = irosashi::Highlighter::new().unwrap();
        Kazari::builder(hl)
            .minify(false)
            .themes("github-light", Some("github-dark"))
            .notation_comments(true)
            .build()
            .unwrap()
    }

    #[test]
    fn notation_is_off_by_default() {
        let kz = test_engine();
        let html = kz
            .render_with_meta("a // [!code ++]", "javascript")
            .unwrap();
        assert!(html.contains("[!code"));
        assert!(!html.contains("highlight"));
    }

    #[test]
    fn notation_diff_highlight_error_warning() {
        let kz = notation_engine();
        let html = kz
            .render_with_meta(
                "a // [!code ++]\nb // [!code --]\nc // [!code highlight]\nd // [!code error]\ne // [!code warning]\nf",
                "javascript",
            )
            .unwrap();
        assert!(!html.contains("[!code"));
        assert!(html.contains("kz-line highlight ins"));
        assert!(html.contains("kz-line highlight del"));
        assert!(html.contains("kz-line highlight mark"));
        assert!(html.contains("kz-line highlight error"));
        assert!(html.contains("kz-line highlight warning"));
        assert!(html.contains("data-lines=\"6\""));
    }

    #[test]
    fn notation_focus_and_word() {
        let kz = notation_engine();
        let html = kz
            .render_with_meta(
                "foo // [!code focus]\nbar foo // [!code word:foo]",
                "javascript",
            )
            .unwrap();
        assert!(html.contains("has-focus"));
        assert!(html.contains("kz-line focused"));
        assert_eq!(html.matches("<mark>foo</mark>").count(), 2);
    }

    #[test]
    fn notation_removes_blank_lines_and_combines_with_meta_markers() {
        let kz = notation_engine();
        let html = kz
            .render_with_meta("x\n// [!code ++]\ny // [!code highlight]", "javascript {1}")
            .unwrap();
        assert!(html.contains("data-lines=\"2\""));
        assert_eq!(html.matches("kz-line highlight mark").count(), 2);
        assert!(!html.contains("highlight ins"));
    }

    #[test]
    fn notation_unknown_annotation_warns() {
        use std::sync::{Arc, Mutex};
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&seen);
        let hl = irosashi::Highlighter::new().unwrap();
        let config = Config {
            notation_comments: true,
            warning_handler: Some(Box::new(move |msg: &str| {
                sink.lock().unwrap().push(msg.to_owned());
            })),
            ..Default::default()
        };
        let kz = Kazari::builder(hl)
            .minify(false)
            .config(config)
            .build()
            .unwrap();
        kz.render_with_meta("a // [!code nope]", "javascript")
            .unwrap();
        assert_eq!(
            *seen.lock().unwrap(),
            ["unknown code notation [!code nope]"]
        );
    }

    #[test]
    fn visible_whitespace_wraps_spaces_and_tabs() {
        let hl = irosashi::Highlighter::new().unwrap();
        let kz = Kazari::builder(hl)
            .minify(false)
            .themes("github-light", None)
            .visible_whitespace(true)
            .build()
            .unwrap();
        let html = kz.render_with_meta("a b", "text").unwrap();
        assert!(html.contains("a<span class=\"ws-space\">\u{b7}</span>b"));

        let hl = irosashi::Highlighter::new().unwrap();
        let kz = Kazari::builder(hl)
            .minify(false)
            .themes("github-light", None)
            .visible_whitespace(true)
            .whitespace_symbols(">", "_")
            .build()
            .unwrap();
        let html = kz
            .render(
                "a b c",
                &Options {
                    lang: "text".into(),
                    inline_markers: vec![InlineMarker {
                        marker_type: MarkerType::Mark,
                        text: "b c".into(),
                        is_regex: false,
                    }],
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(
            html.contains(
                "a<span class=\"ws-space\">_</span><mark>b<span class=\"ws-space\">_</span>c</mark>"
            ),
            "{html}"
        );

        let plain = test_engine().render_with_meta("a b", "text").unwrap();
        assert!(!plain.contains("ws-space"));
    }

    #[test]
    fn ansi_input_renders_through_kazari() {
        let kz = test_engine();
        let html = kz
            .render_with_meta("\x1b[31mred\x1b[0m plain", "ansi")
            .unwrap();
        assert!(html.contains("--sl:var(--kz-ansi-red,#cc0000)"));
        assert!(html.contains(">red</span>"));
        assert!(!html.contains('\x1b'));
    }

    /// Every pair of text colour and background in the light (`l`) or dark (`d`) theme.
    fn ansi_pairs(html: &str, theme: char, editor_bg: &str) -> Vec<(String, String)> {
        let value = |style: &str, var: &str| {
            style.split(';').find_map(|part| {
                let hex = part.strip_prefix(var)?;
                Some(hex[hex.find('#')?..].trim_end_matches(')').to_owned())
            })
        };
        html.split("style=\"")
            .skip(1)
            .filter_map(|rest| {
                let style = &rest[..rest.find('"')?];
                let fg = value(style, &format!("--s{theme}:"))?;
                let bg = value(style, &format!("--s{theme}bg:"));
                Some((fg, bg.unwrap_or_else(|| editor_bg.to_owned())))
            })
            .collect()
    }

    #[test]
    fn ansi_text_is_readable_on_its_own_background() {
        let mut code = String::new();
        for i in 0..8 {
            code += &format!("\x1b[3{i}mnamed\x1b[0m \x1b[9{i}mbright\x1b[0m ");
            code += &format!("\x1b[4{i}mplain\x1b[0m \x1b[3{i};4{i}msame\x1b[0m ");
        }
        code += "\x1b[38;5;16mcube\x1b[0m \x1b[48;5;16mcube\x1b[0m ";
        code += "\x1b[38;2;250;250;250;48;2;255;255;255mtrue\x1b[0m";
        let html = contrast_engine(Some("github-dark"))
            .render_with_meta(&code, "ansi")
            .unwrap();
        for (theme, editor_bg) in [('l', "#ffffff"), ('d', "#24292e")] {
            let pairs = ansi_pairs(&html, theme, editor_bg);
            assert!(pairs.len() >= 32, "{}: {html}", pairs.len());
            for (fg, bg) in pairs {
                let ratio = crate::color::visible_contrast(&fg, 1.0, &[&bg]);
                assert!(ratio >= 5.5, "{theme}: {fg} on {bg} has {ratio:.2}");
            }
        }
        assert!(html.contains("--sl:var(--kz-ansi-white,#"));
    }

    #[test]
    fn marked_lines_name_the_start_of_each_run() {
        let words = |kz: &Kazari, meta: &str| -> Vec<String> {
            let html = kz.render_with_meta("a\nb\nc\nd\ne\nf", meta).unwrap();
            html.split("<div class=\"kz-line")
                .skip(1)
                .map(|line| {
                    let tag = &line[..line.find('>').unwrap()];
                    tag.split("data-kz-mark=\"")
                        .nth(1)
                        .map_or_else(String::new, |w| w.trim_end_matches('"').to_owned())
                })
                .collect()
        };
        let kz = test_engine();
        for (meta, want) in [
            (
                "text {1-2,4}",
                ["Highlighted", "", "", "Highlighted", "", ""],
            ),
            (
                "text ins={1-2} del={3-4}",
                ["Added", "", "Removed", "", "", ""],
            ),
            (
                "text ins={1-2} ins={\"New\":3-4}",
                ["Added", "", "Added", "", "", ""],
            ),
            (
                "text startLineNumber=0 {0-1}",
                ["Highlighted", "", "", "", "", ""],
            ),
            ("text", ["", "", "", "", "", ""]),
        ] {
            assert_eq!(words(&kz, meta), want, "{meta}");
        }
    }

    #[test]
    fn error_and_warning_lines_have_their_own_words() {
        let kz = Kazari::builder(irosashi::Highlighter::new().unwrap())
            .notation_comments(true)
            .locale("fr-FR")
            .build()
            .unwrap();
        let code = "x = 1 // [!code error]\ny = 2 // [!code warning]\nz = 3";
        let html = kz.render_with_meta(code, "javascript").unwrap();
        assert!(html.contains("data-kz-mark=\"Erreur\""), "{html}");
        assert!(html.contains("data-kz-mark=\"Avertissement\""), "{html}");
        assert_eq!(html.matches("data-kz-mark").count(), 2);
    }

    #[test]
    fn css_and_js_have_the_accessibility_rules() {
        let kz = Kazari::builder(irosashi::Highlighter::new().unwrap())
            .minify(false)
            .collapsible(CollapsibleConfig::default())
            .output_panel(true)
            .build()
            .unwrap();
        let css = kz.css();
        for want in [
            "@media (forced-colors: active)",
            "text-decoration: underline;",
            "text-decoration: line-through;",
            "content: var(--kz-ins-indicator) \" \" attr(data-label);",
            "content: attr(data-kz-mark);",
            "--kz-focus-dimmed-opacity: 0.7;",
            ".kazari-block:hover code.has-focus",
            ".kazari-block:has(:focus-visible) code.has-focus",
            "--kz-copy-success-bg: #15803d;",
            "--kz-copy-success-border: #15803d;",
        ] {
            assert!(css.contains(want), "no {want:?} in the CSS");
        }
        let toggle = css.split(".kz-output-toggle {").nth(1).unwrap();
        assert!(!toggle[..toggle.find('}').unwrap()].contains("opacity"));
        assert!(kz.js().contains("scrollIntoView({ behavior: 'instant' })"));
    }

    #[test]
    fn render_with_meta_typst_basic() {
        let kz = test_engine();
        let out = kz
            .render_with_meta_typst("let x = 1;", "javascript")
            .unwrap();
        assert!(
            out.starts_with("#code-block(lang: \"javascript\", fg: rgb(\""),
            "{out}"
        );
        assert!(
            out.contains("#code-line[#text(fill: rgb(\"#d73a49\"))[`let`]"),
            "{out}"
        );
        assert!(out.ends_with("]\n]"), "{out}");
    }

    #[test]
    fn render_with_meta_typst_line_numbers() {
        let kz = test_engine();
        let out = kz
            .render_with_meta_typst("a\nb", "text showLineNumbers startLineNumber=9")
            .unwrap();
        assert!(
            out.contains("numbers: true, gutter-width: 2 * 0.65em"),
            "{out}"
        );
        assert!(out.contains("#code-line(num: 10)[`b`]"), "{out}");
    }

    #[test]
    fn render_with_meta_typst_markers() {
        let kz = test_engine();
        let out = kz
            .render_with_meta_typst("a\nb\nc", "text {1} ins={2} del={3}")
            .unwrap();
        assert!(out.contains("#code-line(mark: \"mark\")[`a`]"), "{out}");
        assert!(out.contains("#code-line(mark: \"ins\")[`b`]"), "{out}");
        assert!(out.contains("#code-line(mark: \"del\")[`c`]"), "{out}");
    }

    #[test]
    fn render_with_meta_typst_focus() {
        let kz = test_engine();
        let out = kz.render_with_meta_typst("a\nb", "text focus={1}").unwrap();
        assert!(out.contains("#code-line[`a`]"), "{out}");
        assert!(
            out.contains("#code-line[#text(fill: rgb(\"#24292e\").transparentize(60%))[`b`]]"),
            "{out}"
        );
    }

    #[test]
    fn render_with_meta_typst_title() {
        let kz = test_engine();
        let out = kz
            .render_with_meta_typst("x", r#"rust title="app.rs""#)
            .unwrap();
        assert!(out.contains("title: \"app.rs\", "), "{out}");
    }

    #[test]
    fn typst_unknown_languages_raw_hands_only_unknown_languages_to_typst() {
        let kz = Kazari::builder(irosashi::Highlighter::new().unwrap())
            .themes("github-light", None)
            .typst_unknown_languages("raw")
            .unwrap()
            .build()
            .unwrap();
        let out = kz.render_with_meta_typst("a b", "kzdemo {1}").unwrap();
        assert!(out.starts_with("#code-block(lang: \"kzdemo\", "), "{out}");
        assert!(
            out.contains("#code-line(mark: \"mark\")[#raw(lang: \"kzdemo\", \"a b\")]"),
            "{out}"
        );
        for meta in ["rust", "text", "", "diff lang=\"rust\""] {
            let out = kz.render_with_meta_typst("+ let x = 1;", meta).unwrap();
            assert!(!out.contains("#raw("), "{meta}: {out}");
        }
        let out = kz
            .render_with_meta_typst("+a b", "diff lang=\"kzdemo\"")
            .unwrap();
        assert!(out.contains("#raw(lang: \"kzdemo\", \"a b\")"), "{out}");

        let plain = test_engine()
            .render_with_meta_typst("a b", "kzdemo")
            .unwrap();
        assert!(plain.contains("#code-line[`a b`]"), "{plain}");
        let bad =
            Kazari::builder(irosashi::Highlighter::new().unwrap()).typst_unknown_languages("on");
        assert!(bad.is_err());
    }

    #[test]
    fn render_typst_uses_light_theme_only() {
        let kz = test_engine();
        let code = "fn main() { let s = \"x\"; }";
        let html = kz.render_with_meta(code, "rust").unwrap();
        let typ = kz.render_with_meta_typst(code, "rust").unwrap();
        for color in ["#d73a49", "#6f42c1", "#032f62"] {
            assert!(html.contains(&format!("--sl:{color}")), "{html}");
            assert!(typ.contains(&format!("fill: rgb(\"{color}\")")), "{typ}");
        }
        let dark_only = "#f97583";
        assert!(html.contains(&format!("--sd:{dark_only}")), "{html}");
        assert!(!typ.contains(dark_only), "{typ}");
    }

    #[test]
    fn render_typst_with_options() {
        let kz = test_engine();
        let out = kz
            .render_typst(
                "a",
                &Options {
                    lang: "text".into(),
                    title: "t".into(),
                    line_numbers: Some(true),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(out.contains("title: \"t\", "), "{out}");
        assert!(out.contains("#code-line(num: 1)[`a`]"), "{out}");
    }

    #[test]
    fn typst_preamble_defines_functions() {
        let p = crate::typst_preamble();
        assert!(p.contains("#let code-block("));
        assert!(p.contains("#let code-line("));
        assert!(p.contains("#let kz-marker-colors"));
    }

    #[test]
    fn locale_and_overrides_reach_the_buttons() {
        let hl = irosashi::Highlighter::new().unwrap();
        let mut overrides = HashMap::new();
        overrides.insert("copy.success".to_owned(), "Fait".to_owned());
        let kz = Kazari::builder(hl)
            .minify(false)
            .locale("fr-FR")
            .ui_strings(overrides)
            .build()
            .unwrap();
        assert_eq!(kz.ui_strings().copy_label, "Copier");
        let html = kz.render_with_meta("x", "text").unwrap();
        assert!(html.contains("aria-label=\"Copier\""), "{html}");
        assert!(html.contains("data-copied=\"Fait\""), "{html}");
        assert!(
            html.contains("data-enable=\"Activer le retour à la ligne\""),
            "{html}"
        );
        let term = kz.render_with_meta("ls", "bash").unwrap();
        assert!(
            term.contains("<span class=\"sr-only\">Fenêtre de terminal</span>"),
            "{term}"
        );
    }

    #[test]
    fn fullscreen_and_font_controls_default_on() {
        let kz = test_engine();
        let html = kz.render_with_meta("x", "rust").unwrap();
        let copy = html.find("kz-copy-btn").unwrap();
        let wrap = html.find("kz-wrap-btn").unwrap();
        let font = html.find("kz-font-controls").unwrap();
        let fs = html.find("kz-fs-btn").unwrap();
        assert!(wrap < font && font < fs && fs < copy, "{html}");
        assert!(html.contains("class=\"kz-font-dec\" aria-label=\"Decrease font size\""));
        assert!(html.contains("class=\"kz-font-inc\" aria-label=\"Increase font size\""));
        assert!(html.contains("class=\"kz-fs-btn\" aria-label=\"Fullscreen\" data-tooltip=\"Fullscreen\" aria-expanded=\"false\""));
        assert!(kz.css().contains("--kz-fs-font-scale: 1;"));
        assert!(kz.css().contains(".kz-fs-btn"));
        assert!(kz.js().contains("kz-fs-btn"));

        let hl = irosashi::Highlighter::new().unwrap();
        let off = Kazari::builder(hl)
            .minify(false)
            .fullscreen_button(false)
            .build()
            .unwrap();
        let html = off.render_with_meta("x", "rust").unwrap();
        assert!(!html.contains("kz-fs-btn") && !html.contains("kz-font-controls"));
        assert!(!off.css().contains("--kz-fs-font-scale"));
        assert!(!off.css().contains(".kz-fs-btn"));
        assert!(!off.js().contains("kz-fs-btn"));
    }

    #[test]
    fn theme_toggle_button_and_block_id() {
        let hl = irosashi::Highlighter::new().unwrap();
        let kz = Kazari::builder(hl)
            .minify(false)
            .themes("github-light", Some("github-dark"))
            .theme_toggle(true)
            .build()
            .unwrap();
        let html = kz.render_with_meta("x = 1", "python").unwrap();
        assert!(html.contains("data-kz-id=\""), "{html}");
        let again = kz.render_with_meta("x = 1", "python").unwrap();
        assert_eq!(html, again);
        assert!(html.contains("<button class=\"kz-theme-toggle-btn\" aria-pressed=\"false\" aria-label=\"Toggle theme\" data-tooltip=\"Toggle theme\" data-label=\"Toggle theme\" data-toggled=\"Toggle theme\" data-announcement=\"Theme toggled\" data-kz-dark-selector=\".dark\" data-kz-dark-mode=\"selector\">"), "{html}");
        let wrap = html.find("kz-wrap-btn").unwrap();
        let toggle = html.find("kz-theme-toggle-btn").unwrap();
        let font = html.find("kz-font-controls").unwrap();
        assert!(wrap < toggle && toggle < font);
        let css = kz.css();
        assert!(
            css.contains(".kazari-block[data-kz-theme=\"dark\"] { --kz-editor-bg: #24292e; "),
            "{css}"
        );
        assert!(
            css.contains(".kazari-block[data-kz-theme=\"light\"] { --kz-editor-bg: #fff; "),
            "{css}"
        );
        assert!(css.contains(".kazari-block[data-kz-theme] { --kz-terminal-bg: var(--kz-editor-bg); --kz-terminal-titlebar-bg: var(--kz-toolbar-bg); }"));
        assert!(css.contains(".kazari-block[data-kz-theme=\"dark\"] .kz-line span[style^=\"--\"] { color: var(--sd, inherit)"));
        assert!(css.contains(".kz-theme-toggle-btn"));
        assert!(kz.js().contains("kz-theme-toggle-btn"));

        let hl = irosashi::Highlighter::new().unwrap();
        let single = Kazari::builder(hl)
            .minify(false)
            .themes("github-light", None)
            .theme_toggle(true)
            .build()
            .unwrap();
        let html = single.render_with_meta("x = 1", "python").unwrap();
        assert!(!html.contains("data-kz-id"));
        assert!(!html.contains("kz-theme-toggle-btn"));
        assert!(!single.css().contains("[data-kz-theme=\"dark\"] {"));
        assert!(!single.css().contains(".kz-theme-toggle-btn"));
        assert!(!single.js().contains("kz-theme-toggle-btn"));

        let plain = test_engine().render_with_meta("x = 1", "python").unwrap();
        assert!(!plain.contains("data-kz-id"));
    }

    #[test]
    fn output_panel_splits_code_and_renders_in_every_frame() {
        let hl = irosashi::Highlighter::new().unwrap();
        let kz = Kazari::builder(hl)
            .minify(false)
            .output_panel(true)
            .build()
            .unwrap();
        let src = "print(1)\n---output---\n1\n<done>";
        let html = kz.render_with_meta(src, "python withOutput").unwrap();
        assert!(html.contains("data-lines=\"1\""), "{html}");
        assert!(html.contains("<div class=\"kz-output\"><div class=\"kz-output-header\"><button class=\"kz-output-toggle\" aria-expanded=\"true\">Output</button></div><pre class=\"kz-output-pre\" data-kz-scroll-label=\"Output, scrollable\">1\n&lt;done&gt;</pre></div>"), "{html}");
        assert!(
            html.contains("data-code=\"print(1)\""),
            "copy text excludes output: {html}"
        );
        assert!(kz.css().contains(".kz-output"));
        assert!(kz.js().contains("kz-output-toggle"));

        let collapsed = kz
            .render_with_meta(
                src,
                "python withOutput outputCollapsed outputLabel=\"Result\"",
            )
            .unwrap();
        assert!(collapsed.contains("<div class=\"kz-output kz-output-hidden\"><div class=\"kz-output-header\"><button class=\"kz-output-toggle\" aria-expanded=\"false\">Result</button>"), "{collapsed}");

        let none = kz
            .render_with_meta(src, "python withOutput frame=none")
            .unwrap();
        assert!(none.contains("kz-output-pre"), "{none}");
        let term = kz
            .render_with_meta("ls\n---output---\na b", "bash withOutput")
            .unwrap();
        assert!(
            term.contains("is-terminal") && term.contains("kz-output-pre"),
            "{term}"
        );

        let no_meta = kz.render_with_meta(src, "python").unwrap();
        assert!(!no_meta.contains("kz-output"));
        assert!(no_meta.contains("data-lines=\"4\""));

        let off = test_engine()
            .render_with_meta(src, "python withOutput")
            .unwrap();
        assert!(!off.contains("kz-output"));
        assert!(!test_engine().css().contains(".kz-output-toggle"));
    }

    #[test]
    fn output_separator_is_trimmed_exact_and_configurable() {
        let hl = irosashi::Highlighter::new().unwrap();
        let kz = Kazari::builder(hl)
            .minify(false)
            .output_panel(true)
            .output_separator("===")
            .build()
            .unwrap();
        let html = kz
            .render_with_meta(
                "a\n  ===  \nout\n---output---\nstill out",
                "text withOutput",
            )
            .unwrap();
        assert!(
            html.contains("scrollable\">out\n---output---\nstill out</pre>"),
            "{html}"
        );
        let html = kz
            .render_with_meta("a\n====\nb", "text withOutput")
            .unwrap();
        assert!(!html.contains("kz-output"), "{html}");
    }

    fn links_engine() -> Kazari {
        let hl = irosashi::Highlighter::new().unwrap();
        Kazari::builder(hl)
            .minify(false)
            .themes("github-light", None)
            .inline_links(true)
            .notation_comments(true)
            .build()
            .unwrap()
    }

    #[test]
    fn inline_links_render_anchors_and_clean_the_copy_text() {
        let kz = links_engine();
        let html = kz
            .render_with_meta("see @[the docs](https://x.y/d) here", "text")
            .unwrap();
        assert!(html.contains("<a class=\"kz-link\" href=\"https://x.y/d\" target=\"_blank\" rel=\"noopener noreferrer\">the docs<svg class=\"kz-link-icon\""), "{html}");
        assert!(!html.contains("@["), "{html}");
        assert!(html.contains("data-code=\"see the docs here\""), "{html}");
        assert!(kz.css().contains(".kz-link"));

        let off = test_engine()
            .render_with_meta("see @[the docs](https://x.y/d)", "text")
            .unwrap();
        assert!(off.contains("@[the docs](https://x.y/d)"), "{off}");
        assert!(!test_engine().css().contains(".kz-link"));
    }

    #[test]
    fn copy_text_of_a_diff_is_the_resulting_code() {
        let kz = test_engine();
        let html = kz
            .render_with_meta("+ added\n- removed\n context", "diff lang=\"go\"")
            .unwrap();
        assert!(html.contains("data-code=\"added\x7fcontext\""), "{html}");
        assert!(html.contains("removed"), "removed line still shown: {html}");

        let html = kz.render_with_meta("+ added\n- removed", "diff").unwrap();
        assert!(
            html.contains("data-code=\"+ added\x7f- removed\""),
            "a bare diff is a patch and copies verbatim: {html}"
        );

        let html = links_engine()
            .render_with_meta("a // [!code ++]\nb // [!code --]\nc", "javascript")
            .unwrap();
        assert!(html.contains("data-code=\"a\x7fc\""), "{html}");
        assert!(html.contains(">b<"), "removed line still shown: {html}");
    }

    #[test]
    fn inline_links_across_tokens_and_over_markers() {
        let kz = links_engine();
        let html = kz
            .render_with_meta("let @[x = 1](/one);", "javascript")
            .unwrap();
        let anchors = html.matches("<a class=\"kz-link\"").count();
        assert!(anchors >= 3, "one anchor per token under the link: {html}");
        assert_eq!(
            html.matches("kz-link-icon").count(),
            1,
            "icon only at the end: {html}"
        );

        let html = kz
            .render_with_meta("ab @[cd](/x) ef", "text \"b cd e\"")
            .unwrap();
        assert!(
            html.contains("<mark class=\"open-end\">b </mark>"),
            "{html}"
        );
        assert!(html.contains("<a class=\"kz-link\" href=\"/x\" target=\"_blank\" rel=\"noopener noreferrer\"><mark class=\"open-start open-end\">cd</mark><svg class=\"kz-link-icon\""), "{html}");
        assert!(
            html.contains("</a><mark class=\"open-start\"> e</mark>"),
            "{html}"
        );
    }

    #[test]
    fn inline_links_after_notation_and_diff_keep_offsets() {
        let kz = links_engine();
        let html = kz
            .render_with_meta(
                "// [!code ++]\nx @[y](/y) z // [!code highlight]",
                "javascript",
            )
            .unwrap();
        assert!(html.contains("data-lines=\"1\""), "{html}");
        assert!(
            html.contains("href=\"/y\" target=\"_blank\" rel=\"noopener noreferrer\">y<svg"),
            "{html}"
        );
        let html = kz
            .render_with_meta("+a @[b](/b) c", "diff lang=\"text\"")
            .unwrap();
        assert!(html.contains("rel=\"noopener noreferrer\">b<svg"), "{html}");
        assert!(html.contains(">a <a class=\"kz-link\""), "{html}");
    }

    #[test]
    fn inline_links_unsafe_scheme_stays_literal() {
        let kz = links_engine();
        let html = kz
            .render_with_meta("@[x](javascript:alert(1))", "text")
            .unwrap();
        assert!(!html.contains("<a "), "{html}");
        assert!(html.contains("@[x](javascript:alert(1))"), "{html}");
    }

    #[test]
    fn inline_links_in_typst_output() {
        let kz = links_engine();
        let typ = kz
            .render_with_meta_typst("see @[docs](https://x.y/d) now", "text")
            .unwrap();
        assert!(
            typ.contains("`see `#link(\"https://x.y/d\")[`docs`]` now`"),
            "{typ}"
        );
    }

    fn numbered(n: usize) -> String {
        (1..=n)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn collapsible_engine(cfg: CollapsibleConfig) -> Kazari {
        let hl = irosashi::Highlighter::new().unwrap();
        Kazari::builder(hl)
            .minify(false)
            .themes("github-light", None)
            .collapsible(cfg)
            .build()
            .unwrap()
    }

    #[test]
    fn threshold_collapse_markup() {
        let kz = collapsible_engine(CollapsibleConfig::default());
        let html = kz
            .render_with_meta(&numbered(20), "text showLineNumbers")
            .unwrap();
        assert!(
            html.starts_with(
                "<div class=\"kazari-block kz-collapsed kz-hover-buttons not-content\""
            ),
            "{html}"
        );
        assert!(html.contains("<button class=\"kz-collapse-toggle\" aria-expanded=\"false\" aria-label=\"Show 12 more lines\" data-tooltip=\"Show 12 more lines\" data-expand=\"Show 12 more lines\" data-collapse=\"Show less\">"), "{html}");
        assert!(
            html.contains("<div class=\"kz-collapse-content\"><pre"),
            "{html}"
        );
        assert!(html.contains("</pre><div class=\"kz-collapse-gradient\"></div></div><div class=\"kz-collapse-bar\"><button class=\"kz-collapse-btn\" aria-expanded=\"false\" data-expand=\"Show 12 more lines\" data-collapse=\"Show less\" data-expanded-msg=\"Code block expanded\" data-collapsed-msg=\"Code block collapsed\">Show 12 more lines</button></div><div class=\"kz-sr-announce\" aria-live=\"polite\"></div>"), "{html}");
        assert_eq!(html.matches("kz-line kz-hidden").count(), 12, "{html}");
        assert!(html.contains("<div class=\"kz-line kz-hidden\"><div class=\"kz-gutter\"><div class=\"kz-ln\" aria-hidden=\"true\">9</div></div><div class=\"kz-code\">line 9</div>"), "{html}");
        assert!(!html.contains("kz-gap"), "{html}");
        assert!(kz.js().contains("kz-collapse-btn"));
        assert!(kz.css().contains(".kz-collapse-bar") || kz.css().contains("kz-collapse"));

        let short = kz.render_with_meta(&numbered(15), "text").unwrap();
        assert!(
            !short.contains("kz-collapse") && !short.contains("kz-hidden"),
            "{short}"
        );
        let off = kz
            .render_with_meta(&numbered(20), "text nocollapse")
            .unwrap();
        assert!(!off.contains("kz-collapse"), "{off}");
        let forced = kz.render_with_meta(&numbered(3), "text collapse").unwrap();
        assert!(
            !forced.contains("kz-collapse") && !forced.contains("kz-hidden"),
            "everything fits the preview: {forced}"
        );

        let plain = test_engine()
            .render_with_meta(&numbered(40), "text")
            .unwrap();
        assert!(
            !plain.contains("kz-collapse") && !plain.contains("kz-hidden"),
            "{plain}"
        );
        assert!(!test_engine().js().contains("kz-collapse-btn"));
        assert!(
            test_engine().css().contains("kz-section"),
            "range CSS always ships"
        );
    }

    #[test]
    fn threshold_preview_segments_gap_and_badge() {
        let kz = collapsible_engine(CollapsibleConfig::default());
        let html = kz
            .render_with_meta(&numbered(30), "text ins={12} {20}")
            .unwrap();
        assert!(html.contains("<div class=\"kz-line kz-gap\"><div class=\"kz-code\"><span class=\"kz-gap-indicator\" aria-hidden=\"true\">⋮</span><span class=\"sr-only\">Lines hidden</span></div></div>"), "{html}");
        assert_eq!(html.matches("kz-gap\"").count(), 1, "{html}");
        assert!(
            html.contains("<div class=\"kz-line highlight ins\" data-kz-mark=\"Added\">"),
            "line 12 visible and marked: {html}"
        );
        assert!(
            html.contains(
                "<div class=\"kz-line kz-hidden highlight mark\" data-kz-mark=\"Highlighted\">"
            ),
            "line 20 hidden but marked: {html}"
        );
        assert!(
            html.contains(">Show 19 more lines (1 highlighted)</button>"),
            "{html}"
        );
        assert_eq!(
            html.matches("kz-line kz-hidden").count(),
            30 - 8 - 3,
            "{html}"
        );

        let expanded = collapsible_engine(CollapsibleConfig {
            default_collapsed: false,
            expand_button_text: "Plus".into(),
            collapse_button_text: "Moins".into(),
            ..Default::default()
        });
        let html = expanded.render_with_meta(&numbered(20), "text").unwrap();
        assert!(
            html.starts_with("<div class=\"kazari-block kz-hover-buttons not-content\""),
            "{html}"
        );
        assert!(html.contains("<button class=\"kz-collapse-toggle\" aria-expanded=\"true\" aria-label=\"Moins\" data-tooltip=\"Moins\" data-expand=\"Plus\" data-collapse=\"Moins\">"), "{html}");
        assert!(html.contains("data-expand=\"Plus\" data-collapse=\"Moins\" data-expanded-msg=\"Code block expanded\""), "{html}");
    }

    #[test]
    fn labeled_markers_disable_threshold_unless_forced() {
        let kz = collapsible_engine(CollapsibleConfig::default());
        let html = kz
            .render_with_meta(&numbered(20), "text {\"API\":3}")
            .unwrap();
        assert!(!html.contains("kz-collapse"), "{html}");
        let html = kz
            .render_with_meta(&numbered(20), "text {\"API\":3} collapse")
            .unwrap();
        assert!(html.contains("kz-collapse-bar"), "{html}");
    }

    #[test]
    fn range_collapse_works_without_config() {
        let kz = test_engine();
        let code = "a\n  b\n  c\nd\ne";
        let html = kz
            .render_with_meta(code, "text collapse={2-3} showLineNumbers")
            .unwrap();
        assert!(html.contains("<details class=\"kz-section\"><summary><div class=\"kz-line\"><div class=\"kz-gutter\"><div class=\"kz-ln\"></div></div><div class=\"kz-code\"><span class=\"expand\" aria-hidden=\"true\"></span><span class=\"collapse\" aria-hidden=\"true\"></span><span class=\"text\">2 collapsed lines</span></div></div></summary>"), "{html}");
        let details_start = html.find("<details class=\"kz-section\">").unwrap();
        let details_end = html.find("</details>").unwrap();
        let inner = &html[details_start..details_end];
        assert_eq!(
            inner.matches("<div class=\"kz-line\">").count(),
            3,
            "summary + two lines: {inner}"
        );
        assert!(
            !html.contains("--kz-indent"),
            "no indent without a config: {html}"
        );
        assert!(!html.contains("kz-collapse-bar"));

        let kz = collapsible_engine(CollapsibleConfig::default());
        let html = kz.render_with_meta(code, "text collapse={2-3}").unwrap();
        assert!(
            html.contains(
                "<div class=\"kz-code\" style=\"--kz-indent:2ch\"><span class=\"expand\""
            ),
            "{html}"
        );
    }

    #[test]
    fn range_collapse_styles() {
        let kz = test_engine();
        let code = "a\nb\nc\nd";
        let html = kz
            .render_with_meta(code, "text collapse={2-3} collapseStyle=collapsible-start")
            .unwrap();
        assert!(
            html.contains("<div class=\"kz-section collapsible-start\"><details><summary>"),
            "{html}"
        );
        assert!(
            html.contains("</details><div class=\"content-lines\"><div class=\"kz-line\">"),
            "{html}"
        );
        assert!(html.contains("</div></div></div></div>"), "{html}");

        let html = kz
            .render_with_meta(code, "text collapse={3-4} collapseStyle=collapsible-auto")
            .unwrap();
        assert!(
            html.contains("kz-section collapsible-end"),
            "reaches the last line: {html}"
        );
        let html = kz
            .render_with_meta(code, "text collapse={2-3} collapseStyle=collapsible-auto")
            .unwrap();
        assert!(html.contains("kz-section collapsible-start"), "{html}");

        let html = kz
            .render_with_meta(code, "text collapse={9-12} collapse={3-1}")
            .unwrap();
        assert!(
            !html.contains("kz-section"),
            "invalid ranges dropped: {html}"
        );
        let one = kz.render_with_meta(code, "text collapse={2}").unwrap();
        assert!(
            one.contains("<span class=\"text\">1 collapsed line</span>"),
            "{one}"
        );
    }

    #[test]
    fn range_collapse_via_options() {
        let kz = test_engine();
        let html = kz
            .render(
                "a\nb\nc",
                &Options {
                    lang: "text".into(),
                    collapse: Some(CollapseSpec {
                        ranges: vec![LineRange::new(2, 3)],
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(html.contains("<details class=\"kz-section\">"), "{html}");
    }

    #[test]
    fn collapsible_theme_vars_and_toggle_gradient() {
        let kz = collapsible_engine(CollapsibleConfig::default());
        let css = kz.css();
        assert!(css.contains("--kz-collapse-btn-border:"), "{css}");
        assert!(css.contains("--kz-collapse-gradient-end: var(--kz-editor-bg);"));
        let plain = test_engine().css();
        assert!(
            plain.contains("--kz-collapse-closed-bg:"),
            "static collapse vars always present"
        );
        assert!(!plain.contains("--kz-collapse-btn-border:"), "{plain}");

        let hl = irosashi::Highlighter::new().unwrap();
        let both = Kazari::builder(hl)
            .minify(false)
            .themes("github-light", Some("github-dark"))
            .theme_toggle(true)
            .collapsible(CollapsibleConfig::default())
            .build()
            .unwrap();
        let css = both.css();
        assert!(css.contains("--kz-collapse-btn-icon: url("), "{css}");
        assert!(
            css.contains("--kz-collapse-gradient-end: var(--kz-editor-bg); }"),
            "{css}"
        );
    }

    #[test]
    fn file_icons_and_resolver() {
        let hl = irosashi::Highlighter::new().unwrap();
        let kz = Kazari::builder(hl)
            .minify(false)
            .file_icons(true)
            .build()
            .unwrap();
        let html = kz.render_with_meta("x", "rust title=\"app.rs\"").unwrap();
        assert!(html.contains("<span class=\"kz-file-icon\" data-ext=\"rs\"></span><span class=\"kz-title\">app.rs</span>"), "{html}");
        assert!(kz.css().contains("--kz-file-icon-size: 1rem;"));
        assert!(kz.css().contains(".kz-file-icon"));
        let no_ext = kz.render_with_meta("x", "rust title=\"Makefile\"").unwrap();
        assert!(!no_ext.contains("kz-file-icon"), "{no_ext}");
        let no_title = kz.render_with_meta("x", "rust").unwrap();
        assert!(!no_title.contains("kz-file-icon"), "{no_title}");

        let hl = irosashi::Highlighter::new().unwrap();
        let custom = Kazari::builder(hl)
            .minify(false)
            .file_icon_resolver(|ext| format!("<i class=\"icon-{ext}\"></i>"))
            .build()
            .unwrap();
        let html = custom
            .render_with_meta("x", "go title=\"main.go\"")
            .unwrap();
        assert!(
            html.contains("<i class=\"icon-go\"></i><span class=\"kz-title\">main.go</span>"),
            "{html}"
        );

        let hl = irosashi::Highlighter::new().unwrap();
        let off = Kazari::builder(hl).minify(false).build().unwrap();
        let html = off.render_with_meta("x", "rust title=\"app.rs\"").unwrap();
        assert!(!html.contains("kz-file-icon"), "{html}");
        assert!(!off.css().contains("--kz-file-icon-size"));
        assert!(!off.css().contains(".kz-file-icon"));
    }

    #[test]
    fn lang_icon_modes() {
        let plain = test_engine().render_with_meta("x", "javascript").unwrap();
        assert!(plain.contains("<span class=\"kz-lang\">JavaScript</span>"));
        assert!(!plain.contains("kz-lang-icon"));
        assert!(!test_engine().css().contains("--kz-lang-icon-size"));

        let hl = irosashi::Highlighter::new().unwrap();
        let both = Kazari::builder(hl)
            .minify(false)
            .lang_icon_mode(LangIconMode::IconAndText)
            .build()
            .unwrap();
        let html = both.render_with_meta("x", "javascript").unwrap();
        assert!(html.contains("<span class=\"kz-lang-icon\" data-lang=\"javascript\"></span><span class=\"kz-lang\">JavaScript</span>"), "{html}");
        assert!(both.css().contains("--kz-lang-icon-size: 1.25rem;"));
        assert!(both.css().contains(".kz-lang-icon"));

        let hl = irosashi::Highlighter::new().unwrap();
        let icon = Kazari::builder(hl)
            .minify(false)
            .lang_icon_mode(LangIconMode::IconOnly)
            .build()
            .unwrap();
        let html = icon.render_with_meta("x", "javascript").unwrap();
        assert!(
            html.contains("<span class=\"kz-lang-icon\" data-lang=\"javascript\"></span></div>"),
            "{html}"
        );
        assert!(!html.contains("<span class=\"kz-lang\">"), "{html}");
    }

    #[test]
    fn css_builder_options() {
        let hl = irosashi::Highlighter::new().unwrap();
        let mut plain = BTreeMap::new();
        plain.insert("--kz-radius".to_owned(), "0".to_owned());
        let mut themed = BTreeMap::new();
        themed.insert(
            "--kz-editor-bg".to_owned(),
            ("#fafafa".to_owned(), "#101010".to_owned()),
        );
        let kz = Kazari::builder(hl)
            .minify(false)
            .cascade_layer("")
            .theme_css_root("[data-docs]")
            .style_overrides(plain)
            .themed_style_overrides(themed)
            .build()
            .unwrap();
        let css = kz.css();
        assert!(!css.contains("@layer"));
        assert!(css.starts_with("[data-docs] {\n"), "{}", &css[..40]);
        assert!(css.contains("[data-docs].dark {\n"));
        assert!(css.contains("  --kz-radius: 0;\n"));
        assert!(css.contains("  --kz-editor-bg: #fafafa;\n"));
        assert!(css.contains("  --kz-editor-bg: #101010;\n"));
    }

    #[test]
    fn builder_config_file() {
        let yaml = r#"
themes:
  light: github-light
  dark: github-dark
copyButton: false
tabWidth: 4
"#;
        let hl = irosashi::Highlighter::new().unwrap();
        let kz = Kazari::builder(hl)
            .minify(false)
            .config_file(yaml)
            .unwrap()
            .build()
            .unwrap();
        assert!(!kz.config().copy_button);
        assert_eq!(kz.config().tab_width, 4);
        let html = kz.render_with_meta("let x = 1;", "javascript").unwrap();
        assert!(html.contains("kazari-block"));
    }

    #[test]
    fn labeled_line_uses_its_own_background_for_contrast() {
        let kz = contrast_engine(None);
        for mt in [
            MarkerType::Mark,
            MarkerType::Ins,
            MarkerType::Del,
            MarkerType::Error,
            MarkerType::Warning,
        ] {
            let options = Options {
                lang: "javascript".into(),
                line_markers: vec![crate::types::LineMarker {
                    marker_type: mt,
                    lines: vec![crate::types::LineRange { start: 1, end: 2 }],
                    label: "L".into(),
                }],
                ..Default::default()
            };
            let html = kz.render("// note\n// note", &options).unwrap();
            let lines: Vec<&str> = html.split("<div class=\"kz-line").skip(1).collect();
            let bgs = crate::config::compute_marker_bgs("#ffffff");
            for (line, labeled) in [(lines[0], true), (lines[1], false)] {
                // The most common color sits on the code element instead of each token.
                let own = if line.contains("--sl:") {
                    first_style_var(line, "--sl:")
                } else {
                    first_style_var(&html, "--kz-fg-light:")
                };
                let bg = bgs.bg(mt, labeled).unwrap();
                let ratio = color::contrast_ratio(&own, bg);
                assert!(ratio >= 5.5, "{mt:?} labeled {labeled}: {ratio}");
            }
        }
    }

    #[test]
    fn scroll_label_names_the_code_and_the_output() {
        let kz = Kazari::builder(irosashi::Highlighter::new().unwrap())
            .output_panel(true)
            .build()
            .unwrap();
        let code = "x\n---output---\ndone";
        for (meta, want) in [
            ("go withOutput title=\"main.go\"", "main.go, scrollable"),
            ("go withOutput", "Go, scrollable"),
            ("text withOutput", "Text, scrollable"),
        ] {
            let html = kz.render_with_meta(code, meta).unwrap();
            assert!(
                html.contains(&format!("data-kz-scroll-label=\"{want}\">")),
                "{want}: {html}"
            );
            assert!(html.contains(
                "<pre class=\"kz-output-pre\" data-kz-scroll-label=\"Output, scrollable\">"
            ));
            assert!(
                !html.contains("tabindex"),
                "only the script adds a tab stop"
            );
        }
    }

    #[test]
    fn min_contrast_leaves_typst_output_alone() {
        let typst = |ratio| {
            Kazari::builder(irosashi::Highlighter::new().unwrap())
                .themes("github-light", None)
                .min_contrast(ratio)
                .build()
                .unwrap()
                .render_with_meta_typst(
                    "// note\nlet x = 1;\nlet y = 2;",
                    "javascript showLineNumbers {1} ins={\"New\":2} del={3}",
                )
                .unwrap()
        };
        assert_eq!(typst(0.0), typst(5.5));
    }
}
