use std::collections::{BTreeMap, HashMap};

use crate::render::merge::{merge_same_metadata, merge_whitespace};
use crate::render::style::{Props, join_props, slot_props, sort_props, var_name};
use crate::render::transformer::{SpanContext, Transformer};
use crate::render::{Node, Renderer, StyleClassMap};
use crate::scope::ScopeListId;
use crate::token::{LineRange, ThemedToken, TokenStyle, TokensResult, in_ranges};

/// Which characters are escaped and how.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Escape {
    /// Named entities: `& < >` in text, `& "` in attributes.
    #[default]
    Named,
    /// Hexadecimal entities as `hast-util-to-html` emits them: `< &` in text and
    /// `\0 " & ' \`` in attributes.
    Hex,
}

/// The output conventions. Both dialects share the tree shape and differ in class
/// names, declaration order, escaping and multi-theme variables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Dialect {
    #[default]
    Iro,
    /// Byte-identical to Shiki's `codeToHtml`.
    Shiki,
}

/// Which theme provides the inline colors in multi-theme output.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum DefaultColor {
    /// The first theme in emission order: the first key of `theme_order`, or the
    /// lexicographically first key when that is empty.
    #[default]
    First,
    Key(String),
    /// Every theme is emitted as variables only; nothing is inline.
    Off,
    /// Uses the CSS `light-dark()` function: `color: light-dark(#light, #dark)`.
    /// Requires exactly two theme slots with keys `light` and `dark`. Font-style
    /// properties stay as CSS variables because `light-dark()` only wraps color values.
    LightDark,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HtmlOptions {
    pub dialect: Dialect,
    pub escape: Escape,
    /// The first class on `pre`; also used for `{prefix}-themes`.
    pub class_prefix: String,
    /// Prefix of multi-theme CSS variables, including the leading dashes.
    pub var_prefix: String,
    pub pre_class: Option<String>,
    pub code_class: Option<String>,
    pub pre_attrs: BTreeMap<String, String>,
    pub code_attrs: BTreeMap<String, String>,
    pub tabindex: Option<String>,
    pub default_color: DefaultColor,
    /// Theme keys in the order they are emitted. Keys not listed follow in sorted
    /// order; a listed key that names no theme is ignored. Empty means sorted keys.
    /// `DefaultColor::Key` still moves its theme to the front. Shiki emits themes in
    /// the order its caller wrote them, so the Shiki dialect needs this to match when
    /// that order is not the sorted one.
    pub theme_order: Vec<String>,
    /// Merge adjacent tokens whose color, font style and standard token type agree
    /// in every theme, as vscode-textmate's binary tokenization does. The token type
    /// comes from scope names, so the result needs `include_scopes`;
    /// `Highlighter::code_to_html` sets it.
    pub merge_same_metadata: bool,
    /// Fold whitespace-only tokens into the token that follows them.
    pub merge_whitespace: bool,
    /// Use the multi-theme form even for a single theme slot; `None` uses it only
    /// when the result has more than one slot.
    pub multi_theme: Option<bool>,
    /// One-based inclusive line ranges that get the `highlighted` class.
    pub highlight_lines: Vec<LineRange>,
    /// Lines that get `focused`; when non-empty every other line gets `dimmed` and
    /// `pre` gets `has-focused`.
    pub focus_lines: Vec<LineRange>,
    /// Lines that get `diff add`.
    pub inserted_lines: Vec<LineRange>,
    /// Lines that get `diff remove`.
    pub deleted_lines: Vec<LineRange>,
}

impl Default for HtmlOptions {
    fn default() -> Self {
        Self {
            dialect: Dialect::Iro,
            escape: Escape::Named,
            class_prefix: "iro".to_owned(),
            var_prefix: "--iro-".to_owned(),
            pre_class: None,
            code_class: None,
            pre_attrs: BTreeMap::new(),
            code_attrs: BTreeMap::new(),
            tabindex: Some("0".to_owned()),
            default_color: DefaultColor::First,
            theme_order: Vec::new(),
            merge_same_metadata: false,
            merge_whitespace: false,
            multi_theme: None,
            highlight_lines: Vec::new(),
            focus_lines: Vec::new(),
            inserted_lines: Vec::new(),
            deleted_lines: Vec::new(),
        }
    }
}

