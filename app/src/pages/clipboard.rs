//! Página Portapapeles (spec `2026-12-21-rustyfiles-portapapeles-design.md`,
//! 3; D142): lo último que se copió, los textos en una lista y las imágenes en
//! una tira de tarjetas, con dos botones arriba para ir de una a otra. Un clic
//! lo vuelve a copiar (y elige la imagen; dos la abren); la chincheta lo fija (y lo pone primero); la ✕ lo quita;
//! Vaciar (armado 3 s, como en el Shelf) quita lo no fijado. Las imágenes
//! además se eligen de varias en varias y se sacan arrastrando.

use crate::commands::{ClipCmd, Command};
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::rows::{even, SoftRows};
use crate::state::AppState;
use crate::ui::{wid, wid_n, CursorKind, PillStyle, Ui};
use notchi_core::cliphist::{age_label, ClipImage};
use notchi_core::geom::{lerp, palette, Color, Point, Rect};
use notchi_core::i18n::Text;
use notchi_core::row_scroll::RowScroll;
use notchi_core::shelf::Selection;
use notchi_core::shelf_layout::{card_rect, max_scroll, pitch, STRIP};
use notchi_core::shuffle::Shuffle;

// Textos de la interfaz.
const EMPTY: Text = Text::new("Todavía no se ha copiado nada", "Nothing copied yet");
const ONE: Text = Text::new("1 copiado", "1 copied");
const MANY: Text = Text::new("copiados", "copied");
const COPIED: Text = Text::new("Copiado", "Copied");
const CLEAR: Text = Text::new("Borrar todo", "Clear all");
const SURE: Text = Text::new("¿Seguro?", "Sure?");
const TEXTS: Text = Text::new("Texto", "Text");
const IMAGES: Text = Text::new("Imágenes", "Images");
const NO_IMAGES: Text = Text::new(
    "Las capturas y las imágenes copiadas salen aquí",
    "Screenshots and copied images appear here",
);
const SELECTED: Text = Text::new("elegidos", "selected");
const SELECTED_ONE: Text = Text::new("elegido", "selected");
const OPEN: Text = Text::new("Abrir", "Open");
const REMOVE: Text = Text::new("Quitar", "Remove");

/// La fila de arriba y la lista, relativas al cuerpo (las del Shelf).
const TOP_ROW: Rect = Rect::new(40.0, 36.0, 340.0, 18.0);
const LIST: Rect = Rect::new(40.0, 58.0, 340.0, 66.0);
const ROW_H: f32 = 22.0;
const AGE_W: f32 = 40.0;
const BTN: f32 = 18.0;
const ICON: f32 = 11.0;
const EMPTY_ICON: f32 = 18.0;
const TEXT_SIZE: f32 = 11.5;
const AGE_SIZE: f32 = 9.5;
const PILL_H: f32 = 20.0;
/// Lo que ocupa a la izquierda lo que dice la fila de arriba.
const SAY_W: f32 = 104.0;
/// Cuánto dura Vaciar armado y cuánto se ve "Copiado".
const CLEAR_ARM_S: f64 = 3.0;
const COPIED_S: f64 = 1.5;

/// Los dos botones del centro.
const TAB_H: f32 = 20.0;
const TAB_PAD: f32 = 10.0;
const TAB_SIZE: f32 = 10.5;
const TAB_S: f64 = 0.2;
/// Lo que se corre el contenido al cambiar de uno a otro.
const TAB_SHIFT: f32 = 14.0;
/// La imagen llena el ancho de su tarjeta (las del Shelf), menos este borde.
const PIC_IN: f32 = 4.0;
const PIC_H: f32 = 47.0;
const CARD_R: f32 = 10.0;
const PIC_R: f32 = 7.0;
const SELECT_S: f64 = 0.14;
/// Lo que ocupa una imagen en la tarjeta más ancha: su miniatura cubre tanto.
pub const PIC_MAX: f32 = 74.0;
const MARK: f32 = 14.0;
/// Lo que hay que mover una tarjeta pulsada para sacarla (como en el Shelf).
const DRAG_START: f32 = 4.0;

