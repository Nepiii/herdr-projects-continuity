//! The filter keys and `board.keys` none: filter goes to the next filter and filterBack to the one before, each its
//! own key (tab and shift+tab as they come); `<name>=none` takes a key away where its action stays in reach (fold,
//! unfold: enter folds), so ← → can do nothing on a row while the filters go to Option+← and Option+→.
use crate::common;
use common::board::open;
use common::*;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use serde_json::json;
use sw::actions::settings::{settings_command, Where};
use sw::board::keys::{is, key_name, Press, K};
use sw::board::state::Row;
use sw::json::*;

fn set(v: &str) -> Result<String, String> {
    let you = Where { task: None, repo: None, automation: None, coord: None };
    settings_command("set", &["set".into(), "board.keys".into()], &you, Some(json!(v))).map(|r| r.1).map_err(|e| e.msg)
}
fn first_head(s: &common::board::Board) -> String { s.s.rows.iter().find_map(|r| match r { Row::Head { id, .. } => Some(id.clone()), _ => None }).expect("a heading") }

#[test]
fn shifted_terminal_arrows_keep_their_modifier_for_configured_navigation() {
    use sw::board::run::input::press_of;
    use sw::board::update::{update, Event};

    let w = world();
    let task = w.add("One to do");
    let mut b = open(&w.root, 40);
    let top = b.s.sel.clone();
    let arrows = [(KeyCode::Left, "shift+left"), (KeyCode::Right, "shift+right"),
                  (KeyCode::Up, "shift+up"), (KeyCode::Down, "shift+down")];
    for (code, chord) in arrows {
        for kind in [KeyEventKind::Press, KeyEventKind::Repeat] {
            let key = KeyEvent::new_with_kind(code, KeyModifiers::SHIFT, kind);
            let p = press_of(&key).unwrap();
            assert_eq!(p, Press::chord(chord));
            assert!(sw::board::keys::typed(&p, |_| true).is_none(), "{chord} has no built-in action");
            update(&mut b.s, Event::Key(p));
        }
        assert!(press_of(&KeyEvent::new_with_kind(code, KeyModifiers::SHIFT, KeyEventKind::Release)).is_none());
    }
    assert_eq!((b.s.sel.as_str(), b.s.show), (top.as_str(), 0));
    assert!(b.s.folded.is_empty());

    set("filter=shift+right, filterBack=shift+left, up=shift+up, down=shift+down").unwrap();
    let press = |b: &mut common::board::Board, code| {
        update(&mut b.s, Event::Key(press_of(&KeyEvent::new(code, KeyModifiers::SHIFT)).unwrap()));
    };
    press(&mut b, KeyCode::Right); assert_eq!(b.s.show, 1);
    press(&mut b, KeyCode::Left); assert_eq!(b.s.show, 0);
    b.s.sel = task; b.load();
    let task = b.s.sel.clone();
    press(&mut b, KeyCode::Up); assert_ne!(b.s.sel, task);
    press(&mut b, KeyCode::Down); assert_eq!(b.s.sel, task);
}

#[test]
fn filter_and_filter_back_are_two_keys_on_tab_and_shift_tab_as_they_come() {
    let w = world();
    w.add("One to do");
    assert_eq!((key_name("filter"), key_name("filterBack")), ("tab".to_string(), "shift+tab".to_string()));
    assert!(is(&Press::chord("shift+tab"), K::FilterBack) && !is(&Press::chord("shift+tab"), K::Filter));
    let mut s = open(&w.root, 40); s.s.side = false;
    s.press(&["tab"]); assert_eq!(s.s.show, 1);
    s.press(&["shift+tab", "shift+tab"]); assert_eq!(s.s.show, sw::board::update::shows::PINNED, "back past All: the last one");
    s.rows = 80; s.press(&["?"]);
    assert!(regex::Regex::new(r"tab shift\+tab +the next or the previous filter").unwrap().is_match(&s.text()), "{}", s.text());
}