impl HtmlOptions {
    /// Shiki's `codeToHtml` defaults: `shiki` classes, `--shiki-` variables, the
    /// `light` key as default color, whitespace merging on.
    pub fn shiki() -> Self {
        Self {
            dialect: Dialect::Shiki,
            escape: Escape::Hex,
            class_prefix: "shiki".to_owned(),
            var_prefix: "--shiki-".to_owned(),
            default_color: DefaultColor::Key("light".to_owned()),
            merge_same_metadata: true,
            merge_whitespace: true,
            ..Self::default()
        }
    }
}

/// The batteries-included HTML shape: `pre > code > span.line > span[style]`.
#[derive(Default)]
pub struct HtmlRenderer<'m> {
    class_map: Option<&'m mut StyleClassMap>,
    transformers: Vec<Box<dyn Transformer>>,
}

impl std::fmt::Debug for HtmlRenderer<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HtmlRenderer")
            .field("class_map", &self.class_map)
            .field(
                "transformers",
                &self
                    .transformers
                    .iter()
                    .map(|t| t.name())
                    .collect::<Vec<_>>(),
            )
            .finish()
    }
}

impl<'m> HtmlRenderer<'m> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Emits hashed classes instead of `style` attributes, collecting the rules in `map`.
    pub fn with_class_map(map: &'m mut StyleClassMap) -> Self {
        Self {
            class_map: Some(map),
            transformers: Vec::new(),
        }
    }

    /// Replaces the transformer list; hooks run in list order.
    pub fn with_transformers(mut self, transformers: Vec<Box<dyn Transformer>>) -> Self {
        self.transformers = transformers;
        self
    }

    pub fn push_transformer(&mut self, transformer: impl Transformer + 'static) {
        self.transformers.push(Box::new(transformer));
    }

    pub fn transformers(&self) -> &[Box<dyn Transformer>] {
        &self.transformers
    }

    /// Runs every transformer's `preprocess`, each seeing the previous one's output.
    /// `None` when no transformer changed the code.
    pub fn preprocess(&mut self, code: &str) -> Option<String> {
        let mut current: Option<String> = None;
        for transformer in &mut self.transformers {
            if let Some(next) = transformer.preprocess(current.as_deref().unwrap_or(code)) {
                current = Some(next);
            }
        }
        current
    }

    /// Runs every transformer's `tokens` hook in order.
    pub fn transform_tokens(&mut self, result: &mut TokensResult) {
        for transformer in &mut self.transformers {
            transformer.tokens(result);
        }
    }

    /// Runs every transformer's `postprocess`, each seeing the previous one's output.
    pub fn postprocess(&mut self, html: String) -> String {
        let mut html = html;
        for transformer in &mut self.transformers {
            if let Some(next) = transformer.postprocess(&html) {
                html = next;
            }
        }
        html
    }

    pub fn tree(&mut self, result: &TokensResult, options: &HtmlOptions) -> Node {
        let ctx = Ctx::new(result, options);
        let mut memo = StyleMemo::default();
        let mut code = code_node(options);
        let mut line_class = String::new();
        for_each_line(&ctx, |index, text, tokens| {
            if index > 0 {
                code.push_child(Node::text("\n"));
            }
            let line_num = index + 1;
            line_classes(options, line_num, &mut line_class);
            let mut line = Node::element("span").attr("class", &line_class);
            for token in tokens {
                let style = memo.get(&ctx, &mut self.class_map, token);
                let token_text = token.text(text);
                let mut node = Node::element("span");
                if let Some((name, value)) = &style.attr {
                    node.set_attr(name, value);
                }
                node.push_child(Node::text(token_text));
                if !self.transformers.is_empty() {
                    let span_ctx = SpanContext {
                        line: line_num,
                        col: token.start,
                        text: token_text,
                        token,
                    };
                    for transformer in &mut self.transformers {
                        transformer.span(&mut node, &mut line, &span_ctx);
                    }
                }
                line.push_child(node);
            }
            for transformer in &mut self.transformers {
                transformer.line(&mut line, line_num);
            }
            code.push_child(line);
        });
        for transformer in &mut self.transformers {
            transformer.code(&mut code);
        }

        let mut pre = self.pre_node(&ctx);
        pre.push_child(code);
        for transformer in &mut self.transformers {
            transformer.pre(&mut pre);
        }
        for transformer in &mut self.transformers {
            transformer.root(&mut pre);
        }
        pre
    }

    /// Writes the same markup as serializing `tree`, without building the tree.
    /// Only valid without transformers, whose hooks need the nodes.
    fn stream(&mut self, result: &TokensResult, options: &HtmlOptions) -> String {
        let escape = options.escape;
        let ctx = Ctx::new(result, options);
        let mut out = String::with_capacity(result.source.len() * 8 + 256);
        let pre = self.pre_node(&ctx);
        write_open(&mut out, &pre, escape);
        write_open(&mut out, &code_node(options), escape);
        let mut memo = StyleMemo::default();
        let mut line_class = String::new();
        for_each_line(&ctx, |index, text, tokens| {
            if index > 0 {
                out.push('\n');
            }
            line_classes(options, index + 1, &mut line_class);
            out.push_str("<span class=\"");
            escape_attr(&mut out, &line_class, escape);
            out.push_str("\">");
            for token in tokens {
                out.push_str(&memo.get(&ctx, &mut self.class_map, token).open);
                escape_text(&mut out, token.text(text), escape);
                out.push_str("</span>");
            }
            out.push_str("</span>");
        });
        out.push_str("</code></pre>");
        out
    }

    /// The `pre` element with its attributes and no children.
    fn pre_node(&mut self, ctx: &Ctx) -> Node {
        let options = ctx.options;
        let pre_props = ctx.pre_props();
        let mut classes = ctx.pre_classes();
        let mut pre = Node::element("pre");
        let mut style = None;
        if let Some(map) = &mut self.class_map {
            if !pre_props.is_empty() {
                classes.push(map.get(&pre_props).to_owned());
            }
        } else if !pre_props.is_empty() {
            style = Some(join_props(&pre_props));
        }
        if !options.focus_lines.is_empty() {
            classes.push("has-focused".to_owned());
        }
        if let Some(class) = &options.pre_class {
            classes.push(class.clone());
        }
        pre = pre.attr("class", &classes.join(" "));
        if let Some(style) = style {
            pre = pre.attr("style", &style);
        }
        match options.dialect {
            Dialect::Iro => {
                let mut attrs = BTreeMap::new();
                if let Some(tabindex) = &options.tabindex {
                    attrs.insert("tabindex".to_owned(), tabindex.clone());
                }
                attrs.extend(options.pre_attrs.clone());
                for (key, value) in &attrs {
                    pre = pre.attr(key, value);
                }
            }
            Dialect::Shiki => {
                if let Some(tabindex) = &options.tabindex {
                    pre = pre.attr("tabindex", tabindex);
                }
                for (key, value) in &options.pre_attrs {
                    pre = pre.attr(key, value);
                }
            }
        }
        pre
    }
}