/// El azul de la página (el de su interruptor en Ajustes).
pub const ACCENT: Color = Color::hex(0x0A84FF);

/// El texto entero de una fila cortada, debajo de la lista: el notch se alarga
/// lo que haga falta y las filas no se mueven de debajo del puntero.
const FULL_GAP: f32 = 5.0;
const FULL_PAD: (f32, f32) = (10.0, 7.0);
const FULL_SIZE: f32 = 11.0;
const FULL_SPACING: f32 = 1.35;
/// Como mucho estas líneas a la vez; el resto, con la rueda sobre el texto.
const FULL_LINES: f32 = 10.0;
/// Lo que espera el puntero quieto en una fila para enseñarlo, y lo que tarda
/// en cambiar de una a otra o en recogerse: por el camino se pasa por otras.
const FULL_AFTER_S: f64 = 0.45;
const FULL_NEXT_S: f64 = 0.3;
const FULL_FADE_S: f64 = 0.16;

/// Dónde está el puntero, para el texto entero.
#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    /// Sobre una fila cortada.
    Cut(u64),
    /// Sobre el propio texto entero: se queda.
    Full,
    Away,
}

/// El texto entero a la vista.
#[derive(Debug, Default)]
struct Reader {
    /// El de esta entrada.
    open: Option<u64>,
    /// El último que se vio: se funde mientras se recoge.
    last: Option<u64>,
    /// Hacia dónde va, y desde cuándo.
    next: Option<(Option<u64>, f64)>,
    /// Lo que alarga el notch.
    tall: f32,
    scroll: RowScroll,
}

impl Reader {
    /// El puntero está en `at` en `now`. Devuelve si espera a que pase el rato.
    fn step(&mut self, at: At, now: f64) -> bool {
        let to = match at {
            At::Cut(id) => Some(id),
            At::Full => self.open,
            At::Away => None,
        };
        if to == self.open {
            self.next = None;
            return false;
        }
        let since = match self.next {
            Some((n, since)) if n == to => since,
            _ => now,
        };
        let wait = if self.open.is_some() { FULL_NEXT_S } else { FULL_AFTER_S };
        if now - since < wait {
            self.next = Some((to, since));
            return true;
        }
        self.next = None;
        self.open = to;
        self.last = to.or(self.last);
        if to.is_some() {
            self.scroll = RowScroll::default();
        }
        false
    }
}

/// Estado transitorio de la página.
#[derive(Debug, Default)]
pub struct ClipUi {
    rows: SoftRows,
    /// Se ven las imágenes, no los textos.
    pub images: bool,
    scroll: RowScroll,
    shuffle: Shuffle,
    pub selection: Selection,
    /// Hasta cuándo un clic en Vaciar vacía (0: no está armado).
    pub clear_armed_until: f64,
    /// Hasta cuándo la fila de arriba dice "Copiado".
    pub copied_until: f64,
    reader: Reader,
}

impl ClipUi {
    /// Lo que la página pide de más a lo alto.
    pub fn extra(&self) -> f32 {
        match self.reader.open {
            Some(_) if !self.images => self.reader.tall,
            _ => 0.0,
        }
    }

    /// Recoge el texto entero (al abrir el notch o cambiar de página).
    pub fn fold(&mut self) {
        self.reader = Reader::default();
    }
}

/// Lo que dice la fila de arriba sin nada más que contar.
fn count_label(n: usize) -> String {
    if n == 1 {
        ONE.to_string()
    } else {
        format!("{n} {MANY}")
    }
}