#[test]
fn none_is_only_for_a_key_whose_action_stays_in_reach() {
    let _w = world();
    assert_eq!(set("fold=None, unfold=none").unwrap().lines().next().unwrap(), "board.keys: fold=none, unfold=none  (you)");
    assert!(is(&Press::chord("enter"), K::Enter) && !is(&Press::chord("left"), K::Fold) && !is(&Press::chord("right"), K::Unfold));
    let e = set("menu=none").unwrap_err();
    assert!(e.contains("menu=none: menu has no other way to do what it does, so it keeps a chord. Only fold, unfold, filter, filterBack, pageUp, pageDown can be none") && e.ends_with("Nothing was changed."), "{e}");
    assert!(set("filter=none, filterBack=none").unwrap_err().contains("filterBack=none: filter and filterBack cannot both be none"));
    // The now-unbound arrow can still be assigned to a different action.
    set("filterBack=left").unwrap();
    assert!(is(&Press::chord("left"), K::FilterBack));
}

#[test]
fn filters_on_option_arrows_and_the_arrows_no_longer_fold() {
    let w = world();
    w.add("One to do");
    set("filter=alt+right, filterBack=alt+left").unwrap();
    let mut s = open(&w.root, 40); s.s.side = false;
    s.press(&["alt+right"]); assert_eq!(s.s.show, 1, "alt+→ the next filter");
    s.press(&["alt+left"]); assert_eq!(s.s.show, 0, "alt+← the one before");
    s.press(&["tab", "shift+tab"]); assert_eq!(s.s.show, 0, "tab and shift+tab are no filter keys now");
    let head = first_head(&s);
    s.s.sel = head.clone(); s.load();
    s.press(&["left"]); assert!(!s.s.folded.contains(&head) && s.s.sel == head, "← does nothing on a heading");
    s.press(&["enter"]); assert!(s.s.folded.contains(&head), "enter still folds");
    s.press(&["right"]); assert!(s.s.folded.contains(&head), "→ does nothing on a folded heading");
    s.press(&["enter"]); assert!(!s.s.folded.contains(&head), "enter unfolds");
    let task = s.s.rows.iter().find_map(|r| match r { Row::Rec(o) => Some(o.t("id")), _ => None }).expect("a task's row");
    s.s.sel = task.clone(); s.load();
    s.press(&["left", "right"]); assert_eq!(s.s.sel, task, "← → on a task's row: nothing, not even to its heading");
    // In the text typed, ← → still move the cursor.
    s.typed("abc");
    s.press(&["left", "left"]); assert_eq!(s.s.input.cursor(), (0, 1));
    s.press(&["right"]); assert_eq!(s.s.input.cursor(), (0, 2));
    s.press(&["esc"]);
    // The ? menu names the new chords and has no fold line.
    s.rows = 80; s.press(&["?"]);
    let t = s.text();
    assert!(regex::Regex::new(r"alt\+right alt\+left +the next or the previous filter").unwrap().is_match(&t), "{t}");
    assert!(!t.contains("fold the heading") && !t.contains('←'), "{t}");
}

#[test]
fn a_key_of_a_pair_set_to_none_leaves_a_menu_line_that_says_only_what_the_other_does() {
    let w = world();
    w.add("One to do");
    let menu = |v: &str| -> String { set(v).unwrap(); let mut s = open(&w.root, 80); s.s.side = false; s.press(&["?"]); s.text() };
    let has = |t: &str, re: &str| regex::Regex::new(re).unwrap().is_match(t);
    let t = menu("fold=none, unfold=ctrl+right");
    assert!(has(&t, r"ctrl\+right +unfold the heading\n") && !t.contains("fold the heading;"), "{t}");
    let t = menu("fold=ctrl+left, unfold=none");
    assert!(has(&t, r"ctrl\+left +fold the heading; on a task's row, go to its heading"), "{t}");
    let t = menu("filterBack=none");
    assert!(has(&t, r"\n +tab +the next filter on top") && !t.contains("the next or the previous"), "{t}");
    let t = menu("filter=none");
    assert!(has(&t, r"shift\+tab +the previous filter on top"), "{t}");
    let t = menu("pageUp=none");
    assert!(has(&t, r"pgdn +a page of tasks down \(in the whole task: a page of its text\)"), "{t}");
    let t = menu("pageDown=none");
    assert!(has(&t, r"pgup +a page of tasks up \(in the whole task: a page of its text\)"), "{t}");
}