impl Renderer for HtmlRenderer<'_> {
    type Options = HtmlOptions;
    type Output = String;

    fn render(&mut self, result: &TokensResult, options: &HtmlOptions) -> String {
        if self.transformers.is_empty() {
            return self.stream(result, options);
        }
        let mut out = String::new();
        write_node(&mut out, &self.tree(result, options), options.escape);
        out
    }
}

/// The `code` element with its attributes and no children.
fn code_node(options: &HtmlOptions) -> Node {
    let mut code = Node::element("code");
    if let Some(class) = &options.code_class {
        code = code.attr("class", class);
    }
    for (key, value) in &options.code_attrs {
        code = code.attr(key, value);
    }
    code
}

/// Fills `out` with the class list of line `line_num` (one-based), without repeats.
fn line_classes(options: &HtmlOptions, line_num: usize, out: &mut String) {
    out.clear();
    out.push_str("line");
    let mut push = |class: &str| {
        if !out.split(' ').any(|c| c == class) {
            out.push(' ');
            out.push_str(class);
        }
    };
    if in_ranges(&options.highlight_lines, line_num) {
        push("highlighted");
    }
    if !options.focus_lines.is_empty() {
        push(if in_ranges(&options.focus_lines, line_num) {
            "focused"
        } else {
            "dimmed"
        });
    }
    if in_ranges(&options.inserted_lines, line_num) {
        push("diff");
        push("add");
    }
    if in_ranges(&options.deleted_lines, line_num) {
        push("diff");
        push("remove");
    }
}