/// Dibuja la página sobre `body` y atiende su entrada.
pub fn draw(ui: &mut Ui, st: &mut AppState, body: Rect) {
    // Sin imágenes que guardar ni guardadas, la página es la de los textos.
    let both = st.settings.clip_images || !st.clips.images.is_empty();
    st.ui.clipboard.images &= both;
    let now = ui.now;
    let cu = &mut st.ui.clipboard;
    if cu.clear_armed_until != 0.0 && now > cu.clear_armed_until {
        cu.clear_armed_until = 0.0;
    }
    let to = if cu.images { 1.0 } else { 0.0 };
    let t = match both {
        true => tabs(ui, cu, Rect::new(body.x + TOP_ROW.x, body.y + TOP_ROW.y, TOP_ROW.w, TOP_ROW.h)),
        false => 0.0,
    };
    // Lo que entra viene del lado de su botón.
    let here = 1.0 - (t - to).abs();
    let (outer, alpha) = (ui.c.save_transform(), ui.c.alpha());
    ui.c.translate((to * 2.0 - 1.0) * TAB_SHIFT * (1.0 - here), 0.0);
    ui.c.set_alpha(alpha * here);
    if st.ui.clipboard.images {
        draw_images(ui, st, body);
    } else {
        draw_texts(ui, st, body);
    }
    ui.c.set_alpha(alpha);
    ui.c.restore_transform(outer);
}

/// Los dos botones, en el centro de la fila de arriba. Devuelve dónde está el
/// resalte, de 0 (textos) a 1 (imágenes).
fn tabs(ui: &mut Ui, cu: &mut ClipUi, row: Rect) -> f32 {
    let style = TextStyle::new(TAB_SIZE).weight(Weight::Semibold).center();
    let w = [&TEXTS, &IMAGES].map(|l| ui.c.measure(l, &style, 200.0).0.ceil() + 2.0 * TAB_PAD);
    let all = Rect::from_center(row.center(), w[0] + w[1], TAB_H);
    let spots = [Rect::new(all.x, all.y, w[0], TAB_H), Rect::new(all.x + w[0], all.y, w[1], TAB_H)];
    let mut hot = [false; 2];
    for (i, r) in spots.into_iter().enumerate() {
        let resp = ui.button(wid_n("clip.tab", i as u64), r);
        hot[i] = resp.hovered;
        if resp.clicked && cu.images != (i == 1) {
            cu.images = i == 1;
            cu.clear_armed_until = 0.0;
            cu.selection.exit();
            cu.fold();
        }
    }
    // El resalte va de uno a otro.
    let t = ui.ease(wid("clip.tab.at"), 0.0, if cu.images { 1.0 } else { 0.0 }, TAB_S);
    ui.c.fill_rrect(all, TAB_H / 2.0, palette::SURFACE);
    let thumb = Rect::new(lerp(spots[0].x, spots[1].x, t), all.y, lerp(w[0], w[1], t), TAB_H);
    ui.c.fill_rrect(thumb.inset(1.5, 1.5), TAB_H / 2.0 - 1.5, palette::SURFACE_PRESSED);
    for (i, label) in [&TEXTS, &IMAGES].into_iter().enumerate() {
        let on = if i == 0 { 1.0 - t } else { t };
        let lit = if hot[i] { 1.0 } else { on };
        ui.c.text(label, spots[i], &style.color(Color::lerp(palette::TEXT_DIM, palette::TEXT, lit)));
    }
    t
}

/// El icono y la frase de una lista sin nada.
fn empty(ui: &mut Ui, body: Rect, line: &str) {
    let (row, list) = (TOP_ROW, LIST);
    let content = Rect::new(body.x + list.x, body.y + row.bottom(), list.w, list.bottom() - row.bottom());
    let c = content.center();
    let icon = Rect::new(c.x - EMPTY_ICON / 2.0, c.y - EMPTY_ICON, EMPTY_ICON, EMPTY_ICON);
    ui.c.icon(Icon::Clipboard, icon, palette::TEXT_FAINT);
    let text = Rect::new(content.x, icon.bottom() + 4.0, content.w, 16.0);
    ui.c.text(line, text, &TextStyle::new(TEXT_SIZE).color(palette::TEXT_DIM).center());
}

