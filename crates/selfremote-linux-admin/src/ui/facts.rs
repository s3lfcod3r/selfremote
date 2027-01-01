//! What the other computer is, in a few lines.
use iced::widget::{column, container, row, text};
use iced::{Fill, Top};

use super::assist::Act;
use super::icons;
use super::parts::{icon_button, Part};
use super::style::SEMIBOLD;
use super::{App, Message};
use crate::texts;
use selfremote_core::assist::Facts;

const NAME_WIDTH: f32 = 140.0;
const MOST_DISKS: usize = 8;

pub fn view<'a>(app: &'a App, facts: &Facts) -> Part<'a> {
    let p = app.palette();
    let list = rows(facts).into_iter().fold(column![].spacing(5).width(Fill), |all, (name, value)| {
        all.push(row![text(name).size(13).color(p.text_dim).width(NAME_WIDTH), text(value).size(13).color(p.text).width(Fill)].spacing(10))
    });
    let head = column![text(texts::info()).size(14).font(SEMIBOLD), list].spacing(8).width(Fill);
    container(row![head, icon_button(app, icons::CLOSE, texts::close(), Message::Assist(Act::Panel(None)))].align_y(Top)).padding([10, 12]).width(Fill).into()
}

/// Only what the other side knows.
fn rows(facts: &Facts) -> Vec<(String, String)> {
    let memory = if facts.memory_bytes > 0 { texts::free_of(facts.memory_free_bytes, facts.memory_bytes) } else { String::new() };
    let mut all = vec![
        (texts::fact_system().to_string(), facts.system.clone()),
        (texts::fact_name().into(), facts.computer.clone()),
        (texts::fact_processor().into(), facts.processor.clone()),
        (texts::fact_memory().into(), memory),
    ];
    all.extend(facts.disks.iter().filter(|d| d.total_bytes > 0).take(MOST_DISKS).map(|d| (texts::drive(&d.name), texts::free_of(d.free_bytes, d.total_bytes))));
    if facts.running_s > 0 { all.push((texts::fact_running().into(), texts::running_time(facts.running_s))); }
    all.retain(|r| !r.1.trim().is_empty());
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use selfremote_core::assist::Disk;

    #[test]
    fn shows_only_what_is_known() {
        assert!(rows(&Facts::default()).is_empty());
        let disk = |total_bytes| Disk { name: "/".into(), total_bytes, free_bytes: 1 << 30 };
        let facts = Facts { memory_bytes: 16 << 30, memory_free_bytes: 3 << 29, disks: vec![disk(0), disk(1 << 40)], running_s: 90_000, ..Default::default() };
        let values: Vec<String> = rows(&facts).into_iter().map(|r| r.1.replace(',', ".")).collect();
        assert_eq!(values.len(), 3);
        assert!(values[0].starts_with("1.5 GB") && values[0].ends_with(" 16 GB"), "{values:?}");
        assert!(values[1].starts_with("1 GB") && values[1].ends_with(" 1 TB"), "{values:?}");
    }
}