/// Calls `f` with each line's index, text and tokens after the merges the options ask
/// for. Shiki renders an empty result as one empty line.
fn for_each_line(ctx: &Ctx, mut f: impl FnMut(usize, &str, &[ThemedToken])) {
    let (result, options) = (ctx.result, ctx.options);
    let mut types = HashMap::new();
    let empty_token = [ThemedToken {
        start: 0,
        end: 0,
        style: TokenStyle::default(),
        scopes: ScopeListId::EMPTY,
    }];
    let mut emit = |index: usize, text: &str, tokens: &[ThemedToken]| {
        if ctx.bare_plain() {
            // Shiki's plain text is one token per line, the empty line included.
            f(
                index,
                text,
                if tokens.is_empty() {
                    &empty_token
                } else {
                    tokens
                },
            );
            return;
        }
        let by_metadata;
        let tokens: &[ThemedToken] = if options.merge_same_metadata {
            by_metadata = merge_same_metadata(result, tokens, &ctx.order, &mut types);
            &by_metadata
        } else {
            tokens
        };
        let by_whitespace;
        let tokens: &[ThemedToken] = if options.merge_whitespace {
            by_whitespace = merge_whitespace(text, tokens, !ctx.multi);
            &by_whitespace
        } else {
            tokens
        };
        f(index, text, tokens);
    };
    if result.lines.is_empty() && options.dialect == Dialect::Shiki {
        emit(0, "", &[]);
    } else {
        for (index, line) in result.lines.iter().enumerate() {
            emit(index, result.line_text(line), &line.tokens);
        }
    }
}

/// A token span's style attribute and its serialized opening tag.
struct SpanStyle {
    attr: Option<(&'static str, String)>,
    open: String,
}

/// Token styles computed once per distinct style within one render. The declarations
/// depend only on the token's style in each slot, which is a function of its inline
/// style and its scope list. Many scope lists share one style, so a miss on the scope
/// list is looked up again by the styles themselves.
#[derive(Default)]
struct StyleMemo {
    by_token: HashMap<(TokenStyle, ScopeListId), usize>,
    by_styles: HashMap<Vec<TokenStyle>, usize>,
    entries: Vec<SpanStyle>,
}

impl StyleMemo {
    fn get(
        &mut self,
        ctx: &Ctx,
        class_map: &mut Option<&mut StyleClassMap>,
        token: &ThemedToken,
    ) -> &SpanStyle {
        let slots = ctx.result.themes.len();
        let scopes = if slots > 1 {
            token.scopes
        } else {
            ScopeListId(0)
        };
        if let Some(&index) = self.by_token.get(&(token.style, scopes)) {
            return &self.entries[index];
        }
        let styles: Vec<TokenStyle> = (0..slots)
            .map(|slot| ctx.result.style_in(token, slot))
            .collect();
        let next = self.entries.len();
        let index = *self.by_styles.entry(styles).or_insert(next);
        if index == next {
            let props = ctx.token_props(token);
            let attr = (!props.is_empty()).then(|| match class_map {
                Some(map) => ("class", map.get(&props).to_owned()),
                None => ("style", join_props(&props)),
            });
            let mut open = String::from("<span");
            if let Some((name, value)) = &attr {
                write_attr(&mut open, name, value, ctx.options.escape);
            }
            open.push('>');
            self.entries.push(SpanStyle { attr, open });
        }
        self.by_token.insert((token.style, scopes), index);
        &self.entries[index]
    }
}

/// Theme slots in emission order: `theme_order` first, then the slots it does not
/// name, then the default color's slot moved to the front. `LightDark` does not
/// reorder: the `light-dark()` function itself picks values by key.
fn variant_order(result: &TokensResult, options: &HtmlOptions) -> Vec<usize> {
    let mut order: Vec<usize> = Vec::with_capacity(result.themes.len());
    for key in &options.theme_order {
        if let Some(slot) = result.themes.iter().position(|slot| &slot.key == key)
            && !order.contains(&slot)
        {
            order.push(slot);
        }
    }
    for slot in 0..result.themes.len() {
        if !order.contains(&slot) {
            order.push(slot);
        }
    }
    if let DefaultColor::Key(key) = &options.default_color
        && let Some(pos) = order
            .iter()
            .position(|&slot| &result.themes[slot].key == key)
    {
        let slot = order.remove(pos);
        order.insert(0, slot);
    }
    order
}

struct Ctx<'a> {
    result: &'a TokensResult,
    options: &'a HtmlOptions,
    multi: bool,
    order: Vec<usize>,
    emit_default: bool,
    light_dark: bool,
    light_slot: Option<usize>,
    dark_slot: Option<usize>,
}