/// Un botón de solo icono de la fila de arriba, con su rótulo. Los pone de
/// derecha a izquierda desde `right`.
fn tool(ui: &mut Ui, id: &str, right: &mut f32, row: Rect, icon: Icon, label: &Text) -> bool {
    let r = Rect::new(*right - PILL_H, row.center().y - PILL_H / 2.0, PILL_H, PILL_H);
    *right = r.x - 2.0;
    let clicked = ui.icon_button(wid(id), r, icon, palette::TEXT_DIM, 13.0).clicked;
    crate::tips::tip(ui, wid(id), r, || label.to_string());
    clicked
}

/// Vaciar: la papelera y, armada, "¿Seguro?". `true` si hay que vaciar.
fn clear_button(ui: &mut Ui, armed_until: &mut f64, right: &mut f32, row: Rect) -> bool {
    if *armed_until <= 0.0 {
        if tool(ui, "clip.clear", right, row, Icon::Trash, &CLEAR) {
            *armed_until = ui.now + CLEAR_ARM_S;
        }
        return false;
    }
    let w = ui.pill_width(&SURE, false, true);
    let r = Rect::new(*right - w, row.center().y - PILL_H / 2.0, w, PILL_H);
    *right = r.x - 2.0;
    let sure = ui
        .pill(wid("clip.sure"), r, &SURE, None, PillStyle::UtilityAccent(palette::RED))
        .clicked;
    if sure {
        *armed_until = 0.0;
    }
    sure
}

/// La fila de arriba a la izquierda, hasta los botones del centro.
fn say(ui: &mut Ui, row: Rect, text: &str, color: Color) {
    ui.c.text(text, Rect::new(row.x, row.y, SAY_W, row.h), &TextStyle::new(TEXT_SIZE).color(color));
}

/// La medida y cuándo se copió: "1920 × 1080 · 5 min".
fn image_label(c: &ClipImage, wall: i64) -> String {
    format!("{} × {} · {}", c.w, c.h, age_label(wall, c.at))
}

