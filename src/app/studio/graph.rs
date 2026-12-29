use super::*;

pub(super) struct Commit {
    pub hash: String,
    subject: String,
    author: String,
    date: String,
    refs: String,
    lane: usize,
    // Connections across the top and bottom halves of this row.
    through: Vec<usize>,
    incoming: bool,
    parents: Vec<usize>,
}

fn valid(hash: &str) -> bool {
    matches!(hash.len(), 40 | 64) && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

fn reserve<'a>(lanes: &mut Vec<Option<&'a str>>, hash: &'a str, preferred: Option<usize>) -> usize {
    if let Some(i) = lanes.iter().position(|&s| s == Some(hash)) {
        return i;
    }
    if let Some(i) = preferred.or_else(|| lanes.iter().position(Option::is_none)) {
        lanes[i] = Some(hash);
        return i;
    }
    lanes.push(Some(hash));
    lanes.len() - 1
}

// git log --topo-order emits children before parents. Keep the first parent
// in the same lane and reuse a waiting lane where two histories meet.
pub(super) fn parse(log: &str) -> Vec<Commit> {
    let mut lanes = Vec::new();
    let mut commits = Vec::new();
    for record in log.split('\0') {
        let mut fields = record.splitn(6, '\x1f');
        let (Some(hash), Some(parents), Some(author), Some(date), Some(refs), Some(subject)) = (
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
        ) else {
            continue;
        };
        if !valid(hash) {
            continue;
        }
        let incoming = lanes.contains(&Some(hash));
        let lane = reserve(&mut lanes, hash, None);
        lanes[lane] = None;
        let through = lanes
            .iter()
            .enumerate()
            .filter_map(|(i, id)| id.map(|_| i))
            .collect();
        let parents = parents
            .split_whitespace()
            .filter(|s| valid(s))
            .enumerate()
            .map(|(i, parent)| reserve(&mut lanes, parent, (i == 0).then_some(lane)))
            .collect();
        commits.push(Commit {
            hash: hash.to_owned(),
            subject: subject.to_owned(),
            author: author.to_owned(),
            date: date.to_owned(),
            refs: refs.to_owned(),
            lane,
            through,
            incoming,
            parents,
        });
    }
    commits
}

pub(super) fn show(ui: &mut Ui, commits: &[Commit], t: Theme) -> Option<String> {
    if commits.is_empty() {
        ui.weak(tr("No commits yet"));
        return None;
    }
    let mut selected = None;
    let lanes = commits
        .iter()
        .flat_map(|c| c.parents.iter().copied().chain([c.lane]))
        .max()
        .unwrap_or(0)
        + 1;
    let step = 15.;
    let gutter = lanes as f32 * step + 12.;
    let width = ui.available_width().max(gutter + 190.);
    ui.spacing_mut().item_spacing.y = 0.;
    let colors = [
        t.accent_text,
        t.readable(C::from_rgb(122, 184, 255)),
        t.readable(C::from_rgb(236, 161, 96)),
        t.readable(C::from_rgb(193, 148, 255)),
        t.readable(C::from_rgb(74, 204, 165)),
    ];
    ScrollArea::both()
        .id_salt("commits")
        .auto_shrink(false)
        .show_rows(ui, 50., commits.len(), |ui, range| {
            for i in range {
                let c = &commits[i];
                let (r, hit) = ui.allocate_exact_size(vec2(width, 50.), Sense::click());
                let p = ui.painter();
                let head = c
                    .refs
                    .split(", ")
                    .any(|s| s == "HEAD" || s.starts_with("HEAD -> "));
                let color = |index: usize| colors[index % colors.len()];
                let point = |lane: usize, y: f32| pos2(r.left() + 13. + lane as f32 * step, y);
                let center = point(c.lane, r.center().y);
                p.rect_filled(
                    r.shrink(1.),
                    6.,
                    t.active
                        .gamma_multiply(if head { 0.72 } else { t.hover(&hit) }),
                );
                let line = |start, end, lane| {
                    p.line_segment([start, end], Stroke::new(1.8_f32, color(lane)));
                };
                for &lane in &c.through {
                    line(point(lane, r.top()), point(lane, r.bottom()), lane);
                }
                if c.incoming {
                    line(point(c.lane, r.top()), center, c.lane);
                }
                for &parent in &c.parents {
                    let lane = if c.through.contains(&parent) {
                        c.lane
                    } else {
                        parent
                    };
                    let bend = point(parent, r.center().y + 16.);
                    line(center, bend, lane);
                    line(bend, point(parent, r.bottom()), lane);
                }
                p.circle_filled(center, 5., color(c.lane));
                if !head {
                    p.circle_filled(center, 2.4, t.surface());
                }
                let x = r.left() + gutter;
                let info = r.with_min_x(x).with_max_x(r.right() - 5.);
                short_label(
                    ui,
                    info.with_max_y(r.center().y + 3.),
                    &c.subject,
                    13.8,
                    t.text,
                );
                let sub = info.with_min_y(r.center().y - 3.);
                short_label(
                    ui,
                    sub.with_max_x(x + 61.),
                    &c.hash[..7],
                    12.,
                    color(c.lane),
                );
                let detail = if c.refs.is_empty() {
                    format!("{}  ·  {}", c.author, c.date)
                } else {
                    c.refs.clone()
                };
                short_label(
                    ui,
                    sub.with_min_x(x + 62.),
                    &detail,
                    12.,
                    if c.refs.is_empty() {
                        t.muted
                    } else {
                        t.accent_text
                    },
                );
                let hit = hit
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!(
                        "{}\n{}  ·  {}\n{}\n{}",
                        c.subject, c.author, c.date, c.refs, c.hash
                    ));
                if hit.clicked() {
                    selected = Some(c.hash.clone());
                }
                hit.context_menu(|ui| {
                    if ui.button(tr("Copy hash")).clicked() {
                        ui.ctx().copy_text(c.hash.clone());
                        ui.close_menu();
                    }
                });
            }
        });
    selected
}

#[test]
fn merge_lanes_join_at_the_shared_ancestor() {
    let [a, b, c, d] = ["a", "b", "c", "d"].map(|s| s.repeat(40));
    let log=format!("{a}\x1f{b} {c}\x1fA\x1fD\x1fHEAD -> main\x1fmerge\0{b}\x1f{d}\x1fA\x1fD\x1f\x1fb\0{c}\x1f{d}\x1fA\x1fD\x1ftopic\x1fc\0{d}\x1f\x1fA\x1fD\x1f\x1froot");
    let rows = parse(&log);
    assert_eq!(rows[0].parents, [0, 1]);
    assert_eq!(rows[1].through, [1]);
    assert_eq!(rows[2].lane, 1);
    assert_eq!(rows[2].parents, [0]);
    assert_eq!(rows[3].lane, 0);
    assert!(rows[3].through.is_empty() && rows[3].parents.is_empty());
}