fn light_dark_value(light: &str, dark: &str) -> String {
    format!("light-dark({light}, {dark})")
}

const COLOR_KEYS: [&str; 2] = ["color", "background-color"];

impl<'a> Ctx<'a> {
    fn new(result: &'a TokensResult, options: &'a HtmlOptions) -> Self {
        let light_dark = options.default_color == DefaultColor::LightDark;
        let slot_of = |key: &str| {
            light_dark
                .then(|| result.themes.iter().position(|s| s.key == key))
                .flatten()
        };
        Self {
            result,
            options,
            multi: options.multi_theme.unwrap_or(result.themes.len() > 1),
            order: variant_order(result, options),
            emit_default: options.default_color != DefaultColor::Off,
            light_dark,
            light_slot: slot_of("light"),
            dark_slot: slot_of("dark"),
        }
    }

    fn key(&self, slot: usize) -> &str {
        &self.result.themes[slot].key
    }

    fn var(&self, slot: usize, prop: &str) -> String {
        var_name(&self.options.var_prefix, self.key(slot), prop)
    }

    /// Shiki gives plain text one span per line and no style.
    fn bare_plain(&self) -> bool {
        self.result.plain && self.options.dialect == Dialect::Shiki
    }

    fn token_props(&self, token: &ThemedToken) -> Props {
        let dialect = self.options.dialect;
        if self.bare_plain() {
            return Props::new();
        }
        if !self.multi {
            let mut props = slot_props(self.result, token, 0, dialect);
            if dialect == Dialect::Iro {
                sort_props(&mut props);
            }
            return props;
        }
        match dialect {
            Dialect::Iro => {
                let mut props = Props::new();
                if self.light_dark
                    && let (Some(ls), Some(ds)) = (self.light_slot, self.dark_slot)
                {
                    let light = slot_props(self.result, token, ls, dialect);
                    let dark = slot_props(self.result, token, ds, dialect);
                    for key in COLOR_KEYS {
                        let l = light
                            .iter()
                            .find(|(k, _)| k == key)
                            .map(|(_, v)| v.as_str());
                        let d = dark.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
                        if let (Some(l), Some(d)) = (l, d) {
                            props.push((key.to_owned(), light_dark_value(l, d)));
                        } else if let Some(v) = l.or(d) {
                            props.push((key.to_owned(), v.to_owned()));
                        }
                    }
                    for (prop, value) in &dark {
                        if !COLOR_KEYS.contains(&prop.as_str()) {
                            props.push((self.var(ds, prop), value.clone()));
                        }
                    }
                    for (prop, value) in &light {
                        if !COLOR_KEYS.contains(&prop.as_str()) {
                            props.push((self.var(ls, prop), value.clone()));
                        }
                    }
                } else {
                    for (i, &slot) in self.order.iter().enumerate() {
                        let slot_props = slot_props(self.result, token, slot, dialect);
                        if i == 0 {
                            if self.emit_default {
                                props.extend(slot_props);
                            }
                        } else {
                            for (prop, value) in slot_props {
                                props.push((self.var(slot, &prop), value));
                            }
                        }
                    }
                }
                sort_props(&mut props);
                props
            }
            Dialect::Shiki => {
                let styles: Vec<Props> = self
                    .order
                    .iter()
                    .map(|&slot| slot_props(self.result, token, slot, dialect))
                    .collect();
                let mut keys: Vec<&str> = Vec::new();
                for style in &styles {
                    for (key, _) in style {
                        if !keys.contains(&key.as_str()) {
                            keys.push(key);
                        }
                    }
                }
                let mut props = Props::new();
                if self.light_dark
                    && let (Some(ls), Some(ds)) = (self.light_slot, self.dark_slot)
                {
                    let ls_idx = self.order.iter().position(|&s| s == ls);
                    let ds_idx = self.order.iter().position(|&s| s == ds);
                    for &key in &keys {
                        let l = ls_idx.and_then(|i| {
                            styles[i]
                                .iter()
                                .find(|(k, _)| k == key)
                                .map(|(_, v)| v.as_str())
                        });
                        let d = ds_idx.and_then(|i| {
                            styles[i]
                                .iter()
                                .find(|(k, _)| k == key)
                                .map(|(_, v)| v.as_str())
                        });
                        if COLOR_KEYS.contains(&key) {
                            let lv = l.unwrap_or("inherit");
                            let dv = d.unwrap_or("inherit");
                            props.push((key.to_owned(), light_dark_value(lv, dv)));
                        }
                        for (i, style) in styles.iter().enumerate() {
                            let value = style
                                .iter()
                                .find(|(k, _)| k == key)
                                .map_or("inherit", |(_, v)| v.as_str());
                            props.push((self.var(self.order[i], key), value.to_owned()));
                        }
                    }
                } else {
                    for (i, style) in styles.iter().enumerate() {
                        for &key in &keys {
                            let value = style
                                .iter()
                                .find(|(k, _)| k == key)
                                .map_or("inherit", |(_, v)| v.as_str());
                            if i == 0
                                && self.emit_default
                                && (key == "color" || key == "background-color")
                            {
                                props.push((key.to_owned(), value.to_owned()));
                            } else {
                                props.push((self.var(self.order[i], key), value.to_owned()));
                            }
                        }
                    }
                }
                props
            }
        }
    }