fn draw_images(ui: &mut Ui, st: &mut AppState, body: Rect) {
    let (now, wall) = (ui.now, st.wall as i64);
    let row = Rect::new(body.x + TOP_ROW.x, body.y + TOP_ROW.y, TOP_ROW.w, TOP_ROW.h);
    let strip = Rect::new(body.x + STRIP.x, body.y + STRIP.y, STRIP.w, STRIP.h);
    let cu = &mut st.ui.clipboard;
    let order: Vec<u64> = st.clips.ordered_images().map(|c| c.id).collect();
    cu.selection.retain(&order);
    if order.is_empty() {
        cu.selection.exit();
        cu.shuffle = Shuffle::default();
        return empty(ui, body, &NO_IMAGES);
    }
    let mut cmds = Vec::new();

    // Un clic al lado de las tarjetas (o en lo que dice la fila) las suelta.
    let label = Rect::new(row.x, row.y, SAY_W, row.h);
    for (i, r) in [strip, label].into_iter().enumerate() {
        if ui.interact(wid_n("clip.empty", i as u64), r, CursorKind::Arrow).clicked {
            cu.selection.exit();
        }
    }

    let pitch = pitch(order.len());
    let edges = even(order.len(), pitch);
    let max = max_scroll(order.len());
    if max > 0.0 {
        let w = ui.wheel_in(strip);
        if w != 0.0 {
            cu.scroll.wheel(w, pitch, max, now);
        }
    }
    let calm = ui.input.calm;
    let gliding = cu.scroll.step(max, now, calm, |x| ((x / pitch).round() * pitch).min(max));
    cu.shuffle.place(&order, &edges, now);
    if gliding || (!calm && cu.shuffle.moving(now)) {
        ui.request_anim();
    }
    let s = ui.c.scale();
    let scroll = (cu.scroll.at() * s).round() / s;

    let mut over = None;
    let mut want = Vec::new();
    ui.c.clip(strip);
    for (i, c) in st.clips.ordered_images().enumerate() {
        let (dx, fresh) = if calm { (0.0, 1.0) } else { cu.shuffle.at(i, now) };
        let card = card_rect(body, i, order.len(), scroll).offset(dx, 0.0);
        let left = card.x.max(strip.x);
        let seen = Rect::new(left, card.y, (card.right().min(strip.right()) - left).max(0.0), card.h);
        if seen.w < 0.5 {
            continue;
        }
        let id = c.id;
        let pic = Rect::new(card.x + PIC_IN, card.y + PIC_IN, card.w - 2.0 * PIC_IN, PIC_H);
        // Las marcas de las esquinas, fijar y quitar: sobre ellas el puntero
        // sigue estando en la tarjeta.
        let mark = |x: f32| Rect::from_center(Point::new(x, pic.y + 9.0), MARK, MARK);
        let (pin_r, close_r) = (mark(pic.x + 9.0), mark(pic.right() - 9.0));
        let on_mark = ui.hovered(pin_r) || ui.hovered(close_r);
        let path = crate::services::clip_images::path_of(&c.name).to_string_lossy().into_owned();
        let thumb = st.shelf_thumbs.get(&path);
        if thumb.is_none() {
            want.push(c.name.clone());
        }
        let chosen = cu.selection.contains(id);
        let to = if chosen { 1.0 } else { 0.0 };
        let chosen_t = ui.ease(wid_n("clip.card.mark", id), 0.0, to, SELECT_S);
        let alpha = ui.c.alpha();
        ui.c.set_alpha(alpha * fresh);
        let card_id = wid_n("clip.card", id);
        let resp = ui.tile_in(card_id, seen, card, CARD_R, palette::SURFACE, |ui, _| {
            if chosen_t > 0.0 {
                ui.c.fill_rrect(card, CARD_R, ACCENT.with_alpha(0.28 * chosen_t));
            }
            ui.c.fill_rrect(pic, PIC_R, Color::white(0.06));
            if let Some(Some(img)) = thumb {
                ui.c.image(img, pic, PIC_R);
            }
            // Una captura negra no se pierde en el notch.
            ui.c.stroke_rrect(pic, PIC_R, Color::white(0.12), 1.0);
            if chosen_t > 0.0 {
                let edge = card.inset(0.75, 0.75);
                ui.c.stroke_rrect(edge, CARD_R - 0.75, ACCENT.with_alpha(chosen_t), 1.5);
            }
            let age = Rect::new(card.x, pic.bottom() + 1.0, card.w, 13.0);
            let style = TextStyle::new(AGE_SIZE).color(palette::TEXT_DIM).center();
            ui.c.text(&age_label(wall, c.at), age, &style);
        });
        let hovered = resp.hovered || on_mark && seen.contains(ui.input.mouse.unwrap_or(Point::new(-1.0, -1.0)));

        if c.pinned || hovered {
            let b = ui.button(wid_n("clip.card.pin", id), pin_r);
            let (icon, fill) = if c.pinned {
                (Icon::PinFill, ACCENT)
            } else {
                (Icon::Pin, disc_fill(b.hovered))
            };
            disc(ui, pin_r, fill, icon, palette::TEXT);
            if b.clicked {
                cmds.push(ClipCmd::PinImage(id, !c.pinned));
            }
        }
        if hovered {
            let b = ui.button(wid_n("clip.card.close", id), close_r);
            disc(ui, close_r, disc_fill(b.hovered), Icon::Close, palette::TEXT);
            if b.clicked {
                cmds.push(ClipCmd::RemoveImages(vec![id]));
            }
        }
        ui.c.set_alpha(alpha);
        if hovered {
            over = Some(image_label(c, wall));
        }
        if resp.drag.is_some_and(|(dx, dy)| dx * dx + dy * dy >= DRAG_START * DRAG_START) {
            let ids = match chosen {
                true => order.iter().copied().filter(|i| cu.selection.contains(*i)).collect(),
                false => vec![id],
            };
            cmds.push(ClipCmd::DragImages(ids));
        } else {
            let (ctrl, shift) = (ui.input.ctrl, ui.input.shift);
            if resp.clicked {
                // Lo elegido se copia ya: es a lo que se viene aquí.
                cu.selection.click(id, ctrl, shift, &order);
                let ids = chosen_in(&cu.selection, &order);
                if !ids.is_empty() {
                    cmds.push(ClipCmd::CopyImages(ids));
                    cu.copied_until = now + COPIED_S;
                }
            }
            if ui.input.doubled == Some(card_id) && !ctrl && !shift {
                cmds.push(ClipCmd::OpenImage(id));
            }
        }
    }
    ui.c.unclip();
    if !want.is_empty() {
        cmds.push(ClipCmd::WantThumbs(want));
    }

    // La fila de arriba.
    let mut right = row.right();
    let ids = chosen_in(&cu.selection, &order);
    if !ids.is_empty() {
        if tool(ui, "clip.sel.remove", &mut right, row, Icon::Trash, &REMOVE) {
            cmds.push(ClipCmd::RemoveImages(ids.clone()));
            cu.selection.exit();
        }
        if let [id] = ids[..] {
            if tool(ui, "clip.sel.open", &mut right, row, Icon::Open, &OPEN) {
                cmds.push(ClipCmd::OpenImage(id));
            }
        }
    } else if st.clips.images.iter().any(|c| !c.pinned) && clear_button(ui, &mut cu.clear_armed_until, &mut right, row) {
        cu.scroll.back_up();
        cmds.push(ClipCmd::ClearImages);
    }
    // Con una elegida la fila habla de ella: es lo que se abre y se quita.
    let sole = match ids[..] {
        [id] => st.clips.image(id).map(|c| image_label(c, wall)),
        _ => None,
    };
    if now < cu.copied_until {
        say(ui, row, &COPIED, ACCENT);
    } else if ids.len() > 1 {
        say(ui, row, &selected_label(ids.len()), ACCENT);
    } else if let Some(line) = sole.or(over) {
        say(ui, row, &line, palette::TEXT);
    } else {
        say(ui, row, &count_label(order.len()), palette::TEXT_DIM);
    }
    st.cmds.extend(cmds.into_iter().map(Command::Clip));
}

