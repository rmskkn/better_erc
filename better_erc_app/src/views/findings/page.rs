//! The page of a check (`berc explain` prints the same), from the Markdown the pages use: paragraphs with bold and
//! code, lists, tables and code blocks.

use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, Grid, Label, RichText, Ui};
use std::sync::Arc;
use ve_theme::UiExt;

/// A page split into its parts once, not in every frame
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Page {
    blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Block {
    Text(Vec<Span>),
    Heading(String),
    Item(Vec<Span>),
    Code(String),
    Table(Vec<Vec<Vec<Span>>>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Span {
    text: String,
    look: Look,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Plain,
    Strong,
    Code,
}

/// The page of the check that is open
#[derive(Default)]
pub(super) struct Pages {
    of: Option<(String, Arc<Page>)>,
}

impl Pages {
    /// The page of `check`; an empty one when the catalogue has none
    pub(super) fn of(&mut self, check: &str) -> Arc<Page> {
        if let Some((id, page)) = &self.of
            && id == check
        {
            return page.clone();
        }
        let text = better_erc::explain(check).map(|e| e.text);
        let page = Arc::new(Page::parse(text.as_deref().unwrap_or_default()));
        self.of = Some((check.to_owned(), page.clone()));
        page
    }
}

impl Page {
    /// The first heading is left out: the open finding has the check's id and title above it
    fn parse(text: &str) -> Page {
        let mut blocks = Vec::new();
        let mut paragraph = String::new();
        let mut code: Option<String> = None;
        for line in text.lines() {
            if let Some(open) = &mut code {
                if line.starts_with("```") {
                    blocks.push(Block::Code(open.trim_end().to_owned()));
                    code = None;
                } else {
                    *open += line;
                    open.push('\n');
                }
                continue;
            }
            let start = line.trim_start();
            let ends_paragraph =
                start.is_empty() || start.starts_with(['#', '|', '<']) || start.starts_with("```");
            let item = start
                .strip_prefix("- ")
                .or_else(|| start.strip_prefix("* "));
            if (ends_paragraph || item.is_some()) && !paragraph.is_empty() {
                blocks.push(Block::Text(spans(&std::mem::take(&mut paragraph))));
            }
            if line.starts_with("```") {
                code = Some(String::new());
            } else if let Some(item) = item {
                blocks.push(Block::Item(spans(item)));
            } else if start.starts_with('|') {
                table_row(&mut blocks, start);
            } else if let Some(heading) = start.strip_prefix("## ") {
                blocks.push(Block::Heading(heading.replace('`', "")));
            } else if !ends_paragraph {
                if !paragraph.is_empty() {
                    paragraph.push(' ');
                }
                paragraph += start;
            }
        }
        if !paragraph.is_empty() {
            blocks.push(Block::Text(spans(&paragraph)));
        }
        Page { blocks }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    pub(super) fn show(&self, ui: &mut Ui) {
        for (at, block) in self.blocks.iter().enumerate() {
            match block {
                Block::Text(spans) => {
                    let job = job(ui, spans);
                    ui.add(Label::new(job).wrap());
                }
                Block::Heading(text) => {
                    ui.strong(text);
                }
                Block::Item(spans) => {
                    let job = job(ui, spans);
                    ui.horizontal_top(|ui| {
                        ui.muted_label("•");
                        ui.add(Label::new(job).wrap());
                    });
                }
                Block::Code(text) => {
                    ui.add(Label::new(RichText::new(text).monospace()).wrap());
                }
                Block::Table(rows) => table(ui, at, rows),
            }
        }
    }
}

fn table(ui: &mut Ui, at: usize, rows: &[Vec<Vec<Span>>]) {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let gaps = ui.spacing().item_spacing.x * (columns - 1) as f32;
    let width = (ui.available_width() - gaps) / columns as f32;
    Grid::new(("page table", at)).striped(true).show(ui, |ui| {
        for row in rows {
            for cell in row {
                let job = job(ui, cell);
                ui.scope(|ui| {
                    ui.set_max_width(width);
                    ui.add(Label::new(job).wrap());
                });
            }
            ui.end_row();
        }
    });
}

fn table_row(blocks: &mut Vec<Block>, line: &str) {
    let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
    let is_rule = |c: &&str| !c.is_empty() && c.chars().all(|c| matches!(c, '-' | ':'));
    if cells.iter().all(is_rule) {
        return;
    }
    let row = cells.into_iter().map(spans).collect();
    match blocks.last_mut() {
        Some(Block::Table(rows)) => rows.push(row),
        _ => blocks.push(Block::Table(vec![row])),
    }
}

/// The runs of one look: `**bold**`, `` `code` ``, the text of a link; a lone `*` is kept
fn spans(text: &str) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let marked = [("**", Look::Strong), ("`", Look::Code), ("*", Look::Plain)]
            .into_iter()
            .find_map(|(mark, look)| {
                let inner = rest.strip_prefix(mark)?;
                let end = inner.find(mark)?;
                let is_word = end > 0 && !inner.starts_with(' ');
                is_word.then(|| (&inner[..end], &inner[end + mark.len()..], look))
            });
        if let Some((inner, tail, look)) = marked {
            if look == Look::Plain {
                plain += inner;
            } else {
                push(&mut out, &mut plain);
                out.push(Span {
                    text: inner.to_owned(),
                    look,
                });
            }
            rest = tail;
        } else if let Some((name, tail)) = link(rest) {
            plain += &name.replace('`', "");
            rest = tail;
        } else {
            plain.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    push(&mut out, &mut plain);
    out
}

fn push(out: &mut Vec<Span>, plain: &mut String) {
    if !plain.is_empty() {
        out.push(Span {
            text: std::mem::take(plain),
            look: Look::Plain,
        });
    }
}

/// `[name](target)` at the start of `text`: the name, and what follows
fn link(text: &str) -> Option<(&str, &str)> {
    let inner = text.strip_prefix('[')?;
    let (name, rest) = inner.split_once("](")?;
    let (_, tail) = rest.split_once(')')?;
    (!name.contains('[')).then_some((name, tail))
}

/// A line of text with its `` `code` `` drawn as on a page, all of it in `ink` when given
pub(super) fn inline(ui: &mut Ui, text: &str, ink: Option<Color32>) -> LayoutJob {
    let mut job = job(ui, &spans(text));
    if let Some(ink) = ink {
        for section in &mut job.sections {
            section.format.color = ink;
        }
    }
    job
}

fn job(ui: &mut Ui, spans: &[Span]) -> LayoutJob {
    let t = ui.tokens();
    let body = egui::TextStyle::Body.resolve(ui.style());
    let mono = egui::TextStyle::Monospace.resolve(ui.style());
    let mut job = LayoutJob::default();
    for span in spans {
        let format = match span.look {
            Look::Plain => TextFormat::simple(body.clone(), t.colors.text),
            Look::Strong => TextFormat::simple(body.clone(), t.colors.title),
            Look::Code => TextFormat {
                background: t.colors.surface_raised,
                ..TextFormat::simple(mono.clone(), t.colors.text)
            },
        };
        job.append(&span.text, 0.0, format);
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(spans: &[Span]) -> String {
        spans.iter().map(|s| s.text.as_str()).collect()
    }

    #[test]
    fn a_page_splits_into_its_parts() {
        let text = "# `X-1` Title\n\n**Fix.** Use `a*b` or\n[that](x.md).\n\n- one\n- two\n\n```toml\nk = 1\n```\n\
                    \n| A | B |\n|---|---|\n| 1 | `2` |\n";
        let page = Page::parse(text);
        let [
            Block::Text(first),
            Block::Item(one),
            Block::Item(_),
            Block::Code(code),
            Block::Table(rows),
        ] = page.blocks.as_slice()
        else {
            panic!("{:?}", page.blocks);
        };
        assert_eq!(plain(first), "Fix. Use a*b or that.");
        assert_eq!(first[0].look, Look::Strong);
        assert_eq!(plain(one), "one");
        assert_eq!(code, "k = 1");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1][1][0].look, Look::Code);
    }

    /// No mark of the Markdown is left in the text of any page
    #[test]
    fn every_page_of_the_catalogue_reads_clean() {
        for check in better_erc::list() {
            let page = better_erc::explain(&check.id).map(|e| Page::parse(&e.text));
            let page = page.unwrap_or_default();
            assert!(!page.is_empty(), "{} has no page", check.id);
            for block in &page.blocks {
                if let Block::Text(spans) | Block::Item(spans) = block {
                    let text: String = spans
                        .iter()
                        .filter(|s| s.look != Look::Code)
                        .map(|s| s.text.as_str())
                        .collect();
                    assert!(!text.contains("**"), "{}: {text}", check.id);
                    assert!(!text.contains("]("), "{}: {text}", check.id);
                }
            }
        }
    }
}