    fn pre_props(&self) -> Props {
        let result = self.result;
        if !self.multi {
            return vec![
                ("background-color".to_owned(), result.bg().to_owned()),
                ("color".to_owned(), result.fg().to_owned()),
            ];
        }
        let mut props = Props::new();
        if self.light_dark
            && let (Some(light), Some(dark)) = (self.light_slot, self.dark_slot)
        {
            match self.options.dialect {
                Dialect::Iro => {
                    props.push((
                        "background-color".to_owned(),
                        light_dark_value(result.bg_of(light), result.bg_of(dark)),
                    ));
                    props.push((
                        "color".to_owned(),
                        light_dark_value(result.fg_of(light), result.fg_of(dark)),
                    ));
                    sort_props(&mut props);
                }
                Dialect::Shiki => {
                    let ld_chain =
                        |prop: &str, light_val: &str, dark_val: &str, props: &mut Props| {
                            props.push((prop.to_owned(), light_dark_value(light_val, dark_val)));
                            for &slot in &self.order {
                                if slot == dark {
                                    props.push((self.var(dark, prop), dark_val.to_owned()));
                                } else if slot == light {
                                    props.push((self.var(light, prop), light_val.to_owned()));
                                }
                            }
                        };
                    ld_chain(
                        "background-color",
                        result.bg_of(light),
                        result.bg_of(dark),
                        &mut props,
                    );
                    ld_chain("color", result.fg_of(light), result.fg_of(dark), &mut props);
                }
            }
        } else {
            match self.options.dialect {
                Dialect::Iro => {
                    for (i, &slot) in self.order.iter().enumerate() {
                        if i == 0 {
                            if self.emit_default {
                                props.push((
                                    "background-color".to_owned(),
                                    result.bg_of(slot).to_owned(),
                                ));
                                props.push(("color".to_owned(), result.fg_of(slot).to_owned()));
                            }
                        } else {
                            props.push((
                                self.var(slot, "background-color"),
                                result.bg_of(slot).to_owned(),
                            ));
                            props.push((self.var(slot, "color"), result.fg_of(slot).to_owned()));
                        }
                    }
                    sort_props(&mut props);
                }
                Dialect::Shiki => {
                    let chain = |prop: &str, props: &mut Props| {
                        for (i, &slot) in self.order.iter().enumerate() {
                            let value = if prop == "color" {
                                result.fg_of(slot)
                            } else {
                                result.bg_of(slot)
                            };
                            if i == 0 && self.emit_default {
                                props.push((prop.to_owned(), value.to_owned()));
                            } else {
                                props.push((self.var(slot, prop), value.to_owned()));
                            }
                        }
                    };
                    if self.emit_default {
                        chain("background-color", &mut props);
                        chain("color", &mut props);
                    } else {
                        chain("color", &mut props);
                        chain("background-color", &mut props);
                    }
                }
            }
        }
        props
    }

    fn pre_classes(&self) -> Vec<String> {
        let prefix = &self.options.class_prefix;
        let mut classes = vec![prefix.clone()];
        if !self.multi {
            classes.push(self.result.theme().name.clone());
            return classes;
        }
        classes.push(format!("{prefix}-themes"));
        match self.options.dialect {
            Dialect::Iro => classes.extend(self.result.themes.iter().map(|s| s.key.clone())),
            Dialect::Shiki => classes.extend(
                self.order
                    .iter()
                    .map(|&slot| self.result.themes[slot].theme.name.clone()),
            ),
        }
        classes
    }
}