/// Una marca de una esquina: un círculo con su icono.
fn disc(ui: &mut Ui, r: Rect, fill: Color, icon: Icon, ink: Color) {
    ui.c.fill_circle(r.center(), r.w / 2.0, fill);
    ui.c.icon(icon, Rect::from_center(r.center(), 8.0, 8.0), ink);
}

/// Opaco: debajo hay una imagen cualquiera.
fn disc_fill(hovered: bool) -> Color {
    Color::hex(if hovered { 0x7A7A7E } else { 0x545458 })
}

/// Las elegidas, en el orden en que se ven.
fn chosen_in(s: &Selection, order: &[u64]) -> Vec<u64> {
    order.iter().copied().filter(|i| s.contains(*i)).collect()
}

fn selected_label(n: usize) -> String {
    match notchi_core::i18n::plural(n) {
        true => format!("{n} {SELECTED}"),
        false => format!("{n} {SELECTED_ONE}"),
    }
}

fn draw_texts(ui: &mut Ui, st: &mut AppState, body: Rect) {
    let at = |r: Rect| Rect::new(body.x + r.x, body.y + r.y, r.w, r.h);
    let now = ui.now;
    let wall = st.wall as i64;
    let mut cmds = Vec::new();
    let cu = &mut st.ui.clipboard;

    let n = st.clips.items.len();
    let list = at(LIST);
    if n == 0 {
        cu.rows.reset();
        cu.fold();
        return empty(ui, body, &EMPTY);
    }

    let edges = even(n, ROW_H);
    let view = cu.rows.begin(ui, list, ROW_H, &edges, |_| true);
    let mut pointer = At::Away;
    for (i, clip) in st.clips.ordered().enumerate() {
        let Some(look) = view.row(i) else { continue };
        let (r, shown) = (look.r, look.shown);
        let id = clip.id;
        let resp = ui.interact(wid_n("clip.row", id), look.seen(r), CursorKind::Hand);
        let pin_r = Rect::new(r.x, r.center().y - BTN / 2.0, BTN, BTN);
        let close_r = Rect::new(r.right() - BTN, r.center().y - BTN / 2.0, BTN, BTN);
        let over = resp.hovered;
        // La chincheta: siempre en las fijadas, con el puntero en las demás.
        if clip.pinned || over {
            let (icon, color) = if clip.pinned {
                (Icon::PinFill, ACCENT)
            } else {
                (Icon::Pin, palette::TEXT_DIM)
            };
            if ui
                .icon_button(wid_n("clip.pin", id), pin_r, icon, color.mul_alpha(shown), ICON)
                .clicked
            {
                cmds.push(Command::Clip(ClipCmd::Pin(id, !clip.pinned)));
            }
        }
        let text_x = pin_r.right() + 4.0;
        let right = if over { close_r.x - 4.0 } else { r.right() };
        let age_r = Rect::new(right - AGE_W, r.y, AGE_W, r.h);
        let text_r = Rect::new(text_x, r.y, (age_r.x - 6.0 - text_x).max(0.0), r.h);
        let style = TextStyle::new(TEXT_SIZE).color(palette::TEXT.mul_alpha(look.alpha));
        look.text(ui, text_r, |ui, r| ui.c.text(&clip.line, r, &style));
        if ui.hovered(look.seen(r)) && ui.c.measure(&clip.line, &style, 10_000.0).0 > text_r.w + 0.5 {
            pointer = At::Cut(id);
        }
        ui.c.text(
            &age_label(wall, clip.at),
            age_r,
            &TextStyle::new(AGE_SIZE).color(palette::TEXT_FAINT.mul_alpha(shown)).right(),
        );
        if over
            && ui
                .icon_button(wid_n("clip.close", id), close_r, Icon::Close, palette::TEXT_DIM, 8.0)
                .clicked
        {
            cmds.push(Command::Clip(ClipCmd::Remove(id)));
        } else if resp.clicked && !ui.hovered(pin_r) && !ui.hovered(close_r) {
            cmds.push(Command::Clip(ClipCmd::Copy(id)));
            st.ui.clipboard.copied_until = now + COPIED_S;
        }
    }
    view.end(ui);
    if let Some(id) = draw_full(ui, st, list, pointer) {
        cmds.push(Command::Clip(ClipCmd::Copy(id)));
        st.ui.clipboard.copied_until = now + COPIED_S;
    }

    // La fila de arriba: el contador (o "Copiado") y Vaciar si hay sin fijar.
    let cu = &mut st.ui.clipboard;
    let row = at(TOP_ROW);
    let mut right = row.right();
    if st.clips.items.iter().any(|c| !c.pinned) && clear_button(ui, &mut cu.clear_armed_until, &mut right, row) {
        cu.rows.back_up();
        cmds.push(Command::Clip(ClipCmd::Clear));
    }
    if now < cu.copied_until {
        say(ui, row, &COPIED, ACCENT);
    } else {
        say(ui, row, &count_label(n), palette::TEXT_DIM);
    }

    st.cmds.extend(cmds);
}

/// El texto entero de la fila cortada en la que se para el puntero. Un clic en
/// él también lo copia: devuelve cuál.
fn draw_full(ui: &mut Ui, st: &mut AppState, list: Rect, pointer: At) -> Option<u64> {
    let now = ui.now;
    let reader = &mut st.ui.clipboard.reader;
    // Lo que se quitó de la lista ya no se enseña.
    reader.open = reader.open.filter(|id| st.clips.get(*id).is_some());
    let box_h = (reader.tall - FULL_GAP).max(0.0);
    let r = Rect::new(list.x, list.bottom() + FULL_GAP, list.w, box_h);
    // Con el hueco que lo separa de la lista: por ahí se llega.
    let zone = Rect::new(r.x, list.bottom(), r.w, box_h + FULL_GAP);
    let at = if reader.open.is_some() && ui.hovered(zone) {
        At::Full
    } else {
        pointer
    };
    let was = reader.open;
    if reader.step(at, now) {
        ui.request_live_fps(30.0);
    }
    if reader.open != was {
        // El notch cambia de alto en el fotograma siguiente.
        ui.request_anim();
    }

    let to = if reader.open.is_some() { 1.0 } else { 0.0 };
    let on = ui.ease(wid("clip.full"), 0.0, to, FULL_FADE_S);
    let clip = reader.last.filter(|_| on > 0.0 || to > 0.0).and_then(|id| st.clips.get(id))?;
    let style = TextStyle::new(FULL_SIZE)
        .line_spacing(FULL_SPACING)
        .wrap()
        .top()
        .color(palette::TEXT);
    let text = clip.text.trim_end();
    let w = r.w - 2.0 * FULL_PAD.0;
    let line = FULL_SIZE * FULL_SPACING;
    let whole = ui.c.measure(text, &style, w).1;
    let seen = whole.min(line * FULL_LINES);
    if reader.open.is_some() {
        reader.tall = (seen + 2.0 * FULL_PAD.1 + FULL_GAP).ceil();
    }
    let r = Rect::new(r.x, r.y, r.w, reader.tall - FULL_GAP);

    let resp = ui.button(wid("clip.full.copy"), r);
    let max = whole - seen;
    if max > 0.5 {
        let notches = ui.wheel_in(r);
        if notches != 0.0 {
            reader.scroll.wheel(notches, 3.0 * line, max, now);
        }
    }
    if reader.scroll.step(max, now, ui.input.calm, |y| y) {
        ui.request_anim();
    }
    let alpha = ui.c.alpha();
    ui.c.set_alpha(alpha * on);
    let lit = ui.ease(wid("clip.full.lit"), 0.0, if resp.hovered { 1.0 } else { 0.0 }, 0.12);
    ui.c.fill_rrect(r, CARD_R, Color::white(0.08 + 0.03 * lit));
    let inner = r.inset(FULL_PAD.0, FULL_PAD.1);
    ui.c.clip(inner);
    let scroll = reader.scroll.at();
    ui.c.text(text, Rect::new(inner.x, inner.y - scroll, w, whole + line), &style);
    ui.c.unclip();
    if max > 0.5 {
        // Por dónde va, en el borde.
        let bar = (seen / whole * seen).max(12.0);
        let y = inner.y + (seen - bar) * (scroll / max).clamp(0.0, 1.0);
        ui.c.fill_rrect(Rect::new(r.right() - 5.0, y, 2.0, bar), 1.0, Color::white(0.28));
    }
    ui.c.set_alpha(alpha);
    resp.clicked.then_some(clip.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_text_waits_for_the_pointer_to_rest() {
        let mut r = Reader::default();
        assert!(r.step(At::Cut(1), 10.0) && r.step(At::Cut(1), 10.4));
        assert!(!r.step(At::Cut(1), 10.5));
        assert_eq!(r.open, Some(1));
        // De camino al texto se pasa por otra fila: no cambia.
        r.step(At::Cut(2), 11.0);
        r.step(At::Full, 11.1);
        r.step(At::Cut(2), 11.35);
        assert_eq!(r.open, Some(1));
        r.step(At::Cut(2), 11.7);
        assert_eq!(r.open, Some(2));
        r.step(At::Away, 12.0);
        r.step(At::Away, 12.4);
        assert_eq!((r.open, r.last), (None, Some(2)), "se funde mientras se recoge");
    }

    #[test]
    fn only_the_texts_make_the_notch_taller() {
        let mut cu = ClipUi::default();
        cu.reader.tall = 60.0;
        assert_eq!(cu.extra(), 0.0);
        cu.reader.open = Some(1);
        assert_eq!(cu.extra(), 60.0);
        cu.images = true;
        assert_eq!(cu.extra(), 0.0);
        cu.images = false;
        cu.fold();
        assert_eq!(cu.extra(), 0.0);
    }

    #[test]
    fn the_count_is_singular_for_one() {
        assert_eq!(count_label(1), "1 copiado");
        assert_eq!(count_label(4), "4 copiados");
        assert_eq!(selected_label(1), "1 elegido");
        assert_eq!(selected_label(3), "3 elegidos");
    }
}