pub fn write_node(out: &mut String, node: &Node, escape: Escape) {
    match node {
        Node::Text(text) => escape_text(out, text, escape),
        Node::Element { tag, children, .. } => {
            write_open(out, node, escape);
            for child in children {
                write_node(out, child, escape);
            }
            out.push_str("</");
            out.push_str(tag);
            out.push('>');
        }
    }
}

/// The opening tag of an element, attributes in insertion order.
fn write_open(out: &mut String, node: &Node, escape: Escape) {
    if let Node::Element { tag, attrs, .. } = node {
        out.push('<');
        out.push_str(tag);
        for (key, value) in attrs {
            write_attr(out, key, value, escape);
        }
        out.push('>');
    }
}

fn write_attr(out: &mut String, key: &str, value: &str, escape: Escape) {
    out.push(' ');
    out.push_str(key);
    out.push_str("=\"");
    escape_attr(out, value, escape);
    out.push('"');
}

/// Copies `text` into `out`, replacing the ASCII bytes `entity` maps. Runs between
/// them are copied whole; cutting at an ASCII byte keeps UTF-8 boundaries.
fn escape_with(out: &mut String, text: &str, entity: impl Fn(u8) -> Option<&'static str>) {
    let mut run = 0;
    for (i, byte) in text.bytes().enumerate() {
        if let Some(replacement) = entity(byte) {
            out.push_str(&text[run..i]);
            out.push_str(replacement);
            run = i + 1;
        }
    }
    out.push_str(&text[run..]);
}

pub fn escape_text(out: &mut String, text: &str, escape: Escape) {
    match escape {
        Escape::Named => escape_with(out, text, |b| match b {
            b'<' => Some("&lt;"),
            b'>' => Some("&gt;"),
            b'&' => Some("&amp;"),
            _ => None,
        }),
        Escape::Hex => escape_with(out, text, |b| match b {
            b'<' => Some("&#x3C;"),
            b'&' => Some("&#x26;"),
            _ => None,
        }),
    }
}

pub fn escape_attr(out: &mut String, text: &str, escape: Escape) {
    match escape {
        Escape::Named => escape_with(out, text, |b| match b {
            b'"' => Some("&quot;"),
            b'&' => Some("&amp;"),
            _ => None,
        }),
        Escape::Hex => escape_with(out, text, |b| match b {
            0 => Some("&#x0;"),
            b'"' => Some("&#x22;"),
            b'&' => Some("&#x26;"),
            b'\'' => Some("&#x27;"),
            b'`' => Some("&#x60;"),
            _ => None,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn html(node: &Node, escape: Escape) -> String {
        let mut out = String::new();
        write_node(&mut out, node, escape);
        out
    }

    #[test]
    fn named_escaping_in_text_and_attributes() {
        let node = Node::element("span")
            .attr("class", "a\"&<>'")
            .attr("style", "color:#fff")
            .child(Node::text("<b>&\"'`"));
        assert_eq!(
            html(&node, Escape::Named),
            r#"<span class="a&quot;&amp;<>'" style="color:#fff">&lt;b&gt;&amp;"'`</span>"#
        );
    }

    #[test]
    fn hex_escaping_in_text_and_attributes() {
        let node = Node::element("span")
            .attr("data-x", "\0\"&'`<>")
            .child(Node::text("<b>&\"'`"));
        assert_eq!(
            html(&node, Escape::Hex),
            "<span data-x=\"&#x0;&#x22;&#x26;&#x27;&#x60;<>\">&#x3C;b>&#x26;\"'`</span>"
        );
    }

    #[test]
    fn script_close_tag_is_neutralized() {
        let node = Node::element("span").child(Node::text("</script>"));
        assert_eq!(html(&node, Escape::Named), "<span>&lt;/script&gt;</span>");
        assert_eq!(html(&node, Escape::Hex), "<span>&#x3C;/script></span>");
    }

    #[test]
    fn nested_elements_text_nodes_and_empty_elements() {
        let node = Node::element("div")
            .child(Node::element("span").child(Node::text("a")))
            .child(Node::text("\n"))
            .child(Node::element("span").child(Node::text("b")))
            .child(Node::element("span"));
        assert_eq!(
            html(&node, Escape::Named),
            "<div><span>a</span>\n<span>b</span><span></span></div>"
        );
    }

    #[test]
    fn attributes_keep_insertion_order_and_serializing_is_deterministic() {
        let node = Node::element("pre")
            .attr("class", "x")
            .attr("style", "color:#000")
            .attr("data-lang", "go")
            .attr("tabindex", "0");
        let first = html(&node, Escape::Named);
        assert_eq!(
            first,
            r#"<pre class="x" style="color:#000" data-lang="go" tabindex="0"></pre>"#
        );
        for _ in 0..100 {
            assert_eq!(html(&node, Escape::Named), first);
        }
    }

    #[test]
    fn shiki_multi_theme_fills_missing_keys_with_inherit() {
        use std::collections::HashMap;
        use std::sync::Arc;

        use crate::scope::ScopeListId;
        use crate::theme::{FontStyle, Theme};
        use crate::token::{ThemeSlot, ThemedLine, ThemedToken, TokenStyle, TokensResult};

        let theme = |name: &str, fg: &str, bg: &str, font_style: &str| {
            let json = format!(
                r#"{{"name":"{name}","type":"dark","colors":{{"editor.foreground":"{fg}","editor.background":"{bg}"}},"tokenColors":[{{"scope":"x","settings":{{"fontStyle":"{font_style}"}}}}]}}"#
            );
            Arc::new(Theme::parse(json.as_bytes()).unwrap())
        };
        let a = theme("a", "#111111", "#222222", "italic");
        let b = theme("b", "#333333", "#444444", "");
        let style_a = TokenStyle {
            color: Some(a.default_foreground_id()),
            bg: None,
            font_style: FontStyle::ITALIC,
        };
        let style_b = TokenStyle {
            color: Some(b.default_foreground_id()),
            bg: None,
            font_style: FontStyle::empty(),
        };
        let token = ThemedToken {
            start: 0,
            end: 1,
            style: style_a,
            scopes: ScopeListId(1),
        };
        let result = TokensResult::new(
            "x".to_owned(),
            vec![ThemedLine::new(0..1, vec![token])],
            vec![
                ThemeSlot {
                    key: "a".to_owned(),
                    theme: a,
                },
                ThemeSlot {
                    key: "b".to_owned(),
                    theme: b,
                },
            ],
            HashMap::from([(ScopeListId(1), vec![style_a, style_b].into_boxed_slice())]),
            None,
            Vec::new(),
        );
        let mut options = HtmlOptions::shiki();
        options.default_color = DefaultColor::Key("a".to_owned());
        let html = HtmlRenderer::new().render(&result, &options);
        assert_eq!(
            html,
            r#"<pre class="shiki shiki-themes a b" style="background-color:#222222;--shiki-b-bg:#444444;color:#111111;--shiki-b:#333333" tabindex="0"><code><span class="line"><span style="color:#111111;--shiki-a-font-style:italic;--shiki-b:#333333;--shiki-b-font-style:inherit">x</span></span></code></pre>"#
        );
        options.default_color = DefaultColor::Off;
        let html = HtmlRenderer::new().render(&result, &options);
        assert!(html.starts_with(
            r#"<pre class="shiki shiki-themes a b" style="--shiki-a:#111111;--shiki-b:#333333;--shiki-a-bg:#222222;--shiki-b-bg:#444444" tabindex="0">"#
        ));
        assert!(html.contains(
            r#"<span style="--shiki-a:#111111;--shiki-a-font-style:italic;--shiki-b:#333333;--shiki-b-font-style:inherit">x</span>"#
        ));
    }

    #[test]
    fn shiki_options_differ_from_the_default_only_where_documented() {
        let iro = HtmlOptions::default();
        let shiki = HtmlOptions::shiki();
        assert_eq!(iro.class_prefix, "iro");
        assert_eq!(iro.var_prefix, "--iro-");
        assert_eq!(iro.tabindex.as_deref(), Some("0"));
        assert!(!iro.merge_whitespace);
        assert_eq!(shiki.dialect, Dialect::Shiki);
        assert_eq!(shiki.escape, Escape::Hex);
        assert_eq!(shiki.class_prefix, "shiki");
        assert_eq!(shiki.var_prefix, "--shiki-");
        assert_eq!(shiki.default_color, DefaultColor::Key("light".to_owned()));
        assert!(shiki.merge_whitespace);
        assert_eq!(shiki.tabindex, iro.tabindex);
    }
}
